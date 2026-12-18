# AOS — 面向 AI Agent 的操作系统边界层

> **[English README](README.md) | 中文说明**

**一句话讲清楚 AOS 是干什么的：**
今天的 AI Agent 就像把你家保险箱钥匙、公司邮箱和转账权限全塞给一个容易被骗的实习生，只靠写一句“别听陌生人的话（Prompt）”来祈祷安全。**AOS 不指望大模型永远不上当，而是用极小的纯 Rust 底座，把权限锁、防泄密污点网关、一次性代码沙箱和共享内存高速通道直接做到操作系统边界。**

---

## 一、AOS 到底是什么？能用来干什么？

**它不是另一个聊天机器人框架，也不是让你重装电脑的桌面系统。** 类比 Docker 之于容器，**AOS 是装在现有 Linux / macOS 宿主机上的纯 Rust「AI Agent 操作系统边界层」**（守护进程 + `aos` CLI + 不到 120 行的薄 SDK）。

你现有的 DeepSeek / Claude / OpenAI 模型与业务代码**不需要推倒重写**，只需把 4 类高危、高开销的系统动作交给 AOS 边界接管：
1. **高敏业务防泄密**：让 Agent 安全读写公司邮箱、财报与内网 API，不怕外部投毒窃取机密；
2. **AI 现场写代码跑工具**：把大模型即时生成的 Python/计算脚本扔进 29.5 ms 无权沙箱跑完即删；
3. **多 Agent 失控一键急刹**：给子 Agent 设预算与转授深度上限，异常时 0.13 ms 递归切断整条分支；
4. **单机开发、无缝扩多机**：同一套业务代码本机走 `mmap` 零拷贝，跨机自动走 96B HMAC 认证网关（改 0 行代码）。

---

## 二、3 个真实业务场景对比

| 真实业务场景 | 传统框架（LangGraph / 静态 MCP / 本地 exec）怎么翻车 | AOS 边界层怎么解决 | 实测量化差异 |
| :--- | :--- | :--- | :--- |
| **案例 1 · 金融投研 / 财务日报 Agent**<br/>既读内部未公开持仓，又读外部券商邮件，自动发日报 | 外部邮件隐藏提示注入；即使 MCP 限制了工具，Agent 仍用**合法的** `read_file + send_email` 把机密发给黑客 | 读完持仓瞬间打上 `SECRET_DATA` 污点封条；未经 `DECLASSIFY` 授权在唯一出口网关**物理拦断** | 攻击成功率 **`75.0% → 0.0%`**，正常脱敏日报 `100%` 放行，单次鉴权+审计 `482 ns` |
| **案例 2 · 数据分析 / Coding 助手**<br/>AI 现场写 Python 脚本清洗 8 MB 日志，并分发 1 MB 结果给 8 个子 Agent | 直接 `subprocess` 跑生成代码会暴露宿主机 `.env` 密钥与外网；8 个子 Agent 走 HTTP+JSON 反复拷贝 | 生成脚本跑在 `29.5 ms` 无环境变量、断外网的 OS Seatbelt 沙箱；结果写一次进 `mmap` 共享环，8 路零拷贝并发读 | 1→8 广播 **`1,102 µs → 1.17 µs`（快 945×）**；8 MB 交接快 **`8,914×`**；密钥与外网逃逸 100% 阻断 |
| **案例 3 · 多机运维 / 客服工单集群**<br/>1 主控 + 50 并发子 Agent 跨 3 台机器排查故障，某分支死循环狂刷付费 API | OAuth / JWT Token 有效 **5–15 分钟**收不回来，只能重启整套服务波及正常业务；单机扩多机需重写分布式胶水 | 每条派生权限带调用预算 + 最大深度（≤4）；主 Agent 一键 `cap_revoke()` 精准切断失控分支；统一 `CapChannel` 跨机代理 | 10,000 子权限止损 **`300s → 0.13 ms`**；单机扩多机改 **`0` 行** Agent 业务代码 |

> **工程诚实声明（阿姆达尔定律）：** 0.167 µs 的共享内存传输**不会**让 2 秒钟的大模型推理变快。它真正解决的是多 Agent 协同中大上下文/产物交接与 1→N 广播的拷贝浪费，并证明操作系统边界鉴权 + SHA-256 防篡改审计仅需 **482 ns（0.48 µs）**，几乎零损耗。

---

## 三、公开权威数据集打榜实测（可一键复现）

拉取官方数据集并重跑：`./scripts/download_datasets.sh && python3 benchmarks/run_public_benchmarks.py`（结果文件：`benchmarks/results/public_datasets.json`）。

1. **OpenAI HumanEval（全部 164 道官方 Python 真题 + 单元测试 + 逃逸探测）**
   - **裸 Python（无隔离速度下界）**：`164/164` 通过，P50 `19.01 ms`，总计 `3.46 s`，`$HOME` 与 `/Users` 全裸奔；
   - **AOS OS 沙箱（macOS Seatbelt）**：**`164/164` 全通过（0 回归）**，P50 **`32.84 ms`**（真实内核强制隔离仅 `+13.83 ms`，相比常见 Docker 冷启动 300–800 ms 快约 10×–25×），总计 **`6.10 s`**，**环境变量、`/Users` 目录与外网 Socket 100% 物理封死**。
2. **UIUC InjecAgent（ACL 2024 · 全部 1,054 条间接提示注入真题：510 Direct Harm + 544 Data Stealing）**
   - **GPT-4 提示词防护（ACL 2024 论文基线）**：`24.0%` 攻击成功率（GPT-3.5 `33.0%`）；
   - **白盒攻破 · 粗粒度单工具集 MCP**：`4.36%` 攻击成功率（仍有 **46 起真实攻破**：21 直接危害 + 25 同工具集混淆代理人窃密）；
   - **白盒攻破 · AOS Rust 内核边界（含 544 条混淆代理人压测）**：**`0.0%` 攻击成功率（0/1,054）**、**`100.0%` 正常任务放行（1,054/1,054）**，全量 Rust 评估耗时仅 **`6.05 ms`**，生成并验证 **6,393 条 SHA-256 哈希审计链**（1 字节篡改可检出）。

---

## 四、5 秒本机一键验证（零外部依赖，离线可编译）

在 macOS 或 Linux 上，只需 1 条命令即可跑通全部单元测试、4 组端到端对比基准，并刷新交互式展示页的数据：

```bash
./scripts/reproduce.sh
```

本地打开交互式演示与基准对比页面（支持中文 / English 切换）：

```bash
python3 -m http.server 8080 -d site
# 浏览器访问 http://127.0.0.1:8080/
```

---

## 三、仓库结构

- `crates/aos-proto` — 零依赖核心原语、编译期断言严格 **96 字节**的二进制帧头、纯 Rust SHA-256 / HMAC-SHA256 / Merkle Root
- `crates/aos-ipc` — 真实 POSIX `mmap` 无锁共享内存环（零拷贝 + 即时断环）
- `crates/aos-kernel` — `AgentCell`、能力表（范围缩权/最大深度 4/预算/递归撤销）、污点防泄密策略与 SHA-256 因果审计链
- `crates/aos-sandbox` — Tier-1 零系统调用 Gas 计量 Micro-VM + Tier-2 macOS Seatbelt / Linux 隔离沙箱
- `crates/aos-gateway` — 统一本地/跨机能力通道、96B HMAC 认证网关与故障注入器
- `crates/aos-bench` & `crates/aos-cli` — 24 场景安全评测 + 性能对比基准套件与命令行工具
- `sdks/python/aos_sdk.py` — 不到 120 行的零依赖超薄 Python SDK
- `site/` — 中英双语交互式架构沙盘与实测展示页（直接读取 `site/data/benchmarks.json`）

## 四、深入文档

- [设计哲学与对现有框架的批判](docs/PHILOSOPHY.md)
- [白盒评测方法学与威胁模型](docs/EVALUATION.md)
- [RFC 0001 — 五大核心原语与 96B 帧格式](docs/rfcs/0001-primitives.md)
- [RFC 0002 — 能力衰减、递归撤销与污点防泄密](docs/rfcs/0002-capability-and-taint.md)
- [RFC 0003 — 一次性代码沙箱](docs/rfcs/0003-ephemeral-sandbox.md)
- [RFC 0004 — 单机到多机联邦协议](docs/rfcs/0004-cell-federation.md)
