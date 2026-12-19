# AOS Guard · macOS preview

[中文说明](README.zh-CN.md) · [Agent integrations](../agent/) · [Pilot source](macos/system/)

**Scope matters.** Ordinary apps are observed only. File and network restrictions apply to a new command started through Guard. Signing and activating a separate system pilot requires Apple approvals. Installing the preview changes no system settings.

![Idle dashboard with start control at the top right](macos/idle.png)

![AOS Guard dashboard with example processes, Chinese UI](../site/media/guard.png)

## Run locally

Use macOS 13 or later, Rust stable, Python 3.12, and recent Apple command line tools. Build from the checkout root. This produces an ad-hoc signed app for the current architecture.

```bash
./scripts/build_guard.sh
open "dist/AOS Guard.app"
```

The Chinese UI opens idle. Use 一键启动 at the top right or in the macOS shield menu. This runs a local self-check and enables scanning and session launches only on success. Commands require separate confirmation. 一键关闭 immediately blocks new launches, stops scanning and ends the current supervised session. The window stays open. Use 仅停止会话 to end just the session, or 退出 AOS Guard (⌘Q) to quit the app.

For an installed copy, Finder can also [open](shortcuts/启动-AOS-Guard.command) or [quit](shortcuts/关闭-AOS-Guard.command) the app with a double click. These scripts target the personal or system Applications directory. They leave the installed version unchanged. Earlier builds start scanning on open.

Choose 受限启动, select a reviewed project directory and a trusted executable. Each line in the argument field is a single argument. Confirm the directory, program and optional port. No shell interpolation takes place. The stop control targets the current Guard session only.

For the CLI, use a disposable directory with no credentials.

```bash
cargo build --locked --release -p aos-cli
./target/release/aos doctor
./target/release/aos inventory
sample="$(mktemp -d)"
printf 'Example\n' > "$sample/brief.txt"
./target/release/aos run /bin/cat --workspace "$sample" -- brief.txt
```

If Claude Code is installed in a supported location, verify it offline. Use an absolute executable path if installed elsewhere.

```bash
./target/release/aos run claude --workspace "$sample" -- --version
python3 guard/tests/local_claude.py
```

The second command starts a temporary loopback API fixture and checks the reply from the real CLI. No provider keys, source code, accounts or external API requests are required. Set `AOS_CLAUDE_BIN` to override the test executable.

## What each control does

| Control | Behavior |
| --- | --- |
| Overview | Matches selected executable basenames every six seconds. Shows visible regular file and IP socket descriptor counts. No arguments, filenames, addresses or packet contents are captured. Missing counts display a dash. Sampling can miss processes. Open sockets do not prove uploads. |
| Read-only session | The Seatbelt profile grants access to ordinary files in the chosen project, the executable, runtime locations and private scratch. It adds denials for hidden paths and selected key filenames. File metadata remains visible. Review the directory first, including visible credentials and hard links. |
| Environment | A fresh private HOME and temp folder replace user secrets and configuration. stdin is closed. A trusted system PATH and locale are supplied. stdout and stderr remain visible to the caller. The UI limits output to 64 KiB and keeps a 200-entry in-memory session log. |
| Offline | Direct network operations are denied by default. An optional `--local-port 11434` before `--` permits a single localhost TCP port and sets local Anthropic, OpenAI and Ollama base URLs with a dummy Anthropic token. Ensure the listener is trusted. It could forward data elsewhere. |
| Stop | A stop, interrupt or one-hour timeout targets the supervised process group. Normal completion retires remaining same-group workers. Detached groups, unrelated apps, or a supervisor killed by force are outside this cleanup guarantee. |
| System pilot | Separate administrator build with limited file-open and outbound flow rules. It is excluded from the local app and has no effect without signing and system consent. |

The CLI uses the same Rust audit chain as Agent to verify three in-memory lifecycle records on completion. It prints the root on stderr. These events cover the request, launcher start and exit. They do not record file accesses, identify uploaded data or attest to the behavior of the child program.

## Verification and limits

```bash
python3 guard/tests/sessions.py -v
./scripts/build_pilot.sh
```

The self-check uses temporary synthetic data, a symlink, a child shell and two loopback listeners. The integration suite checks rejection, shutdown, cleanup, exit status, inventory schema and directory names with special characters. The pilot build tests **rules only**. It never installs an extension.

Guard uses the deprecated macOS `sandbox-exec` interface for opt-in batch commands. Profiles and available runtime paths can change by OS version. Unavailable backends and unsupported platforms return errors. No unrestricted fallback exists. This is a research preview for trusted command-line clients with constrained access. It cannot contain arbitrary malware or protect arbitrary GUI applications, pre-existing processes or the entire operating system. No claims of end-to-end ZCode compatibility are made. Use a separate VM for high-risk workloads.
