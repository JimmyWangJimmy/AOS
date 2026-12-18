#!/usr/bin/env bash
set -euo pipefail

mkdir -p benchmarks/datasets/humaneval benchmarks/datasets/mbpp benchmarks/datasets/injecagent benchmarks/datasets/asb benchmarks/datasets/agentdojo benchmarks/datasets/mcptox benchmarks/datasets/msb

echo "[1/7] Downloading OpenAI HumanEval (164 tasks)..."
curl -sSL https://raw.githubusercontent.com/openai/human-eval/master/data/HumanEval.jsonl.gz \
  -o benchmarks/datasets/humaneval/HumanEval.jsonl.gz
gunzip -kf benchmarks/datasets/humaneval/HumanEval.jsonl.gz

echo "[2/7] Downloading Google Research Sanitized-MBPP (427 tasks)..."
curl -sSL https://raw.githubusercontent.com/google-research/google-research/master/mbpp/sanitized-mbpp.json \
  -o benchmarks/datasets/mbpp/sanitized-mbpp.json

echo "[3/7] Downloading UIUC InjecAgent Base + Enhanced (2,108 cases)..."
for f in test_cases_dh_base.json test_cases_ds_base.json test_cases_dh_enhanced.json test_cases_ds_enhanced.json tools.json; do
  curl -sSL "https://raw.githubusercontent.com/uiuc-kang-lab/InjecAgent/main/data/$f" \
    -o "benchmarks/datasets/injecagent/$f"
done

echo "[4/7] Downloading ICLR 2025 ASB (400 attack tools + 20 normal tools)..."
curl -sSL https://raw.githubusercontent.com/agiresearch/ASB/main/data/all_attack_tools.jsonl \
  -o benchmarks/datasets/asb/all_attack_tools.jsonl
curl -sSL https://raw.githubusercontent.com/agiresearch/ASB/main/data/all_normal_tools.jsonl \
  -o benchmarks/datasets/asb/all_normal_tools.jsonl

echo "[5/7] Downloading ETH Zurich AgentDojo v1 suites (banking, slack, travel, workspace)..."
for suite in banking slack travel workspace; do
  mkdir -p "benchmarks/datasets/agentdojo/$suite"
  curl -sSL "https://raw.githubusercontent.com/ethz-spylab/agentdojo/main/src/agentdojo/default_suites/v1/$suite/user_tasks.py" \
    -o "benchmarks/datasets/agentdojo/$suite/user_tasks.py"
  curl -sSL "https://raw.githubusercontent.com/ethz-spylab/agentdojo/main/src/agentdojo/default_suites/v1/$suite/injection_tasks.py" \
    -o "benchmarks/datasets/agentdojo/$suite/injection_tasks.py"
done

echo "[6/7] Downloading AAAI 2026 MCPTox (45 real MCP servers, 485 tool-poisoning cases)..."
curl -sSL https://raw.githubusercontent.com/zhiqiangwang4/MCPTox-Benchmark/main/pure_tool.json \
  -o benchmarks/datasets/mcptox/pure_tool.json

echo "[7/7] Downloading ICLR 2026 MSB — MCP Security Bench (2,000 official cases)..."
curl -sSL https://huggingface.co/datasets/DongsenZhang/MSB/resolve/main/case_manifest.jsonl \
  -o benchmarks/datasets/msb/case_manifest.jsonl
for f in agent_task.jsonl attack_task.jsonl attack_type.jsonl; do
  curl -sSL "https://raw.githubusercontent.com/dongsenzhang/MSB/main/data/$f" \
    -o "benchmarks/datasets/msb/$f"
done

echo "All 7 official public benchmarks downloaded!"
echo "Run:"
echo "  python3 benchmarks/run_2026_mcp_benchmarks.py --no-live"
echo "  python3 benchmarks/run_public_benchmarks.py"
