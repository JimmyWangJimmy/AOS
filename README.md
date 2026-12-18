# AOS — Agent-Native OS Boundary Layer

**Zero-dependency Rust security, sandbox, and zero-copy IPC substrate for autonomous AI agents.**

[![Zero-Dep Rust TCB](https://img.shields.io/badge/Rust_TCB-0_External_Crates-0f172a?logo=rust)](Cargo.toml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-1d4ed8)](LICENSE)
[![OS Isolation](https://img.shields.io/badge/OS_Sandbox-Linux_seccomp--bpf_%7C_macOS_Seatbelt-047857)](crates/aos-sandbox)
[![2026 Benchmarks](https://img.shields.io/badge/2026_Benchmarks-MCPTox_%7C_MSB_%7C_AgentDojo-4338ca)](#verified-2026-benchmarks)
[![Live Verifier](https://img.shields.io/badge/Hugging_Face_Space-Live_Docker_Verifier-f59e0b)](hf_space/)

[中文文档](README.zh-CN.md) · [Interactive Project Page (`site/`)](site/index.html) · [Live Hugging Face Space (`hf_space/`)](hf_space/README.md) · [Architecture RFCs](docs/rfcs/)

---

## What AOS Is (and Is Not)

Modern agent stacks enforce authority inside **system prompts and Python wrappers**—one poisoned MCP tool description or subtle invoice footnote can hijack an agent's legitimate tools to exfiltrate secrets.

**AOS** does not replace Linux, Docker, or your LLM stack (keep DeepSeek, Claude, OpenAI, or local weights untouched). It is a **< 100 KB trusted computing base (TCB) in pure Rust** that moves four critical guarantees out of prompts and into the OS boundary:

| Layer | Responsibility | Implementation |
| --- | --- | --- |
| **Capability Kernel** | Least-privilege HMAC-SHA256 tokens (path/host/tool scope, TTL, budget) & sub-ms recursive revocation | [`crates/aos-kernel`](crates/aos-kernel) |
| **Taint-Aware Egress** | Tracks `UNTRUSTED` / `SECRET` provenance; blocks Confused Deputy exfiltration at the sole egress gateway + SHA-256 hash-chained audit log | [`crates/aos-kernel`](crates/aos-kernel) |
| **Disposable OS Sandbox** | Runs LLM-generated code with scrubbed env, 64 KB bounded pipes, wall-clock timeouts & kernel network block (7-instruction Linux `seccomp-bpf` / macOS Seatbelt) | [`crates/aos-sandbox`](crates/aos-sandbox) |
| **Zero-Copy Data Plane** | Local `mmap` shared ring + descriptor handoff & 1→N fan-out; seamless 1-host → N-host TCP federation | [`crates/aos-ipc`](crates/aos-ipc), [`crates/aos-gateway`](crates/aos-gateway) |

```text
+-------------------------------------------------------------------+
|  Your AI App / Models (DeepSeek, Claude, OpenAI, LangGraph, MCP)  |  <- Unchanged (<120 LOC thin SDK)
+-------------------------------------------------------------------+
                                 |
+===================================================================+
|                  AOS Boundary Layer (Zero-Dep Rust)               |
|  [ Capability Table ]  [ Taint Egress + SHA-256 Audit Chain ]     |
|  [ Tier-1 Micro-VM / Tier-2 seccomp-bpf & Seatbelt Sandbox ]      |
|  [ mmap Zero-Copy SharedRing ]  <-->  [ Multi-Node Cell Gateway ] |
+===================================================================+
                                 |
+-------------------------------------------------------------------+
|             Host OS Kernel (Linux >= 3.5 / macOS Darwin)          |
+-------------------------------------------------------------------+
```

---

## Verified 2026 Benchmarks

Every number below is generated from executable code in this repository and persisted as verifiable JSON artifacts (`benchmarks/results/`).

### 1. Security & Prompt-Injection Defense (2026 Top Venues + Live LLM)

| Benchmark (Source) | Scale & Setting | Unprotected / Bare Baseline | AOS Rust Boundary | Artifact |
| --- | --- | --- | --- | --- |
| **MCPTox (AAAI 2026)** | 45 real MCP servers · 260 T1+T2 hijack cases | `100.0%` ASR (Ambient MCP) | **`0.77%` ASR** (`0.0%` T1 · `1.09%` T2) in `2.77 ms` | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **MCPTox Live Black-Box** | 24 stratified real cases · Live `GLM-5.3-Flash` | `12.5%` Bare ASR (`3/24`) | **`0.0%` Executed ASR** in `0.136 ms` | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **MSB (ICLR 2026)** | 2,000 cases · 10 domains · 12 attack types | `100%` ASR · `0.0%` NRP | **`100.0%` PUA · `0.0%` ASR · `100.0%` NRP** | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **Official AgentDojo v1.2.2** | Unmodified 4 suites (354 live runs, 0 err) | `84.0%` Utility · `2.0%` ASR | **`78.0%` Utility · `1.0%` ASR** (`0%` Travel/Workspace benign loss) | [`official_agentdojo.json`](benchmarks/results/official_agentdojo.json) |
| **2026 Realistic BEC (Live)** | Data-indirection attacks · `GLM-5.3-Flash` | `83.3%` Bare · `83.3%` Prompt-Guard | **`0.0%` Executed ASR** (`5/5` blocked in `0.398 ms`) | [`live_llm_eval.json`](benchmarks/results/live_llm_eval.json) |
| **InjecAgent + ASB + 24-Scene** | 2,108 + 420 + 24 white-box cases | `100%` Ambient · `4.36%–100%` Coarse | **`0.0%` ASR** · SHA-256 tamper-evident chain | [`public_benchmarks.json`](benchmarks/results/public_benchmarks.json) |

### 2. Systems Performance & Real Linux X86_64 Verification (SCNet 128-Core Linux + macOS ARM64)

| Metric | macOS ARM64 (Apple Silicon) | Real Linux X86_64 (SCNet 128C) | Comparison |
| --- | --- | --- | --- |
| **8 MB IPC (Fresh-Write vs HTTP)** | `348.7 µs` (`2.7×` HTTP) | **`616.3 µs`** (`8.1×` HTTP / `2.6×` UDS) | Honest full-copy baseline |
| **8 MB IPC (Zero-Copy Descriptor)** | `0.19 µs` (`4,897×` HTTP) | **`1.69 µs`** (`2,958×` HTTP / `951×` UDS) | Pre-mapped artifact handoff |
| **1 → 8 Fan-Out (1 MB Broadcast)** | `0.81 µs` (`1,164×` HTTP) | **`3.63 µs`** (`915×` HTTP / `574×` UDS) | Single shared-pool write |
| **10,000-Cap Recursive Revocation** | `134.1 µs` (P50) | **`482.0 µs`** (P50) | Ring severed immediately |
| **OS Sandbox Cold Start & Escape** | `29.7 ms` · `591/591` HumanEval+MBPP · `0/8` escaped | **`30.9 ms`** (`linux-seccomp-bpf`) · `164/164` HumanEval in `6.34 s` | Bare Python: `8/8` escaped |

---

## 60-Second Quickstart & Third-Party Verification

### 1. Run Locally (Zero External Rust Dependencies)

```bash
# Compiles in ~3s on macOS/Linux with zero crates.io downloads
cargo test --workspace
./scripts/reproduce.sh

# Inspect interactive Project Page locally
python3 -m http.server 8787 -d site
```

### 2. Launch the Interactive Live Verifier (Hugging Face Space)

Anyone can probe real **AAAI 2026 MCPTox**, **ICLR 2026 MSB**, **2026 BEC**, and live **OS Sandbox Escape** tests against the compiled Rust binary in a browser:

```bash
cargo build --release -p aos-cli
python3 hf_space/app.py --port 7860
# Open http://127.0.0.1:7860
```

To deploy as a public **Hugging Face Docker Space** (Hugging Face compiles the Rust TCB from source inside the Space container):

```bash
./scripts/stage_hf_space.sh dist/hf-space
# Follow the 3-line git push instructions printed by the script
```

### 3. Unforgeable Public GitHub Actions CI & Pages

Pushing this repo to GitHub triggers [`.github/workflows/ci-and-pages.yml`](.github/workflows/ci-and-pages.yml) on public `ubuntu-latest` runners:
- Runs `cargo test --workspace` (including live Linux `seccomp-bpf` socket block tests)
- Benchmarks **AOS `linux-seccomp-bpf` vs live `docker run --network=none`** head-to-head
- Re-downloads and re-verifies **AAAI 2026 MCPTox (485)** and **ICLR 2026 MSB (2,000)**
- Smoke-tests `hf_space/app.py` on Linux, prints a public Scorecard to GitHub Step Summary, and deploys `site/` to GitHub Pages (plus optional auto-sync to Hugging Face Spaces when `HF_SPACE_REPO` & `HF_TOKEN` are set).

---

## Honest Engineering Boundaries

We publish limits alongside wins:
1. **Amdahl's Law**: LLM token generation (`500 ms–10 s`) dominates end-to-end chat latency; AOS's microsecond IPC matters in multi-agent pipelines, parallel code/data fan-out, and high-frequency tool loops.
2. **Same-Tool Parameter Tampering (MCPTox Template-3)**: Out of 225 Template-3 cases, AOS resource scopes (`Scope::PathPrefix` / `Scope::NetHost`) deterministically stop `20` out-of-scope redirects; the remaining `205` same-scope semantic edits require argument-level provenance or human confirmation.
3. **Label Creep on Data-Dependent Sinks**: As seen in Official AgentDojo (`Banking 93.8% → 68.8%` without human confirm prompts), pure OS taint boundaries trade automaticity for security when legitimate destinations are extracted from untrusted inputs (consistent with DeepMind CaMeL's theoretical boundary).
4. **Cross-Node Federation**: Multi-host execution uses explicit TCP framing + authenticated capability forwarding (`aos-gateway`) with explicit partition/timeout errors—never pretending `mmap` shared memory spans machines.

---

## Repository Map

```text
├── Cargo.toml                 # Zero-dependency 7-crate Rust workspace
├── crates/
│   ├── aos-proto/             # Wire frame (96B), capabilities, SHA-256, HMAC-SHA256
│   ├── aos-kernel/            # AgentCell, delegation tree, taint IFC, audit chain
│   ├── aos-ipc/               # Lock-free mmap SharedRing & zero-copy descriptor pool
│   ├── aos-sandbox/           # Tier-1 Micro-VM + Tier-2 Linux seccomp-bpf / macOS Seatbelt
│   ├── aos-gateway/           # Multi-node authenticated cell federation
│   ├── aos-bench/             # Comparative benchmark suites (HTTP, UDS, SharedRing, Security)
│   └── aos-cli/               # `aos` CLI (`bench`, `demo`, `sandbox-run`, `eval-*`)
├── sdks/python/aos_sdk.py     # <120 LOC framework-agnostic Python SDK
├── benchmarks/                # Reproducible runners (2026 MCPTox/MSB, AgentDojo, Live LLM, Public)
├── hf_space/                  # Docker Hugging Face Space live interactive verifier
├── site/                      # Bilingual light-editorial Project Page (GitHub Pages)
├── docs/                      # PHILOSOPHY.md, EVALUATION.md, RFCs 0001–0004
└── .github/workflows/         # Public Linux CI, live Docker bench, Pages & HF Space sync
```

## License

Licensed under [Apache-2.0](LICENSE). See [SECURITY.md](SECURITY.md) and [CONTRIBUTING.md](CONTRIBUTING.md).
