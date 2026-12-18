# Security Policy

## Scope & Threat Model

AOS (`Agent-Native OS`) is a zero-dependency Rust boundary substrate designed to enforce:
1. **Least-privilege capability tokens** (HMAC-SHA256 authenticated, bounded TTL, recursive subtree traversal for revocation).
2. **Coarse-grained taint / information-flow control (IFC)** at tool and egress boundaries.
3. **OS-enforced disposable sandboxes** (`seccomp-bpf` on Linux >= 3.5, Seatbelt `sandbox-exec` on macOS, scrubbed environment, bounded stdout/stderr pipes, wall-clock timeouts).
4. **Tamper-evident SHA-256 hash-chained audit logs**.

### Explicitly Out of Scope (Honest Boundaries)
- **Same-destination semantic tampering**: If a user grants a tool capability to send to a trusted recipient and an attacker alters the body/amount inside untrusted data, coarse capability boundaries alone cannot distinguish intent without human confirmation or argument-level provenance (see `docs/EVALUATION.md`).
- **Host kernel compromises / hardware side-channels** (Spectre/Meltdown/Rowhammer).
- **LLM reasoning quality** inside the model weights.

## Preview deployment limits

The [Python guard](examples/README.md) relies on a trusted host to bind the recipient, mark sensitive reads and mediate every effect. It does not automatically observe an existing agent. Treat the parent process and private control channel as trusted.

Linux filters creation of IPv4/IPv6 sockets. It does not provide a filesystem jail or a general resource quota. macOS uses a separate Seatbelt profile with path rules. Use dedicated isolation for hostile workloads. Keep the experimental verifier private and away from credentials. The public Pages demo is a static recording.

## Agent and Guard boundaries

- [AOS Agent](agent/) provides a cooperative host boundary. Snapshot reads are approved strings, never model-selected paths. Assume any returned data may reach the provider. The Claude SDK example is independent of the desktop launcher.
- [AOS Guard](guard/) samples macOS process names and descriptor counts. This does not prove that a file was opened, read or transmitted by a particular tool. The local app does not register system extensions.
- Guard launches a single noninteractive command through the deprecated macOS sandbox-exec utility. Runtime files, metadata, the executable and ordinary files under the approved workspace are visible. The local TCP exception trusts the selected listener. Do not grant unreviewed repositories, production credentials, untrusted loopback services or high-risk binaries. The stop control addresses the supervised process group.
- The [system pilot](guard/macos/system/) is separate source requiring provisioning, OS approvals and live testing. Its basename matching and narrow deny rules do not constitute comprehensive device protection. Compiling the providers does not activate them.

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security-sensitive vulnerabilities (sandbox escape, capability forgery, taint bypass, or memory safety flaws).

Instead:
1. Use **GitHub Private Security Advisories** ("Report a vulnerability" in the Security tab), or
2. Contact the maintainers privately with:
   - Affected crate / commit SHA
   - Minimal reproduction script or `aos` CLI command
   - Expected vs. actual security boundary behavior

We aim to acknowledge reports within **48 hours** and publish a verified regression test in `cargo test --workspace` alongside any fix.
