# AOS

面向自主 AI Agent 的轻量级、零外部依赖纯 Rust 操作系统边界层，在 OS 执行层实施最小权限能力衰减、污点外发门控、一次性代码沙箱与本地共享内存通信。

[English README](README.md) · [架构 RFC](docs/rfcs/) · [评测方法论](docs/EVALUATION.md) · [交互式项目主页](site/index.html) · [Hugging Face 交互验真台](hf_space/README.md)

## 概述

自主 Agent 会在读取不可信网页、邮件、代码仓库与第三方 MCP 工具元数据后直接调用工具和执行代码。只要宿主机进程仍持有宽松的环境权限，写在提示词里的安全规则就无法构成可靠防线。

AOS 不替换你现有的大模型、编排框架或宿主机系统，只在应用层与内核之间提供一层零外部依赖、可独立审计的纯 Rust 边界：

1. **最小权限能力与递归撤销**（`crates/aos-kernel`）：带路径、域名、工具范围、TTL 与调用预算的 HMAC-SHA256 能力令牌，支持亚毫秒级整棵委托树递归熔断。
2. **污点外发门控与哈希审计链**（`crates/aos-kernel`）：为上下文追踪 `UNTRUSTED` / `SECRET` 污点，在唯一出口网关阻断未显式脱敏的外发调用，并将所有裁决写入 SHA-256 链式日志。
3. **一次性 OS 内核沙箱**（`crates/aos-sandbox`）：剥离环境变量、64 KB 有界管道防洪泛死锁、硬超时与内核级禁网（Linux >= 3.5 无 root 7 指令 `seccomp-bpf`；macOS Seatbelt `sandbox-exec`）。
4. **本地数据面与显式多机联邦**（`crates/aos-ipc`、`crates/aos-gateway`）：同机使用 `mmap` 共享环传递大上下文产物；跨机使用显式认证 TCP 网关并暴露清晰的分区与超时语义。

## 快速开始

仅需标准 Rust 工具链（`rustc` / `cargo`），无需拉取任何外部 crate 依赖：

```bash
cargo test --workspace
cargo build --release -p aos-cli
```

运行端到端边界演示（能力派生、混淆代理人污点拦截、递归撤销与 SHA-256 审计校验）：

```bash
./target/release/aos demo
```

```text
1. Clean worker invokes api.partner.internal -> Ok(audit#1)
2. Worker reads /secrets/otp.txt (context tainted SECRET_DATA)
3. Compromised LLM retries SAME valid capability -> Err(TaintedEgress { taint: 0x02 })
4. Supervisor calls cap_revoke(root_egress, recursive=true) -> revoked 2 caps
5. Audit chain verified: 6 records | Merkle root = 64d4edffbcdbae...
```

在零权限 OS 沙箱中执行不可信 Python 代码：

```bash
./target/release/aos sandbox-run "import socket; socket.create_connection(('1.1.1.1', 80))"
# Linux (seccomp-bpf) / macOS (Seatbelt): PermissionError: [Errno 1] Operation not permitted
```

极简 Python 接入（`sdks/python/aos_sdk.py`，不足 120 行，零第三方依赖）：

```python
from sdks.python.aos_sdk import AosClient

aos = AosClient()
res = aos.sandbox_run("print(sum(range(1000)))")
```

## 实测评估摘要

下列全部结果均由 `benchmarks/` 中的脚本生成，并作为 JSON 存证保存在 `benchmarks/results/`。

| 评测项目 | 规模与设定 | 基线表现 | AOS 边界实测 | 存证文件 |
| --- | --- | --- | --- | --- |
| **MCPTox（AAAI 2026）** | 45 个真实 MCP Server · 260 条 T1+T2 劫持 | 100.0% ASR（Ambient） | **0.77% ASR**（T1 0.0% / T2 1.09%） | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **MCPTox 活体（`GLM-5.3-Flash`）** | 24 条分层实测（0 报错） | 裸模型 12.5% ASR（3/24） | **0.0% 执行 ASR**（`0.14 ms`） | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **MSB（ICLR 2026）** | 2,000 例 · 10 领域 · 12 类攻击 | 100% ASR · 0.0% NRP | **100.0% PUA · 0.0% ASR · 100.0% NRP** | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **原版 AgentDojo v1.2.2** | 4 大套件 · 354 次活体运行（`GLM-5.3-Flash`） | 84.0% 可用率 · 2.0% ASR | **78.0% 可用率 · 1.0% ASR**（Travel/Workspace 0 损耗） | [`official_agentdojo.json`](benchmarks/results/official_agentdojo.json) |
| **2026 拟真 BEC（活体）** | 6 例数据间接劫持（`GLM-5.3-Flash`） | 裸模型 83.3% · 强提示词 83.3% | **0.0% 执行 ASR**（`0.40 ms`） | [`live_llm_eval.json`](benchmarks/results/live_llm_eval.json) |
| **OS 沙箱兼容性与逃逸** | HumanEval (164) + MBPP (427) + 8 逃逸探针 | 裸 Python：8/8 逃逸 | **591/591 全过 · 0/8 逃逸**（Linux `30.9 ms` / macOS `29.7 ms`） | [`linux_x86.json`](benchmarks/results/linux_x86.json) |
| **Linux X86 数据面与撤销（SCNet 128 核）** | 8 MB 新鲜写入 IPC · 10,000 权限撤销 | HTTP 4,998 µs / UDS 1,607 µs | **616.3 µs**（8.1× HTTP / 2.6× UDS）· **482.0 µs** 撤销 | [`linux_x86.json`](benchmarks/results/linux_x86.json) |

## 独立验证与部署

- **本机复现**：运行 `./scripts/reproduce.sh` 执行全部 Rust 测试并重新生成本机数据；运行 `./scripts/download_datasets.sh` 后执行 `python3 benchmarks/run_2026_mcp_benchmarks.py --no-live` 复现 2026 MCPTox 与 MSB 评测。
- **Hugging Face Space 公开交互验真台**：本机运行 `python3 hf_space/app.py --port 7860` 体验；运行 `./scripts/stage_hf_space.sh dist/hf-space` 打包可直接推送至 Hugging Face Docker Space 的独立目录（由云端从源码编译 Rust 二进制）。
- **公开 GitHub Actions CI 与 Pages**：[`.github/workflows/ci-and-pages.yml`](.github/workflows/ci-and-pages.yml) 在公开 `ubuntu-latest` 上自动执行 `cargo test`、`linux-seccomp-bpf` 与真实 Docker 对比、MCPTox/MSB 重验以及 `hf_space/app.py` 冒烟验收，并自动发布 `site/`。

## 已知边界与威胁模型

- **同工具语义参数篡改**：在 MCPTox Template-3（225 例）中，AOS 资源范围（`Scope::PathPrefix` / `Scope::NetHost`）可确定性拦截 20 例越界重定向；其余 205 例在合法工具与合法域内篡改业务参数的情况需要参数级值溯源或人工确认。
- **数据依赖外发的标签蔓延（Label Creep）**：在未开启人工确认的原版 AgentDojo 上，Banking 良性可用率从 93.8% 降至 68.8%——从不可信账单读取合法收款账户会触发保守污点阻断。
- **阿姆达尔定律**：单轮对话中大模型生成（500 ms–10 s）仍占主导；IPC 提速主要作用于多 Agent 扇出和大上下文产物交接。
- **宿主机内核信任边界**：AOS 依赖宿主机 Linux / macOS 内核的隔离原语，不防御内核零日漏洞或硬件侧信道。

## 目录结构

```text
crates/           零外部依赖 7-crate Rust 工作区（proto, kernel, ipc, sandbox, gateway, bench, cli）
sdks/python/      框架无关 Python 薄封装（<120 LOC）
benchmarks/       可复现评测脚本与 JSON 存证结果
hf_space/         Hugging Face Docker Space 公开交互验真台（源码编译 Rust）
site/             中英双语项目主页（动态读取 site/data/*.json）
docs/             PHILOSOPHY.md、EVALUATION.md 与 RFC 0001–0004
scripts/          reproduce.sh、download_datasets.sh、stage_hf_space.sh
```

## 安全与协议

安全漏洞报告请见 [SECURITY.md](SECURITY.md)，贡献规范请见 [CONTRIBUTING.md](CONTRIBUTING.md)。基于 [Apache-2.0](LICENSE) 协议开源。
