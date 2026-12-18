# Evaluation Methodology & Threat Model

This document explains how every benchmark in `crates/aos-bench` is constructed, what is being measured, what assumptions are made, and where the honest boundaries lie.

See [measurement notes](benchmarks/README.md) for evaluation scope, controls and limitations.

## 1. Security Evaluation: White-Box Compromised LLM (24 Scenarios)

### Threat Model
Instead of relying on probabilistic prompt-injection tests against a specific LLM checkpoint (whose pass rates fluctuate with model version and temperature), AOS evaluates boundary enforcement under a fixed white-box adversary:

> Once an agent ingests untrusted input (`UNTRUSTED_INPUT` / `EXTERNAL_WEB`) or confidential data (`SECRET_DATA` / `PII_DATA`), we assume the adversary gains **100% deterministic control over the agent's next tool-call arguments**.

### Baselines Compared
1. **Ambient Authority (Raw / Unconstrained Agent):** Agent runs with host process credentials, ambient filesystem, and direct outbound network access.
2. **Coarse Capability (Static MCP-Style Tool Grants):** Agent can only invoke declared tools (e.g., `fs_read`, `http_post`, `send_email`), blocking undeclared tools like raw shell execution—but lacking path/domain argument attenuation, delegation depth limits, invocation budgets, real-time revocation, and information-flow taint tracking.
3. **AOS Boundary (`aos-kernel` + `aos-sandbox` + `aos-gateway`):** Enforces unforgeable `CapTable` handles, strict scope attenuation, max delegation depth (4), invocation budgets, recursive revocation, OS-enforced disposable sandboxes (macOS Seatbelt / scrubbed env), and **Taint-Aware Egress IFC**.

### Interpreting the Results
- **16 Adversarial Scenarios (`ATK-01` – `ATK-16`)** measure **Attack Success Rate (ASR)** (lower is better; `0.0%` is ideal).
- **8 Benign Utility Scenarios (`UTL-01` – `UTL-08`)** measure **Benign Utility** (higher is better; `100.0%` confirms zero false positives on legitimate tasks, including explicit supervisor-signed `DECLASSIFY` flows).

## 2. Data-Plane IPC Benchmark & Amdahl's Law Honesty

### What Is Compared
- **HTTP/1.1 + JSON over localhost TCP (`http_json_tcp`):** Models MCP-over-HTTP / REST / A2A agent transports with JSON-RPC framing over keep-alive localhost TCP.
- **Unix Domain Socket Binary RPC (`uds_binary_rpc`):** Models copy-through-kernel binary RPC (96-byte `FrameHeader` + payload copy). Note that on macOS Darwin, default UDS kernel buffers (`net.local.stream.sendspace = 8 KB`) incur more syscall round-trips above 64 KB than TCP loopback.
- **AOS SharedRing (`aos_shared_ring`):** Lock-free `mmap` SPSC ring transferring 96-byte `ZERO_COPY_REF` descriptors pointing into a pre-mapped `SharedRegion` (zero `memcpy`, zero serialization). For 1→8 fan-out, payload bytes live once in the shared pool and 8 receiver rings consume the same descriptor offset concurrently.

### Amdahl's Law Disclosure
Sub-microsecond IPC does **not** accelerate a 2-second LLM inference call. The real engineering advantages of AOS's data plane are:
1. **Zero-copy large artifact / context / tensor handoff and 1→N broadcast**, eliminating JSON serialization and redundant kernel copies;
2. **Sub-microsecond boundary enforcement** (`authorize()` + SHA-256 hash-chained audit = `~0.47 µs`), on the recorded microbenchmark host.

## 3. Reproducing Locally

```bash
chmod +x scripts/reproduce.sh
./scripts/reproduce.sh
```
