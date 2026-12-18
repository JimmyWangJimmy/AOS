# AOS Philosophy & Critique of Existing Agent Stacks

> **Core Thesis:** Don't put agents inside thick Python workflow wrappers. Move authority, isolation, taint-aware egress, ephemeral code execution, and zero-copy data channels down to the **OS boundary**.

---

## 1. Why Existing Agent Stacks Break

Most contemporary agent frameworks treat an autonomous LLM agent as an ordinary web application running with **ambient authority**:

1. **Prompt-level security is not a security boundary.** Asking an LLM in its system prompt to "ignore malicious instructions in untrusted web pages or emails" fails systematically against indirect prompt injection.
2. **Coarse tool permissions (MCP / OAuth scopes) fail against the Confused Deputy problem.** Even if an agent only has access to `read_inbox` and `send_email` (or `http_post`), a prompt injection inside an email can exfiltrate secrets through the *legitimately granted* outbound tool. Checking tool-level permission alone cannot stop semantic exfiltration without **argument attenuation** and **data taint / information flow control (IFC)**.
3. **Human web protocols optimize for the wrong objective.** HTTP + JSON + Base64 serialization over localhost TCP adds massive copy and serialization overhead when co-located agents exchange large contexts, code snapshots, or multimodal artifacts—especially in 1→N fan-out topologies.
4. **Heavy orchestration frameworks fight the trajectory of LLMs.** Rigid graph DSLs and pre-packaged static tool registries age poorly as models become capable of writing disposable glue code on the fly faster than installing packages.
5. **Stateless tokens cannot be revoked at machine speed.** When a runaway or compromised worker agent acts at 100 actions/sec, waiting for a 15-minute JWT TTL to expire is an incident, not a safeguard.

---

## 2. What AOS Rejects (Anti-Patterns We Deliberately Avoid)

AOS is equally defined by what we **refuse** to build:

- **No custom microkernel / Type-1 hypervisor from scratch (yet).** Linux already provides kernel-enforced namespaces, Landlock LSM, seccomp-bpf, cgroups v2, `memfd`, and `io_uring`. AOS builds the **Agent OS Layer** on top of existing OS kernel boundaries first, proves the protocol and benchmarks, and keeps the TCB under a few thousand lines of zero-dependency Rust.
- **No "2µs IPC solves LLM latency" hype (Amdahl's Law honesty).** A single LLM call takes 200 ms – 30 s. Zero-copy shared memory does *not* make a 3-second LLM call faster; it eliminates serialization/copy bottlenecks for **large context/artifact handoff and 1→N fan-out**, and keeps **boundary enforcement (capability checks + revocation + audit)** at negligible sub-microsecond overhead.
- **No leaky Distributed Shared Memory (DSM) illusion.** Pretending remote machines are local RAM fails under network partitions and $10^4\times$ latency gaps. Instead, AOS unifies single-machine and multi-machine execution onto the **same asynchronous capability message model**—transparently optimizing local hops with shared memory while keeping network degradation explicit.

---

## 3. Five Design Axioms

### Axiom 1 — Thin Cognition, Hard Boundary
Keep the LLM harness thin (<500 LOC): no rigid workflow DSLs, no hardcoded agent choreography. Push security invariants—capability checking, delegation depth limits, revocation, sandboxing, egress policy, and hash-chained auditing—down to the OS-boundary daemon (`aosd`) and kernel sandboxes.

### Axiom 2 — No Ambient Authority
Every agent and every LLM-generated ephemeral script starts with **zero ambient privileges** (no filesystem access, no environment secrets, no direct sockets). Access to any resource requires an unforgeable, attenuated, time-bounded, revocable `Cap` handle.

### Axiom 3 — Taint-Aware Egress (Defeating the Confused Deputy)
Capabilities alone are necessary but insufficient. Data originating from untrusted sources (`Taint::Untrusted`) or sensitive stores (`Label::Secret`) carries provenance tags through the broker. The Cell's sole **Egress Gateway** enforces flow rules (e.g., `Secret` data cannot cross an external network sink; `Untrusted` instructions cannot authorize unattenuated privileged sinks) independently of LLM compliance.

### Axiom 4 — Unified Async Capabilities (Single-Cell to Multi-Cell)
An agent interacts with local and remote capabilities through one identical interface. Locally, payloads travel through lock-free shared-memory rings (`SharedBuf`). Remotely, `aos-gateway` maps remote capabilities into local `ProxyCap` handles over authenticated Cell-to-Cell channels—surfacing `Timeout`, `Unreachable`, and `Revoked` as first-class outcomes rather than hiding distributed failure.

### Axiom 5 — Human Out of the Hot Path, Proof Inside the Hot Path
Humans do not click "Approve" on every micro-step. Instead, every capability grant, delegation, revocation, sandbox execution, and egress decision appends a tamper-evident entry to a **SHA-256 hash-chained causal audit log** with Merkle verification and deterministic replay—paired with a sub-millisecond kill switch.
