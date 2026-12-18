# Security Policy

## Scope & Threat Model

AOS (`Agent-Native OS`) is a zero-dependency Rust boundary substrate designed to enforce:
1. **Least-privilege capability tokens** (HMAC-SHA256 authenticated, bounded TTL, O(1) epoch revocation).
2. **Coarse-grained taint / information-flow control (IFC)** at tool and egress boundaries.
3. **OS-enforced disposable sandboxes** (`seccomp-bpf` on Linux >= 3.5, Seatbelt `sandbox-exec` on macOS, scrubbed environment, bounded stdout/stderr pipes, wall-clock timeouts).
4. **Tamper-evident SHA-256 hash-chained audit logs**.

### Explicitly Out of Scope (Honest Boundaries)
- **Same-destination semantic tampering**: If a user grants a tool capability to send to a trusted recipient and an attacker alters the body/amount inside untrusted data, coarse capability boundaries alone cannot distinguish intent without human confirmation or argument-level provenance (see `docs/EVALUATION.md`).
- **Host kernel compromises / hardware side-channels** (Spectre/Meltdown/Rowhammer).
- **LLM reasoning quality** inside the model weights.

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security-sensitive vulnerabilities (sandbox escape, capability forgery, taint bypass, or memory safety flaws).

Instead:
1. Use **GitHub Private Security Advisories** ("Report a vulnerability" in the Security tab), or
2. Contact the maintainers privately with:
   - Affected crate / commit SHA
   - Minimal reproduction script or `aos` CLI command
   - Expected vs. actual security boundary behavior

We aim to acknowledge reports within **48 hours** and publish a verified regression test in `cargo test --workspace` alongside any fix.
