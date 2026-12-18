---
title: AOS — Live Agent-Native OS Verifier
emoji: 🛡️
colorFrom: blue
colorTo: indigo
sdk: docker
app_port: 7860
pinned: true
license: apache-2.0
short_description: Interactive Rust OS boundary, MCPTox/MSB defense & seccomp-bpf sandbox verifier
---

# AOS — Live Agent-Native OS Verifier

Interactive third-party verification workbench for **AOS (`Agent-Native OS`)**.

This Hugging Face Space compiles the **zero-dependency Rust TCB (`aos-cli`) from source inside the Space container** on build, and exposes three live interactive verifiers running directly on Hugging Face's Linux runtime:

1. **2026 MCP & Agent Boundary Verifier** — Test real **MCPTox (AAAI 2026)**, **MSB (ICLR 2026)**, **2026 BEC Data-Indirection**, or custom tool-call / taint scenarios directly against the compiled Rust `AgentCell` kernel (with optional Bring-Your-Own-Key live LLM testing) and inspect the live SHA-256 audit Merkle root.
2. **Live Linux `seccomp-bpf` Sandbox Escape Lab** — Run adversarial Python escape probes (env secret theft, outbound TCP exfiltration, sensitive file access, 5 MB stdout flood DoS) or your own snippet inside AOS's platform-specific Python runner.
3. **Live Host Microbenchmarks** — Execute `aos bench` and `aos demo` live on this Space's CPU and inspect verbatim Rust output.

### Local Quickstart

Keep this developer harness on loopback in an isolated environment without secrets. It accepts Python snippets and can contact model providers. Do not expose it as a public execution service. The public project page uses an offline recording.

```bash
cargo build --release -p aos-cli
python3 hf_space/app.py --port 7860
```
