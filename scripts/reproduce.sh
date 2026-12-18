#!/usr/bin/env bash
set -euo pipefail

echo "[1/4] Running all Rust workspace unit tests..."
cargo test --workspace

echo "[2/4] Running release comparative benchmarks -> benchmarks/results/latest.json..."
cargo run --release -p aos-cli -- bench all --out benchmarks/results/latest.json

echo "[3/4] Syncing verified benchmark results -> site/data/benchmarks.json..."
mkdir -p site/data
cp benchmarks/results/latest.json site/data/benchmarks.json

echo "[4/4] Running live boundary demo & ultra-thin Python SDK check..."
./target/release/aos demo
python3 sdks/python/aos_sdk.py
python3 -m examples.dispatch
python3 -m unittest discover -s tests

echo ""
echo "Local core checks passed! Serve the Project Page locally with:"
echo "  python3 -m http.server 8080 -d site"
