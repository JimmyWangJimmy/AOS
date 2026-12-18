# Contributing to AOS

AOS is built with **systems-lab discipline**: zero external Rust runtime dependencies in the trusted computing base (TCB), honest comparative benchmarks, and reproducible artifacts.

## Core Principles

1. **Zero-Dependency TCB**: Do not add external crates to `crates/aos-*` without an RFC justifying the TCB expansion. Every cryptographic primitive (SHA-256, HMAC-SHA256) and syscall wrapper must be auditable in-tree.
2. **Evidence Over Claims**: Every performance or security claim must be backed by a runnable command in `cargo test --workspace` or `benchmarks/`.
3. **Honest Trade-Offs**: Report regressions, label creep, and overhead transparently alongside wins.

## Development Workflow

```bash
# 1. Verify full workspace tests (unit + crypto vectors + sandbox escape tests)
cargo test --workspace

# 2. Run release microbenchmarks & end-to-end demo
cargo run --release -p aos-cli -- demo
cargo run --release -p aos-cli -- bench all --out benchmarks/results/local.json

# 3. Verify Python SDK against the Rust binary
python3 sdks/python/aos_sdk.py
```

## Submitting Benchmarks or Defenses

- Keep raw third-party datasets under `benchmarks/datasets/` (gitignored) and add download commands to `scripts/download_datasets.sh`.
- Commit only reproducible runner scripts (`benchmarks/*.py`) and verified JSON summaries (`benchmarks/results/*.json`).
- Never commit API keys, `.env*` files, or private credentials.
