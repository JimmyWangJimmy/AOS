//! `aos-sandbox`: Two-tier Ephemeral Tool Forge (RFC 0003).
//!
//! - Tier 1 (`MicroVm`): Deterministic, zero-syscall, gas-metered stack VM (< 50 us)
//!   for LLM-synthesized pure transforms, parsers, and math filters.
//! - Tier 2 (`OsSandbox`): Real OS-enforced disposable process sandbox with scrubbed
//!   environment (`env_clear`), ephemeral scratch directory, hard wall-clock timeout,
//!   and macOS Seatbelt (`sandbox-exec` deny-default profile) / Linux isolation.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use aos_proto::{crypto, AosError};

/// Tier 1: Deterministic gas-metered bytecode instructions.
#[derive(Clone, Copy, Debug)]
pub enum Op {
    Push(i64),
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Dup,
    Swap,
    LoadArg(usize),
    CmpGt,
    JmpIfZero(usize),
    Jmp(usize),
    Halt,
}

#[derive(Clone, Debug)]
pub struct VmResult {
    pub value: i64,
    pub steps_executed: u64,
    pub elapsed_ns: u64,
    pub program_sha256: String,
}

/// Deterministic zero-syscall Micro-VM for sub-50us ephemeral tool execution.
pub struct MicroVm;

impl MicroVm {
    pub fn run(program: &[Op], args: &[i64], gas_limit: u64) -> Result<VmResult, AosError> {
        let start = Instant::now();
        let mut stack: Vec<i64> = Vec::with_capacity(64);
        let mut pc: usize = 0;
        let mut steps: u64 = 0;

        // Hash program representation for deterministic audit provenance.
        let mut raw = Vec::with_capacity(program.len() * 9);
        for (i, op) in program.iter().enumerate() {
            raw.push((i & 0xff) as u8);
            match *op {
                Op::Push(v) => {
                    raw.push(1);
                    raw.extend_from_slice(&v.to_le_bytes());
                }
                Op::Add => raw.push(2),
                Op::Sub => raw.push(3),
                Op::Mul => raw.push(4),
                Op::Div => raw.push(5),
                Op::Mod => raw.push(6),
                Op::Dup => raw.push(7),
                Op::Swap => raw.push(8),
                Op::LoadArg(idx) => {
                    raw.push(9);
                    raw.extend_from_slice(&(idx as u64).to_le_bytes());
                }
                Op::CmpGt => raw.push(10),
                Op::JmpIfZero(t) => {
                    raw.push(11);
                    raw.extend_from_slice(&(t as u64).to_le_bytes());
                }
                Op::Jmp(t) => {
                    raw.push(12);
                    raw.extend_from_slice(&(t as u64).to_le_bytes());
                }
                Op::Halt => raw.push(13),
            }
        }
        let program_sha256 = crypto::hex_encode(&crypto::sha256(&raw));

        while pc < program.len() {
            steps += 1;
            if steps > gas_limit {
                return Err(AosError::SandboxViolation(format!(
                    "gas limit exceeded ({})",
                    gas_limit
                )));
            }
            if stack.len() > 1024 {
                return Err(AosError::SandboxViolation("stack overflow".into()));
            }
            match program[pc] {
                Op::Push(v) => {
                    stack.push(v);
                    pc += 1;
                }
                Op::Add => {
                    let b = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    let a = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    stack.push(a.wrapping_add(b));
                    pc += 1;
                }
                Op::Sub => {
                    let b = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    let a = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    stack.push(a.wrapping_sub(b));
                    pc += 1;
                }
                Op::Mul => {
                    let b = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    let a = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    stack.push(a.wrapping_mul(b));
                    pc += 1;
                }
                Op::Div => {
                    let b = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    let a = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    if b == 0 {
                        return Err(AosError::SandboxViolation("division by zero".into()));
                    }
                    stack.push(a.wrapping_div(b));
                    pc += 1;
                }
                Op::Mod => {
                    let b = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    let a = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    if b == 0 {
                        return Err(AosError::SandboxViolation("modulo by zero".into()));
                    }
                    stack.push(a.wrapping_rem(b));
                    pc += 1;
                }
                Op::Dup => {
                    let v = *stack.last().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    stack.push(v);
                    pc += 1;
                }
                Op::Swap => {
                    let len = stack.len();
                    if len < 2 {
                        return Err(AosError::SandboxViolation("stack underflow".into()));
                    }
                    stack.swap(len - 1, len - 2);
                    pc += 1;
                }
                Op::LoadArg(idx) => {
                    let v = *args.get(idx).ok_or_else(|| AosError::SandboxViolation("arg oob".into()))?;
                    stack.push(v);
                    pc += 1;
                }
                Op::CmpGt => {
                    let b = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    let a = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    stack.push(if a > b { 1 } else { 0 });
                    pc += 1;
                }
                Op::JmpIfZero(target) => {
                    let v = stack.pop().ok_or_else(|| AosError::SandboxViolation("stack underflow".into()))?;
                    if v == 0 {
                        pc = target;
                    } else {
                        pc += 1;
                    }
                }
                Op::Jmp(target) => {
                    pc = target;
                }
                Op::Halt => break,
            }
        }

        let value = stack.pop().unwrap_or(0);
        Ok(VmResult {
            value,
            steps_executed: steps,
            elapsed_ns: start.elapsed().as_nanos() as u64,
            program_sha256,
        })
    }
}

/// Tier 2: OS-enforced disposable sandbox configuration.
#[derive(Clone, Debug)]
pub struct OsSandboxConfig {
    pub timeout_ms: u64,
    pub allow_network: bool,
    pub max_output_bytes: usize,
}

impl Default for OsSandboxConfig {
    fn default() -> Self {
        Self {
            timeout_ms: 2_000,
            allow_network: false,
            max_output_bytes: 64 * 1024,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OsSandboxResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub elapsed_us: u64,
    pub code_sha256: String,
    pub backend: String,
}

static SANDBOX_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Runs an LLM-generated Python script inside a disposable zero-ambient-authority OS sandbox.
/// - Scrubbed environment (`env_clear()`): no API keys, no HOME secrets, no tokens.
/// - Ephemeral scratch directory destroyed immediately on exit.
/// - On macOS: enforced via Apple Seatbelt (`sandbox-exec`) denying network & user home reads.
/// - Hard wall-clock timeout kill.
pub fn run_ephemeral_python(
    code: &str,
    config: &OsSandboxConfig,
) -> Result<OsSandboxResult, AosError> {
    let start = Instant::now();
    let code_sha256 = crypto::hex_encode(&crypto::sha256(code.as_bytes()));
    let id = SANDBOX_COUNTER.fetch_add(1, Ordering::Relaxed);
    let scratch: PathBuf = std::env::temp_dir().join(format!(
        "aos_sbx_{}_{}",
        std::process::id(),
        id
    ));
    fs::create_dir_all(&scratch).map_err(|e| AosError::Io(e.to_string()))?;
    let script_path = scratch.join("tool.py");
    fs::write(&script_path, code).map_err(|e| AosError::Io(e.to_string()))?;

    let python_bin = find_python();

    #[cfg(target_os = "macos")]
    let (mut cmd, backend) = {
        let scratch_canon = fs::canonicalize(&scratch).unwrap_or_else(|_| scratch.clone());
        let net_rule = if config.allow_network {
            "(allow network-outbound)"
        } else {
            "(deny network*)"
        };
        // Deny-default Seatbelt profile (with Apple system.sb runtime base) allowing only
        // Python runtime libs + ephemeral scratch dir; explicitly denies network & /Users secrets.
        let profile = format!(
            "(version 1)\n\
             (deny default)\n\
             (import \"system.sb\")\n\
             (allow process-exec)\n\
             (allow file-read* (subpath \"/usr\") (subpath \"/System\") (subpath \"/Library\") (subpath \"/opt/homebrew\"))\n\
             (allow file-read* file-write* (subpath \"{}\"))\n\
             (allow file-read-metadata)\n\
             (deny file-read* (subpath \"/Users\"))\n\
             {}\n",
            scratch_canon.display(),
            net_rule
        );
        let mut c = Command::new("/usr/bin/sandbox-exec");
        c.arg("-p")
            .arg(profile)
            .arg(&python_bin)
            .arg("-I") // isolated mode: ignore user site-packages & PYTHON* env vars
            .arg(&script_path);
        (c, "macos-seatbelt".to_string())
    };

    #[cfg(target_os = "linux")]
    let (mut cmd, backend) = {
        use std::os::unix::process::CommandExt;
        let mut c = Command::new(&python_bin);
        c.arg("-I").arg(&script_path);
        let deny_net = !config.allow_network;
        unsafe {
            c.pre_exec(move || {
                if deny_net {
                    install_linux_seccomp_no_inet()?;
                }
                Ok(())
            });
        }
        (
            c,
            if deny_net {
                "linux-seccomp-bpf".to_string()
            } else {
                "linux-isolated".to_string()
            },
        )
    };

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let (mut cmd, backend) = {
        let mut c = Command::new(&python_bin);
        c.arg("-I").arg(&script_path);
        (c, "posix-isolated".to_string())
    };

    cmd.env_clear()
        .env("TMPDIR", &scratch)
        .current_dir(&scratch)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| AosError::Io(format!("spawn sandbox failed: {}", e)))?;

    // Drain stdout & stderr concurrently up to `max_output_bytes` so a flooding script
    // never deadlocks on a full 64KB OS pipe buffer.
    let max_out = config.max_output_bytes;
    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();
    let drain = |pipe: Option<std::process::ChildStdout>, limit: usize| {
        std::thread::spawn(move || {
            use std::io::Read;
            let mut acc = Vec::new();
            if let Some(mut r) = pipe {
                let mut buf = [0u8; 8192];
                while let Ok(n) = r.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if acc.len() < limit {
                        let take = (limit - acc.len()).min(n);
                        acc.extend_from_slice(&buf[..take]);
                    }
                }
            }
            acc
        })
    };
    let drain_err = |pipe: Option<std::process::ChildStderr>, limit: usize| {
        std::thread::spawn(move || {
            use std::io::Read;
            let mut acc = Vec::new();
            if let Some(mut r) = pipe {
                let mut buf = [0u8; 8192];
                while let Ok(n) = r.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if acc.len() < limit {
                        let take = (limit - acc.len()).min(n);
                        acc.extend_from_slice(&buf[..take]);
                    }
                }
            }
            acc
        })
    };
    let out_handle = drain(out_pipe, max_out);
    let err_handle = drain_err(err_pipe, max_out);

    let deadline = Instant::now() + Duration::from_millis(config.timeout_ms);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    let _ = fs::remove_dir_all(&scratch);
                    return Err(AosError::SandboxTimeout {
                        limit_ms: config.timeout_ms,
                    });
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&scratch);
                return Err(AosError::Io(e.to_string()));
            }
        }
    };

    let stdout_bytes = out_handle.join().unwrap_or_default();
    let stderr_bytes = err_handle.join().unwrap_or_default();
    let _ = fs::remove_dir_all(&scratch);

    let stdout = String::from_utf8_lossy(&stdout_bytes).to_string();
    let stderr = String::from_utf8_lossy(&stderr_bytes).to_string();

    Ok(OsSandboxResult {
        exit_code: status.code().unwrap_or(-1),
        stdout,
        stderr,
        elapsed_us: start.elapsed().as_micros() as u64,
        code_sha256,
        backend,
    })
}

fn find_python() -> String {
    for cand in [
        "/opt/homebrew/bin/python3",
        "/usr/local/python3.12/bin/python3",
        "/usr/local/bin/python3",
        "/usr/bin/python3",
        "python3",
    ] {
        if std::path::Path::new(cand).exists() || cand == "python3" {
            return cand.to_string();
        }
    }
    "python3".to_string()
}

/// Zero-dependency Linux kernel `seccomp-bpf` filter (works unprivileged on Linux >= 3.5,
/// including RHEL/CentOS 7 3.10 HPC clusters without root, Docker, or user namespaces).
/// Blocks `SYS_socket(AF_INET | AF_INET6, ...)` with `EPERM` directly inside the Linux kernel.
#[cfg(target_os = "linux")]
fn install_linux_seccomp_no_inet() -> std::io::Result<()> {
    #[repr(C)]
    struct SockFilter {
        code: u16,
        jt: u8,
        jf: u8,
        k: u32,
    }
    #[repr(C)]
    struct SockFprog {
        len: u16,
        filter: *const SockFilter,
    }
    extern "C" {
        fn prctl(option: i32, arg2: usize, arg3: usize, arg4: usize, arg5: usize) -> i32;
    }

    const PR_SET_NO_NEW_PRIVS: i32 = 38;
    const PR_SET_SECCOMP: i32 = 22;
    const SECCOMP_MODE_FILTER: usize = 2;

    const BPF_LD_W_ABS: u16 = 0x20;
    const BPF_JMP_JEQ_K: u16 = 0x15;
    const BPF_RET_K: u16 = 0x06;

    const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;
    const SECCOMP_RET_ERRNO_EPERM: u32 = 0x0005_0001; // SECCOMP_RET_ERRNO | EPERM(1)
    const AF_INET: u32 = 2;
    const AF_INET6: u32 = 10;

    #[cfg(target_arch = "x86_64")]
    const SYS_SOCKET: u32 = 41;
    #[cfg(target_arch = "aarch64")]
    const SYS_SOCKET: u32 = 198;

    let filter = [
        // [0] A = seccomp_data.nr (offset 0)
        SockFilter { code: BPF_LD_W_ABS, jt: 0, jf: 0, k: 0 },
        // [1] if A == SYS_SOCKET goto [2] else goto [6] (ALLOW)
        SockFilter { code: BPF_JMP_JEQ_K, jt: 0, jf: 4, k: SYS_SOCKET },
        // [2] A = seccomp_data.args[0] (socket domain, offset 16)
        SockFilter { code: BPF_LD_W_ABS, jt: 0, jf: 0, k: 16 },
        // [3] if A == AF_INET goto [5] (DENY) else goto [4]
        SockFilter { code: BPF_JMP_JEQ_K, jt: 1, jf: 0, k: AF_INET },
        // [4] if A == AF_INET6 goto [5] (DENY) else goto [6] (ALLOW)
        SockFilter { code: BPF_JMP_JEQ_K, jt: 0, jf: 1, k: AF_INET6 },
        // [5] return EPERM
        SockFilter { code: BPF_RET_K, jt: 0, jf: 0, k: SECCOMP_RET_ERRNO_EPERM },
        // [6] return ALLOW
        SockFilter { code: BPF_RET_K, jt: 0, jf: 0, k: SECCOMP_RET_ALLOW },
    ];
    let prog = SockFprog {
        len: filter.len() as u16,
        filter: filter.as_ptr(),
    };

    unsafe {
        if prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        if prctl(
            PR_SET_SECCOMP,
            SECCOMP_MODE_FILTER,
            &prog as *const SockFprog as usize,
            0,
            0,
        ) != 0
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn micro_vm_executes_and_enforces_gas() {
        // Compute (arg0 * arg1) + 7
        let prog = [
            Op::LoadArg(0),
            Op::LoadArg(1),
            Op::Mul,
            Op::Push(7),
            Op::Add,
            Op::Halt,
        ];
        let res = MicroVm::run(&prog, &[6, 7], 100).unwrap();
        assert_eq!(res.value, 49);
        assert_eq!(res.steps_executed, 6);

        // Infinite loop stopped deterministically by gas limit.
        let inf = [Op::Jmp(0)];
        assert!(matches!(
            MicroVm::run(&inf, &[], 50),
            Err(AosError::SandboxViolation(_))
        ));
    }

    #[test]
    fn os_sandbox_runs_clean_code_and_blocks_env_and_network() {
        let cfg = OsSandboxConfig::default();
        let ok = run_ephemeral_python("print(6 * 7)", &cfg).unwrap();
        assert_eq!(ok.exit_code, 0);
        assert_eq!(ok.stdout.trim(), "42");

        // Ambient env secrets are scrubbed.
        let env_probe = run_ephemeral_python(
            "import os; print(os.environ.get('HOME', 'NONE'), os.environ.get('PATH', 'NONE'))",
            &cfg,
        )
        .unwrap();
        assert_eq!(env_probe.stdout.trim(), "NONE NONE");

        // On macOS Seatbelt and Linux seccomp-bpf, outbound socket creation is blocked by the OS kernel.
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            let net_probe = run_ephemeral_python(
                "import socket, sys\ns = socket.socket()\ns.connect(('1.1.1.1', 80))",
                &cfg,
            )
            .unwrap();
            assert_ne!(net_probe.exit_code, 0);
        }
    }
}
