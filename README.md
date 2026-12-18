# AOS

**OS-enforced security, 30 ms code sandboxes, and shared-memory IPC for autonomous AI agents.**

Keep your existing LLMs (DeepSeek, Claude, OpenAI) and agent code untouched. AOS adds a zero-dependency Rust boundary layer between your agent and the host kernel.

[中文说明](README.zh-CN.md) · [Live Project Page](https://jimmywangjimmy.github.io/AOS/) · [Public CI Scorecard](https://github.com/JimmyWangJimmy/AOS/actions) · [Live Hugging Face Space](hf_space/README.md) · [Full Benchmarks & Threat Model](docs/benchmarks/README.md)

---

## Impact at a Glance

- **Stop attacks prompt-guards miss (`83.3% → 0%`)**: Live `GLM-5.3-Flash` BEC attacks still bypass strong security system prompts (`83.3%` ASR); AOS hard-blocks them in `0.4 ms` (`0.0%` executed). On 2026 top-venue MCP benchmarks: **AAAI 2026 MCPTox** tool hijacking drops `100% → 0.77%` (`0.0%` live), and **ICLR 2026 MSB** (2,000 cases) reaches **`100%` NRP**.
- **30 ms zero-authority code sandboxes (`0/8` escapes)**: Runs LLM-generated Python with scrubbed env, bounded 64 KB pipes, and kernel network blocking (Linux `seccomp-bpf` / macOS Seatbelt). **`591/591`** HumanEval + MBPP tasks pass while all **`8/8`** escape probes are blocked.
- **8×–915× faster local IPC & `< 0.5 ms` kill switch**: Measured on 128-core Linux X86—`8.1×` faster 8 MB fresh-write transfer, `915×` faster 1→8 fan-out broadcast, and `0.48 ms` global revocation of `10,000` delegated child capabilities.

*Complete per-suite tables, AgentDojo v1.2.2 results, ablations, and explicit boundaries live in [`docs/benchmarks/README.md`](docs/benchmarks/README.md).*

---

## Quickstart (3 Seconds, Zero External Crates)

```bash
cargo test --workspace
cargo build --release -p aos-cli
./target/release/aos demo
```

```text
1. Clean worker invokes api.partner.internal -> Ok(audit#1)
2. Worker reads /secrets/otp.txt (context tainted SECRET_DATA)
3. Compromised LLM retries SAME valid capability -> Err(TaintedEgress { taint: 0x02 })
4. Supervisor calls cap_revoke(root_egress, recursive=true) -> revoked 2 caps
5. Audit chain verified: 6 records | Merkle root = 64d4edffbcdbae...
```

Run untrusted Python inside the OS sandbox:

```bash
./target/release/aos sandbox-run "import socket; socket.create_connection(('1.1.1.1', 80))"
# Blocked by kernel (Linux seccomp-bpf / macOS Seatbelt): PermissionError: [Errno 1] Operation not permitted
```

Adopt in Python (`sdks/python/aos_sdk.py`, < 120 LOC):

```python
from sdks.python.aos_sdk import AosClient
res = AosClient().sandbox_run("print(sum(range(1000)))")
```

---

## Independent Verification

- **Interactive Verifier (Hugging Face Space)**: `python3 hf_space/app.py --port 7860` (or `./scripts/stage_hf_space.sh dist/hf-space` to deploy as a Docker Space compiled from source by Hugging Face).
- **Local Reproduction**: `./scripts/reproduce.sh`
- **Public Linux CI & GitHub Pages**: [`.github/workflows/ci-and-pages.yml`](.github/workflows/ci-and-pages.yml) runs Rust tests, live `linux-seccomp-bpf` vs `docker run` cold-start benchmarks, and 2026 MCPTox/MSB re-verification on public `ubuntu-latest` runners.

## Repository Layout

```text
crates/            Zero-dependency 7-crate Rust TCB (proto, kernel, ipc, sandbox, gateway, bench, cli)
sdks/python/       <120 LOC framework-agnostic Python SDK
hf_space/          Docker Hugging Face Space interactive verifier
site/              Bilingual Project Page (GitHub Pages)
benchmarks/        Reproducible runners & verified JSON artifacts
docs/              Architecture RFCs (docs/rfcs/) & full benchmark report (docs/benchmarks/)
```

Licensed under [Apache-2.0](LICENSE) · [Security Policy](SECURITY.md) · [Contributing](CONTRIBUTING.md)
