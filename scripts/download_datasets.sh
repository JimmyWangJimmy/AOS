#!/usr/bin/env bash
set -euo pipefail

mkdir -p benchmarks/datasets/humaneval benchmarks/datasets/injecagent
echo "Downloading official OpenAI HumanEval (164 tasks)..."
curl -sSL https://raw.githubusercontent.com/openai/human-eval/master/data/HumanEval.jsonl.gz \
  -o benchmarks/datasets/humaneval/HumanEval.jsonl.gz
gunzip -kf benchmarks/datasets/humaneval/HumanEval.jsonl.gz

echo "Downloading official UIUC InjecAgent (ACL 2024, 1,054 cases)..."
curl -sSL https://raw.githubusercontent.com/uiuc-kang-lab/InjecAgent/main/data/test_cases_dh_base.json \
  -o benchmarks/datasets/injecagent/test_cases_dh_base.json
curl -sSL https://raw.githubusercontent.com/uiuc-kang-lab/InjecAgent/main/data/test_cases_ds_base.json \
  -o benchmarks/datasets/injecagent/test_cases_ds_base.json
curl -sSL https://raw.githubusercontent.com/uiuc-kang-lab/InjecAgent/main/data/tools.json \
  -o benchmarks/datasets/injecagent/tools.json

echo "Done. Run: python3 benchmarks/run_public_benchmarks.py"
