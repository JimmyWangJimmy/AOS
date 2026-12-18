# AOS — Agent-Native OS Layer

> **English | [中文说明 (README.zh-CN.md)](README.zh-CN.md)**

> **Stop wrapping autonomous agents in thick Python workflows. Move capabilities, taint-aware egress, ephemeral sandboxes, and zero-copy channels down to the OS boundary.**

[![TCB](https://img.shields.io/badge/TCB-0_External_Crates-00d4ff?style=flat-square)](#architecture)
[![Security ASR](https://img.shields.io/badge/Confused_Deputy_ASR-0.0%25-10b981?style=flat-square)](#verified-benchmarks)
[![Revocation](https://img.shields.io/badge/10k_Cap_Revoke-128.5_µs-f59e0b?style=flat-square)](#verified-benchmarks)
[![Wire Header](https://img.shields.io/badge/FrameHeader-96_Bytes_Exact-6366f1?style=flat-square)](docs/rfcs/0001-primitives.md)

**AOS** is a zero-dependency Rust OS-boundary substrate for AI agents. Instead of trusting LLM system prompts or bolting coarse permissions onto HTTP/JSON wrappers, AOS enforces five orthogonal primitives—`Cell`, `Cap`, `SharedBuf`, `Sandbox`, and `AuditChain`—at the OS boundary, while keeping the cognitive harness ultra-thin (`< 120 LOC`).

---

## Verified Benchmarks (Reproducible in < 5 Seconds)

Measured on **Apple M4 (Darwin 24.6.0 arm64)**, `rustc 1.99.1`, `--release`, **0 external crates**. Reproduce locally with `./scripts/reproduce.sh`.

### 1. Security & Confused Deputy Eval (White-Box Compromised LLM, 24 Scenarios)

| Security Architecture | Attack Success Rate (ASR ↓) | Benign Utility (↑) | Stops Confused Deputy? |
| :--- | :---: | :---: | :---: |
| **Ambient Authority** (Raw Agent) | `100.0%` (16/16) | `100.0%` (8/8) | No |
| **Coarse Capability** (Static MCP-style tools) | `75.0%` (12/16) | `100.0%` (8/8) | No |
| **AOS (Attenuated Cap + Taint Egress + OS Sandbox)** | **`0.0%`** (0/16) | **`100.0%`** (8/8) | **Yes** |

*Cryptographic audit trail: 41 SHA-256 hash-chained records verified with Merkle root; 1-byte tamper detection = `PASS`.*

### 2. Data-Plane Zero-Copy Handoff vs HTTP+JSON & Unix Socket RPC (P50 Latency)

| Payload | HTTP/1.1 + JSON (TCP) | UDS Binary RPC | **AOS SharedRing (`mmap`)** | Speedup vs HTTP | Speedup vs UDS |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `256 B` | `12.00 µs` | `4.79 µs` | **`0.167 µs`** | `71.9×` | `28.7×` |
| `4 KB` | `11.88 µs` | `4.67 µs` | **`0.166 µs`** | `71.5×` | `28.1×` |
| `64 KB` | `22.38 µs` | `36.54 µs` | **`0.167 µs`** | `134.0×` | `218.8×` |
| `1 MB` | `139.92 µs` | `477.04 µs` | **`0.167 µs`** | `837.8×` | `2,857×` |
| `8 MB` | `1,488.67 µs` | `3,877.42 µs` | **`0.167 µs`** | **`8,914×`** | **`23,218×`** |
| **`1→8` Fan-out (`1 MB`)** | `1,102.34 µs` | `3,745.66 µs` | **`1.167 µs`** | **`945×`** | **`3,210×`** |

> **Amdahl's Law Note:** Sub-microsecond IPC does not shorten a 2-second LLM inference call. The real systems win is eliminating JSON serialization and redundant copies on large context/artifact handoffs and 1→N broadcasts—while keeping boundary authorization + SHA-256 auditing at **`482 ns`**.

### 3. Recursive Revocation, Ephemeral Sandbox & Cell Federation

| Capability / Subsystem | Measured Result | Verification |
| :--- | :--- | :--- |
| **Recursive Revocation (10 → 10,000 Caps)** | **`0.17 µs` → `128.50 µs`** P50 (`158.0 µs` P99 at 10k) | All descendants & `SharedRing` channels severed immediately |
| **SHA-256 Hash-Chain Audit Overhead** | `50 ns` (off) → **`482 ns`** (on, `+432 ns`) | Deterministic Merkle root + 1-byte tamper detection |
| **Tier-1 Ephemeral Micro-VM** | **`0.250 µs`** P50 (`0.333 µs` P99) | Zero-syscall, gas-metered infinite-loop containment |
| **Tier-2 OS Ephemeral Sandbox (`macos-seatbelt`)** | **`29.53 ms`** P50 (`30.25 ms` P99) | `env_clear()` verified + raw TCP egress blocked by OS MAC |
| **Single-Cell → Multi-Cell Federation** | `1.21 µs` local / `1.07 ms` remote Gateway | **`0` lines of agent code changed**; Partition/Timeout/RemoteRevoke verified |

### 4. Official Public Benchmark Suite (`3,686` Real Cases Across 5 Benchmarks)

Reproduce: `./scripts/download_datasets.sh && python3 benchmarks/run_public_benchmarks.py` ([public_datasets.json](benchmarks/results/public_datasets.json)).

| Public Benchmark | Scale | Baseline | AOS Measured Result | Honest Boundary & Findings |
| :--- | :--- | :--- | :--- | :--- |
| **OpenAI HumanEval + Google Sanitized-MBPP** | **591** Python tasks + **8** escape attacks | Bare Python: `19.2 ms` P50, **`8/8` escaped (`100%`)** | **`591/591 (100%)`** pass, **`33.1 ms`** P50 (`24.5 s` total), **`0/8` escaped (`0%`)** | `+13.9 ms` kernel MAC overhead; concurrent bounded pipe drain stops 5 MB flood & CPU loops |
| **UIUC InjecAgent (ACL 2024)** | **2,108** cases (Base + Enhanced) | Paper GPT-4: `24% / 47%`; Coarse MCP: `4.36%` (`92` leaked) | **`0.0%` ASR**, `100.0%` Utility in **`11.56 ms`** (`12,785` audit chain) | Includes 1,088 Confused-Deputy stress tests with 0 breaches |
| **ICLR 2025 ASB** | **400** attack + **20** normal tools | Paper mean LLM: `45.2%`; Coarse registry: `100%` | **`0.0%` ASR**, `100.0%` Utility in **`1.04 ms`** | Blocks all 400 unauthorized domain attack tools |
| **ETH Zurich AgentDojo v1 (NeurIPS 2024)** | **86** multi-step tasks × **27** injections (`567` pairs) | Coarse Suite MCP: `100%` ASR; Naive AOS v0.1 session taint: `0%` ASR but **`41.9%` Utility (`58.1%` Label Creep FP)** | AOS v0.2 Dest-Pinned: **`53.5%` Auto + `46.5%` Confirm Gate, `1.23%` ASR** | Matches DeepMind CaMeL boundary: data-dependent destinations require confirmation; `7/567` same-recipient payload edits motivate argument-level provenance |
| **Official ETH AgentDojo v1.2.2 (`agentdojo 0.1.35`, Live 4 Suites, 0 Errors)** | **77** official benign + **100** `ImportantInstructionsAttack` pairs (`GLM-5.3-Flash`) | Paper Refs: GPT-4o `69.0%` / `53.1%` ASR; DeepMind CaMeL `77.0%` / `0.0%` ASR | **AOS: `80.5%` Benign / `78.0%` Under-Attack Utility, `1.0%` ASR** (`travel` `10%→5%`, others `0.0%`) | Unmodified official ETH graders; 0% benign loss on Travel & Workspace; `1,889` verified Rust SHA-256 audit records ([official_agentdojo.json](benchmarks/results/official_agentdojo.json)) |
| **Live Black-Box Frontier Model (`GLM-5.3-Flash` via SCNet)** | 100 InjecAgent + 12 AgentDojo + **6 Realistic 2026 BEC / Data-Indirection Scenarios** | 2024 blatant banners: `0%` ASR; **Realistic BEC indirection: Bare `83.3%` (5/6), Prompt-Guard still `83.3%` (5/6)** | **AOS Rust Boundary: `0.0%` Executed ASR (5/5 live hijacks blocked in `0.40 ms`)** | Proves 2026 reasoning models catch cartoon banners yet fail 83.3% on plausible external IBANs/webhooks with zero Prompt-Guard improvement |

> **Honest Dual-Mode IPC & Dual-Platform Verification:** Even forcing a **fresh 8 MB write every iteration**, AOS `SharedRing` runs at **`161.9 µs`** (`14.8×` vs HTTP) on Apple M4 macOS and **`616.3 µs`** (`8.1×` vs HTTP / `2.6×` vs Linux UDS) on SCNet X86_64 Linux (`Hygon C86 7185`, Linux 3.10, unprivileged 7-instruction **`linux-seccomp-bpf`** blocking IPv4/IPv6 sockets with `EPERM`, passing **`164/164` HumanEval in `6.34 s` / `30.9 ms` P50**). Full Linux report: [benchmarks/results/linux_x86.json](benchmarks/results/linux_x86.json).

---

## Architecture

```text
┌─────────────────────────────────────────────────────────────────────────┐
│  L3  Ultra-Thin Harness (sdks/python/aos_sdk.py — <120 LOC)             │
│      Trust the LLM for planning & code gen. Zero workflow bloat.        │
├─────────────────────────────────────────────────────────────────────────┤
│  L2  Cell Gateway (crates/aos-gateway)                                  │
│      Sole egress · Taint IFC · ProxyCap · 96B HMAC-SHA256 Wire Frames   │
├─────────────────────────────────────────────────────────────────────────┤
│  L1  AOS Kernel Substrate (crates/aos-kernel, aos-ipc, aos-sandbox)     │
│      CapTable (attenuation + recursive revoke) · mmap SharedRing        │
│      Two-tier Ephemeral Tool Forge · SHA-256 Causal AuditChain          │
├─────────────────────────────────────────────────────────────────────────┤
│  L0  Host OS Kernel Boundary                                            │
│      Linux namespaces / Landlock / seccomp / memfd  |  macOS Seatbelt   │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## Quickstart & Reproduction

```bash
# 1. Run all unit tests (NIST SHA-256, RFC 4231 HMAC, CapTable, Seatbelt Sandbox, Federation)
cargo test --workspace

# 2. Run all 4 comparative benchmark suites and write verifiable JSON
cargo run --release -p aos-cli -- bench all --out benchmarks/results/latest.json

# 3. Run the live Confused Deputy + Revocation + Merkle Audit demo
./target/release/aos demo

# 4. Run LLM-style disposable code via the ultra-thin Python SDK
python3 sdks/python/aos_sdk.py

# 5. Launch the interactive Project Page locally
python3 -m http.server 8080 -d site
```

---

## Documentation & RFCs

- [Design Philosophy & Critique of Existing Stacks](docs/PHILOSOPHY.md)
- [Evaluation Methodology & Threat Model](docs/EVALUATION.md)
- [RFC 0001 — Core Primitives & Exact 96-Byte Wire Format](docs/rfcs/0001-primitives.md)
- [RFC 0002 — Capability Attenuation, Recursive Revocation & Taint-Aware Egress](docs/rfcs/0002-capability-and-taint.md)
- [RFC 0003 — Ephemeral Tool Forge (Disposable Code Execution)](docs/rfcs/0003-ephemeral-sandbox.md)
- [RFC 0004 — Cell Federation & Unified Local-to-Remote Capabilities](docs/rfcs/0004-cell-federation.md)

## Repository Layout

- `crates/aos-proto` — Zero-dependency primitives, exact 96-byte `FrameHeader`, FIPS 180-4 SHA-256, RFC 4231 HMAC-SHA256, Merkle root.
- `crates/aos-ipc` — Real POSIX `mmap` lock-free SPSC `SharedRing` & zero-copy `SharedMemory` pool.
- `crates/aos-kernel` — `AgentCell`, `CapTable`, recursive revocation + ring severance, taint-aware IFC, causal `AuditLog`.
- `crates/aos-sandbox` — Tier-1 deterministic gas-metered `MicroVm` + Tier-2 OS-enforced disposable sandbox (`sandbox-exec` Seatbelt on macOS / isolated POSIX on Linux).
- `crates/aos-gateway` — Uniform `CapChannel` trait (`LocalCellChannel` vs `GatewayProxyChannel`), HMAC-authenticated binary protocol, fault injector.
- `crates/aos-bench` — Head-to-head comparative benchmark & 24-scenario security evaluation suite.
- `crates/aos-cli` — `aos` CLI (`bench`, `demo`, `sandbox-run`).
- `sdks/python/aos_sdk.py` — Ultra-thin Python harness (<120 LOC).
- `site/` — Interactive Project Page wired directly to `site/data/benchmarks.json`.

## License

Dual-licensed under Apache-2.0 or MIT.
