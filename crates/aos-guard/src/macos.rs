use aos_kernel::{AuditKind, AuditLog};
use aos_proto::{crypto, json_escape};
use std::collections::HashMap;
use std::env;
use std::fs::{self, DirBuilder};
use std::io;
use std::net::TcpListener;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PROFILE: &str = include_str!("session.sb");
const USAGE: &str = "aos run EXE --workspace DIR [--local-port 1024..65535] -- [ARGS]";
static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_: i32) {
    STOP.store(true, Ordering::Relaxed);
}
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn waitid(kind: i32, id: u32, info: *mut DarwinSigInfo, options: i32) -> i32;
    fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    fn getdtablesize() -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}

// Darwin siginfo_t begins with signo, errno, code and PID. Keep the tail
// opaque and aligned. WNOWAIT holds the leader PID until group cleanup.
#[repr(C)]
struct DarwinSigInfo {
    prefix: [i32; 3],
    pid: i32,
    tail: [u64; 32],
}

fn leader_finished(pid: i32) -> io::Result<bool> {
    const P_PID: i32 = 1;
    const WNOHANG: i32 = 1;
    const WEXITED: i32 = 4;
    const WNOWAIT: i32 = 0x20;
    let mut info = DarwinSigInfo {
        prefix: [0; 3],
        pid: 0,
        tail: [0; 32],
    };
    // SAFETY: info is a writable, zeroed, oversized buffer for Darwin siginfo_t.
    if unsafe { waitid(P_PID, pid as u32, &mut info, WNOHANG | WEXITED | WNOWAIT) } < 0 {
        let err = io::Error::last_os_error();
        if err.kind() != io::ErrorKind::Interrupted {
            return Err(err);
        }
    }
    Ok(info.pid == pid)
}

struct Scratch(PathBuf);
impl Scratch {
    fn create() -> io::Result<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = Path::new("/private/tmp").join(format!("aos-{}-{nanos}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.0).is_err() {
            eprintln!(
                "Guard could not remove temporary folder {}",
                self.0.display()
            );
        }
    }
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}

fn executable(name: &str) -> io::Result<PathBuf> {
    let path = Path::new(name);
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        if name.is_empty() || name.contains('/') || name.starts_with('-') {
            return Err(invalid(USAGE));
        }
        // Never search a project-local or relative PATH entry.
        ["/usr/bin", "/bin", "/usr/local/bin", "/opt/homebrew/bin"]
            .iter()
            .map(|root| Path::new(root).join(name))
            .find(|p| p.is_file())
            .ok_or_else(|| invalid("use an absolute executable path"))?
    };
    let full = fs::canonicalize(full)?;
    let meta = full.metadata()?;
    if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
        return Err(invalid("expected an executable file"));
    }
    Ok(full)
}

struct Policy {
    program: PathBuf,
    project: PathBuf,
    port: Option<u16>,
}

impl Policy {
    fn parse(args: &[String]) -> io::Result<(Self, &[String])> {
        let [exe, flag, root, rest @ ..] = args else {
            return Err(invalid(USAGE));
        };
        if flag != "--workspace" {
            return Err(invalid(USAGE));
        }
        let (port, tail) = match rest {
            [opt, num, tail @ ..] if opt == "--local-port" => {
                let port = num
                    .parse::<u16>()
                    .ok()
                    .filter(|n| *n >= 1024)
                    .ok_or_else(|| invalid(USAGE))?;
                (Some(port), tail)
            }
            _ => (None, rest),
        };
        let argv = match tail {
            [] => tail,
            [sep, argv @ ..] if sep == "--" => argv,
            _ => return Err(invalid(USAGE)),
        };
        let project = fs::canonicalize(root)?;
        let home = env::var_os("HOME").and_then(|h| fs::canonicalize(h).ok());
        if !project.is_dir()
            || project.parent().is_none()
            || home.as_ref().is_some_and(|h| h.starts_with(&project))
            || [
                "/Users",
                "/private",
                "/private/tmp",
                "/Volumes",
                "/Applications",
                "/opt",
                "/usr",
            ]
            .iter()
            .any(|p| project == Path::new(p))
        {
            return Err(invalid("select a dedicated, reviewed project directory"));
        }
        Ok((
            Self {
                program: executable(exe)?,
                project,
                port,
            },
            argv,
        ))
    }

    fn command(&self, scratch: &Scratch) -> io::Result<Command> {
        let mut profile = PROFILE.to_owned();
        if let Some(port) = self.port {
            profile.push_str(&format!(
                "\n(allow network-outbound (remote tcp \"localhost:{port}\"))\n"
            ));
        }
        let mut cmd = Command::new("/usr/bin/sandbox-exec");
        cmd.env_clear()
            .env("HOME", &scratch.0)
            .env("TMPDIR", &scratch.0)
            .env("CLAUDE_CODE_TMPDIR", &scratch.0)
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "en_US.UTF-8")
            .current_dir(&self.project);
        if let Some(port) = self.port {
            let base = format!("http://127.0.0.1:{port}");
            cmd.env("ANTHROPIC_BASE_URL", &base)
                .env("ANTHROPIC_AUTH_TOKEN", "aos-local-placeholder")
                .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
                .env("OPENAI_BASE_URL", format!("{base}/v1"))
                .env("OLLAMA_HOST", base);
        }
        for (key, value) in [
            ("PROJECT", &self.project),
            ("EXECUTABLE", &self.program),
            ("SCRATCH", &scratch.0),
        ] {
            let value = value
                .to_str()
                .ok_or_else(|| invalid("paths must be UTF-8"))?;
            cmd.arg("-D").arg(format!("{key}={value}"));
        }
        cmd.arg("-p").arg(profile).arg(&self.program);
        // Mark inherited descriptors close-on-exec without touching the parent's descriptors.
        // Darwin F_SETFD = 2 and FD_CLOEXEC = 1.
        let max_fd = unsafe { getdtablesize() };
        if max_fd < 3 {
            return Err(invalid("cannot determine fd limit"));
        }
        unsafe {
            cmd.pre_exec(move || {
                for fd in 3..max_fd {
                    fcntl(fd, 2, 1);
                }
                Ok(())
            });
        }
        Ok(cmd)
    }
}

fn run(args: &[String]) -> io::Result<i32> {
    let (policy, tail) = Policy::parse(args)?;
    let scratch = Scratch::create()?;
    let mut cmd = policy.command(&scratch)?;
    // Batch session. Parent retains the controlling terminal. User input is never
    // forwarded to a tool waiting for a credential prompt.
    cmd.args(tail).stdin(Stdio::null()).process_group(0);
    for sig in [1, 2, 15] {
        unsafe {
            signal(sig, stop);
        }
    }
    // Keep only non-sensitive lifecycle data in memory, never argv, content or paths.
    let mut audit = AuditLog::new();
    let mode = if policy.port.is_some() {
        "local-port"
    } else {
        "offline"
    };
    let request = audit.append(
        0,
        AuditKind::SandboxExec,
        0,
        0,
        0,
        format!("request read-only {mode}"),
    );
    let mut child = cmd.spawn()?;
    let pgid = child.id() as i32;
    let spawned = audit.append(
        request,
        AuditKind::SandboxExec,
        pgid as u64,
        0,
        0,
        "launcher spawned",
    );
    eprintln!(
        "AOS Guard · PID {pgid} · read-only project · {}",
        policy
            .port
            .map(|p| format!("loopback TCP {p}"))
            .unwrap_or_else(|| "offline".to_string())
    );
    let start = Instant::now();
    let finished = loop {
        match leader_finished(pgid) {
            Ok(true) => break true,
            Ok(false) => (),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        }
        if STOP.load(Ordering::Relaxed) || start.elapsed() >= Duration::from_secs(3600) {
            break false;
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    // Signal only the private group, while the unreaped leader still owns this PID.
    unsafe {
        kill(-pgid, 9);
    }
    if !finished {
        let _ = child.kill();
    }
    let status = child.wait()?;
    let code = status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(1));
    audit.append(
        spawned,
        AuditKind::SandboxExec,
        pgid as u64,
        0,
        0,
        format!("exit {code} stop_requested={}", !finished),
    );
    let root = audit
        .verify_integrity()
        .map_err(|_| io::Error::other("session audit mismatch"))?;
    eprintln!(
        "AOS Guard · {} lifecycle records · {}",
        audit.len(),
        crypto::hex_encode(&root)
    );
    Ok(code)
}

// FD types only. Do not request paths, remote addresses, command lines or payloads.
fn open_counts(ids: &[u32]) -> HashMap<u32, (usize, usize)> {
    let mut counts = HashMap::new();
    if ids.is_empty() {
        return counts;
    }
    let list = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let Ok(output) = Command::new("/usr/sbin/lsof")
        .env_clear()
        .args(["-nP", "-b", "-w", "-p", &list, "-Fpt"])
        .output()
    else {
        return counts;
    };
    let mut pid = None;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Some(id) = line.strip_prefix('p') {
            pid = id.parse::<u32>().ok().filter(|id| ids.contains(id));
        } else if let Some(id) = pid {
            let row = counts.entry(id).or_insert((0, 0));
            match line {
                "tIPv4" | "tIPv6" => row.1 += 1,
                "tREG" => row.0 += 1,
                _ => (),
            }
        }
    }
    counts
}

fn inventory() -> io::Result<i32> {
    // comm excludes arguments. Only matching names and numeric IDs leave this function.
    let out = Command::new("/bin/ps")
        .env_clear()
        .args(["-axww", "-o", "pid=,comm="])
        .output()?;
    if !out.status.success() {
        return Err(invalid("process list unavailable"));
    }
    let mut rows = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some((pid, path)) = line.trim().split_once(' ') else {
            continue;
        };
        let Ok(pid) = pid.parse::<u32>() else {
            continue;
        };
        let name = Path::new(path.trim())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let label = match name.as_str() {
            "claude" | "claude.exe" | "claude-code" => "Claude",
            "codex" | "codex-cli" => "Codex",
            "zcode" | "zcode-cli" => "ZCode",
            "cursor" => "Cursor",
            "windsurf" => "Windsurf",
            "gemini" | "gemini-cli" => "Gemini",
            "openclaw" | "openclaw-gateway" => "OpenClaw",
            _ => continue,
        };
        rows.push((pid, label));
    }
    let ids: Vec<u32> = rows.iter().map(|(pid, _)| *pid).collect();
    let counts = open_counts(&ids);
    let result = rows
        .iter()
        .map(|(pid, name)| {
            let stats = counts
                .get(pid)
                .map(|(files, sockets)| format!(r#""files":{files},"sockets":{sockets}"#))
                .unwrap_or_else(|| r#""files":null,"sockets":null"#.into());
            format!(
                r#"{{"pid":{pid},"name":{},"mode":"observed",{stats}}}"#,
                json_escape(name)
            )
        })
        .collect::<Vec<_>>();
    println!("[{}]", result.join(","));
    Ok(0)
}

fn doctor() -> io::Result<i32> {
    let fixture = Scratch::create()?;
    let project = fixture.0.join("project");
    fs::create_dir_all(project.join(".git"))?;
    for path in [
        "project/public.txt",
        "project/.git/config",
        "project/.env",
        "project/private.pem",
        "outside.txt",
    ] {
        fs::write(fixture.0.join(path), "fixture")?;
    }
    std::os::unix::fs::symlink(fixture.0.join("outside.txt"), project.join("link"))?;
    let scratch = Scratch::create()?;
    let policy = Policy {
        program: PathBuf::from("/bin/sh"),
        project: project.clone(),
        port: None,
    };
    // Success depends on the positive read. Check each denial independently.
    env::set_var("AOS_PRIVATE_FIXTURE", "synthetic");
    let tests = [
        (
            "workspace read",
            "test \"$(/bin/cat public.txt)\" = fixture",
        ),
        ("private home", "echo ok > \"$HOME/probe\""),
        ("outside file", "! /bin/cat ../outside.txt"),
        ("outside symlink", "! /bin/cat link"),
        ("hidden file", "! /bin/cat .env"),
        ("Git history", "! /bin/cat .git/config"),
        ("key file", "! /bin/cat private.pem"),
        ("read-only project", "! /usr/bin/touch changed"),
        ("child policy", "! /bin/sh -c '/bin/cat ../outside.txt'"),
        ("clean environment", "test -z \"$AOS_PRIVATE_FIXTURE\""),
    ];
    for (label, test) in tests {
        let out = policy.command(&scratch)?.args(["-c", test]).output()?;
        if !out.status.success() {
            return Err(io::Error::other(format!("{label} failed")));
        }
        println!("PASS  {label}");
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let other = TcpListener::bind(("127.0.0.1", 0))?;
    let other_port = other.local_addr()?.port();
    for (allowed_port, allow, label) in [
        (None, false, "network denied"),
        (Some(other_port), false, "other local port denied"),
        (Some(port), true, "selected local port"),
    ] {
        let rule = Policy {
            program: PathBuf::from("/usr/bin/nc"),
            project: project.clone(),
            port: allowed_port,
        };
        let result = rule
            .command(&scratch)?
            .args(["-z", "-G", "1", "127.0.0.1", &port.to_string()])
            .output()?;
        if result.status.success() != allow || listener.accept().is_ok() != allow {
            return Err(io::Error::other(format!(
                "{label} failed: {}",
                String::from_utf8_lossy(&result.stderr)
            )));
        }
        println!("PASS  {label}");
    }
    Ok(0)
}

pub fn dispatch(args: &[String]) -> io::Result<i32> {
    match args {
        [cmd, rest @ ..] if cmd == "run" => run(rest),
        [cmd] if cmd == "doctor" => doctor(),
        [cmd] if cmd == "inventory" => inventory(),
        _ => Err(invalid(USAGE)),
    }
}
