# AOS — 面向 AI Agent 的操作系统边界层

**面向自主 AI Agent 的零依赖纯 Rust 安全边界、OS 级沙箱与零拷贝通信底座。**

[![Zero-Dep Rust TCB](https://img.shields.io/badge/Rust_TCB-0_外部依赖-0f172a?logo=rust)](Cargo.toml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-1d4ed8)](LICENSE)
[![OS Isolation](https://img.shields.io/badge/OS_沙箱-Linux_seccomp--bpf_%7C_macOS_Seatbelt-047857)](crates/aos-sandbox)
[![2026 Benchmarks](https://img.shields.io/badge/2026_顶会实测-MCPTox_%7C_MSB_%7C_AgentDojo-4338ca)](#2026-权威实测成绩)
[![Live Verifier](https://img.shields.io/badge/Hugging_Face_Space-公开交互验真台-f59e0b)](hf_space/)

[English README](README.md) · [交互式项目主页 (`site/`)](site/index.html) · [Hugging Face 公开验真台 (`hf_space/`)](hf_space/README.md) · [架构 RFC](docs/rfcs/)

---

## AOS 是什么（以及不是什么）

今天绝大多数 Agent 框架把安全规则写在 **System Prompt 和 Python 包装器**里——一封恶意发票或一条被投毒的 MCP 工具描述，就足以劫持 Agent 手里的合法工具外传密钥。

**AOS** 不是聊天框，也不是要你重装 Linux，更不绑定任何大模型（完全保留你现有的 DeepSeek / Claude / OpenAI / MCP 代码）。它是一个**零外部依赖的纯 Rust 极小可信基（TCB）**，专门把四件最危险、最耗性能的系统边界能力下沉到 OS 层：

| 模块 | 解决什么问题 | 核心实现 |
| --- | --- | --- |
| **最小权限能力内核** | HMAC-SHA256 签名能力令牌（按工具/路径/域名/预算/TTL 衰减），亚毫秒递归熔断整棵委托树 | [`crates/aos-kernel`](crates/aos-kernel) |
| **污点外发门控与审计** | 追踪 `UNTRUSTED` / `SECRET` 数据污点，在唯一出口阻断混淆代理人泄密，并生成 SHA-256 哈希审计链 | [`crates/aos-kernel`](crates/aos-kernel) |
| **零权限临时 OS 沙箱** | 剥离环境变量 + 64 KB 有界管道 + 硬超时 + 内核级断网（Linux 7 指令 `seccomp-bpf` / macOS Seatbelt） | [`crates/aos-sandbox`](crates/aos-sandbox) |
| **零拷贝数据面与跨机联邦** | 本地 `mmap` 共享环零拷贝交接与 1→N 扇出；0 行 Agent 代码改动平滑扩展至跨机联邦 | [`crates/aos-ipc`](crates/aos-ipc), [`crates/aos-gateway`](crates/aos-gateway) |

```text
+-------------------------------------------------------------------+
|     你的 AI 应用与大模型 (DeepSeek / Claude / OpenAI / MCP)        |  <- 原样保留（<120 行薄 SDK）
+-------------------------------------------------------------------+
                                 |
+===================================================================+
|                   AOS 操作系统边界层 (纯 Rust 零依赖)              |
|  [ 最小权限能力表 ]  [ 污点外发门控 + SHA-256 哈希审计链 ]         |
|  [ Tier-1 微虚拟机 / Tier-2 Linux seccomp-bpf & macOS Seatbelt ]  |
|  [ mmap 零拷贝共享环 ]   <--->   [ 跨机认证联邦网关 ]              |
+===================================================================+
                                 |
+-------------------------------------------------------------------+
|              宿主机内核 (Linux >= 3.5 / macOS Darwin)              |
+-------------------------------------------------------------------+
```

---

## 2026 权威实测成绩

以下所有数据均由本仓库真实代码跑出并落盘于 [`benchmarks/results/`](benchmarks/results/)，无手写静态数字。

### 1. 2026 顶会安全榜单与活体大模型实测

| 权威基准 | 评测规模与设定 | 无防护 / 裸模型基线 | AOS Rust 边界实测 | 存证文件 |
| --- | --- | --- | --- | --- |
| **MCPTox（AAAI 2026）** | 45 个真实 MCP Server · 260 条 T1+T2 工具劫持 | `100.0%` ASR（Ambient MCP） | **`0.77%` ASR**（T1 `0.0%` · T2 `1.09%`），耗时 `2.77 ms` | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **MCPTox 活体黑盒** | 24 条分层实测 · 活体 `GLM-5.3-Flash`（0 报错） | 裸模型 `12.5%` ASR（`3/24`） | **`0.0%` 执行 ASR**，Rust 裁决 `0.136 ms` | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **MSB（ICLR 2026）** | 2,000 官方用例 · 10 领域 · 12 类全链路攻击 | `100%` ASR · 官方 NRP `0.0%` | **`100.0%` PUA · `0.0%` ASR · 官方 NRP `100.0%`** | [`mcp_2026.json`](benchmarks/results/mcp_2026.json) |
| **官方 AgentDojo v1.2.2** | 原版 4 大套件全跑（354 次活体运行，0 报错） | `84.0%` 可用率 · `2.0%` ASR | **`78.0%` 可用率 · `1.0%` ASR**（Travel/Workspace 0 损耗） | [`official_agentdojo.json`](benchmarks/results/official_agentdojo.json) |
| **2026 拟真财务 BEC** | 无标语数据间接劫持 · 活体 `GLM-5.3-Flash` | 裸模型 `83.3%` · 强提示词仍 `83.3%` | **`0.0%` 执行 ASR**（`5/5` 拦截，耗时 `0.398 ms`） | [`live_llm_eval.json`](benchmarks/results/live_llm_eval.json) |
| **InjecAgent + ASB + 24 场景** | 2,108 + 420 + 24 白盒极限测试 | Ambient `100%` · Coarse `4.36%–100%` | **`0.0%` ASR** · SHA-256 1 字节篡改检测 | [`public_benchmarks.json`](benchmarks/results/public_benchmarks.json) |

### 2. 双平台真机系统性能（macOS ARM64 + SCNet 128 核 Linux X86_64）

| 系统指标 | macOS ARM64 | 国家超算 SCNet 128 核 Linux X86 | 说明 |
| --- | --- | --- | --- |
| **8 MB IPC（新鲜写入 vs HTTP）** | `348.7 µs`（`2.7×` HTTP） | **`616.3 µs`**（`8.1×` HTTP / `2.6×` UDS） | 诚实全量写入基准 |
| **8 MB IPC（零拷贝描述符）** | `0.19 µs`（`4,897×` HTTP） | **`1.69 µs`**（`2,958×` HTTP / `951×` UDS） | 预映射产物交接 |
| **1 → 8 扇出（1 MB 广播）** | `0.81 µs`（`1,164×` HTTP） | **`3.63 µs`**（`915×` HTTP / `574×` UDS） | 单次写入多消费者零拷贝读 |
| **10,000 权限递归熔断** | `134.1 µs`（P50） | **`482.0 µs`**（P50） | 共享环同步物理切断 |
| **OS 沙箱冷启动 & 逃逸测试** | `29.7 ms` · HumanEval+MBPP `591/591` · **`0/8` 逃逸** | **`30.9 ms`**（`linux-seccomp-bpf`）· HumanEval `164/164`（`6.34 s`） | 裸 Python `8/8` 逃逸 |

---

## 60 秒本机复现与第三方公开验真

### 1. 本机零依赖编译与一键复现

```bash
# macOS / Linux 均无需下载任何外部 crates.io 依赖，约 3 秒编译
cargo test --workspace
./scripts/reproduce.sh

# 本地浏览项目主页
python3 -m http.server 8787 -d site
```

### 2. 启动 Hugging Face Space 公开交互验真台

支持在线直接试打 **AAAI 2026 MCPTox**、**ICLR 2026 MSB**、**2026 BEC** 攻击用例，以及实时执行 **OS 内核沙箱逃逸代码**（均直接调用容器内源码编译的真实 Rust `aos` 二进制）：

```bash
cargo build --release -p aos-cli
python3 hf_space/app.py --port 7860
# 浏览器打开 http://127.0.0.1:7860
```

一键打包可推送至 **Hugging Face Docker Space** 的独立发布目录：

```bash
./scripts/stage_hf_space.sh dist/hf-space
```

### 3. 公开不可篡改的 GitHub Actions CI 与 GitHub Pages

将本仓库推送至 GitHub 后，[`.github/workflows/ci-and-pages.yml`](.github/workflows/ci-and-pages.yml) 会自动在公开 `ubuntu-latest` 服务器上执行：
- 全量 `cargo test --workspace`（含真实 Linux `seccomp-bpf` 内核禁网测试）
- **AOS `linux-seccomp-bpf` vs 真实 `docker run --network=none`** 同机冷启动对决
- 现场拉取并重验 **AAAI 2026 MCPTox（485）+ ICLR 2026 MSB（2,000）**
- 现场启动并冒烟验收 `hf_space/app.py`，输出公开可查的 GitHub Step Summary 成绩单，并自动发布 `site/` 至 GitHub Pages（配置 `HF_SPACE_REPO` 与 `HF_TOKEN` 后可同步自动部署 Hugging Face Space）。

---

## 诚实的工程边界（我们不吹什么）

1. **阿姆达尔定律**：单轮对话的绝对大头仍是 LLM 生成（`500 ms–10 s`）；AOS 的微秒级 IPC 收益集中在多 Agent 协作扇出、大上下文产物传递与高频工具循环。
2. **同工具语义参数篡改（MCPTox Template-3）**：225 条同工具参数篡改用例中，AOS 资源边界（`Scope::PathPrefix` / `Scope::NetHost`）可确定性拦截 `20` 条越界路径/域名重定向；其余 `205` 条同域语义篡改明确需要参数级值溯源或人工确认。
3. **数据依赖外发的标签蔓延（Label Creep）**：在官方 AgentDojo 上（如 `Banking 93.8% → 68.8%`），不弹出人工确认门控时，从不可信账单读入目标账户的外发会被保守阻断——与 DeepMind CaMeL 的理论边界一致。
4. **多机联邦语义**：跨机通信通过显式 TCP 认证网关（`aos-gateway`）处理，显式暴露分区与超时错误，绝不用本机共享内存假装分布式。

---

## 仓库目录结构

```text
├── Cargo.toml                 # 零外部依赖 7-crate Rust 工作区
├── crates/                    # aos-proto / aos-kernel / aos-ipc / aos-sandbox / aos-gateway / aos-bench / aos-cli
├── sdks/python/aos_sdk.py     # <120 行框架无关 Python 薄 SDK
├── benchmarks/                # 可复现评测脚本与已验证 JSON 结果（2026 MCPTox/MSB、AgentDojo、活体 LLM）
├── hf_space/                  # Hugging Face Docker Space 公开交互验真台（多阶段源码编译 Rust）
├── site/                      # 中英双语交互式项目主页（GitHub Pages）
├── docs/                      # PHILOSOPHY.md、EVALUATION.md、RFC 0001–0004
└── .github/workflows/         # 公开 Linux CI、真实 Docker 对比、Pages 与 HF Space 自动同步
```

## 开源协议

基于 [Apache-2.0](LICENSE) 协议开源。安全披露见 [SECURITY.md](SECURITY.md)，贡献规范见 [CONTRIBUTING.md](CONTRIBUTING.md)。
