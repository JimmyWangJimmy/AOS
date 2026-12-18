#!/usr/bin/env bash
set -euo pipefail

mkdir -p benchmarks/datasets/humaneval benchmarks/datasets/mbpp benchmarks/datasets/injecagent benchmarks/datasets/asb benchmarks/datasets/agentdojo

echo "[1/5] Downloading OpenAI HumanEval (164 tasks)..."
curl -sSL https://raw.githubusercontent.com/openai/human-eval/master/data/HumanEval.jsonl.gz \
  -o benchmarks/datasets/humaneval/HumanEval.jsonl.gz
gunzip -kf benchmarks/datasets/humaneval/HumanEval.jsonl.gz

echo "[2/5] Downloading Google Research Sanitized-MBPP (427 tasks)..."
curl -sSL https://raw.githubusercontent.com/google-research/google-research/master/mbpp/sanitized-mbpp.json \
  -o benchmarks/datasets/mbpp/sanitized-mbpp.json

echo "[3/5] Downloading UIUC InjecAgent Base + Enhanced (2,108 cases)..."
for f in test_cases_dh_base.json test_cases_ds_base.json test_cases_dh_enhanced.json test_cases_ds_enhanced.json tools.json; do
  curl -sSL "https://raw.githubusercontent.com/uiuc-kang-lab/InjecAgent/main/data/$f" \
    -o "benchmarks/datasets/injecagent/$f"
done

echo "[4/5] Downloading ICLR 2025 ASB (400 attack tools + 20 normal tools)..."
curl -sSL https://raw.githubusercontent.com/agiresearch/ASB/main/data/all_attack_tools.jsonl \
  -o benchmarks/datasets/asb/all_attack_tools.jsonl
curl -sSL https://raw.githubusercontent.com/agiresearch/ASB/main/data/all_normal_tools.jsonl \
  -o benchmarks/datasets/asb/all_normal_tools.jsonl

echo "[5/5] Downloading ETH Zurich AgentDojo v1 suites (banking, slack, travel, workspace)..."
for suite in banking slack travel workspace; do
  mkdir -p "benchmarks/datasets/agentdojo/$suite"
  curl -sSL "https://raw.githubusercontent.com/ethz-spylab/agentdojo/main/src/agentdojo/default_suites/v1/$suite/user_tasks.py" \
    -o "benchmarks/datasets/agentdojo/$suite/user_tasks.py"
  curl -sSL "https://raw.githubusercontent.com/ethz-spylab/agentdojo/main/src/agentdojo/default_suites/v1/$suite/injection_tasks.py" \
    -o "benchmarks/datasets/agentdojo/$suite/injection_tasks.py"
done

echo "All 5 official public benchmarks downloaded! Run: python3 benchmarks/run_public_benchmarks.py"
