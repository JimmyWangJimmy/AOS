# AOS — 面向 AI Agent 的操作系统边界层

> **[English README](README.md) | 中文说明**

**一句话讲清楚 AOS 是干什么的：**
今天的 AI Agent 就像把你家保险箱钥匙、公司邮箱和转账权限全塞给一个容易被骗的实习生，只靠写一句“别听陌生人的话（Prompt）”来祈祷安全。**AOS 不指望大模型永远不上当，而是用极小的纯 Rust 底座，把权限锁、防泄密污点网关、一次性代码沙箱和共享内存高速通道直接做到操作系统边界。**

---

## 一、30 秒看懂：为什么要做 AOS？

| 痛点 | 传统框架 / 静态 MCP 权限方案 | AOS 操作系统边界层 |
| :--- | :--- | :--- |
| **邮件/网页投毒窃密（混淆代理人）** | 哪怕限制了 Agent 只能“读文件”和“发邮件”，一封恶意邮件仍能诱骗模型用**合法权限**把机密发给黑客（实测攻击成功率 **75.0%**） | 读过机密/外部不可信内容自动贴“污点封条”，到达唯一出口网关时**物理拦截**（实测攻击成功率 **0.0%**，正常任务 **100%** 不误杀） |
| **子 Agent 失控怎么急刹？** | 静态 JWT / OAuth Token 往往有效 **5 分钟（300 秒）**以上，失控时收不回来 | 一键 `cap_revoke()` 递归熔断：**10,000 条派生权限 + 共享内存通道 0.13 毫秒全部切断** |
| **AI 现场写工具怎么跑得快又安全？** | 预装重型工具包太慢；本地直接 `exec` 又会泄露宿主机环境变量和外网 | 两级一次性无权沙箱：**Micro-VM 0.25 µs** / **OS Seatbelt 沙箱 29.5 ms**（无环境变量、断外网、跑完即毁） |
| **多 Agent 互传大上下文 / 代码快照** | HTTP + JSON 反复序列化拷贝（8 MB 耗时 **1,489 µs**） | POSIX `mmap` 零拷贝共享环（8 MB 仅 **0.167 µs**，提速 **8,914×**；1→8 广播提速 **945×**） |
| **单机扩展到多台机器** | 业务层手写分布式胶水，单机/多机两套代码 | 统一异步 `CapChannel` 接口，**Agent 业务代码改 0 行**，断网与超时清晰暴露不假死 |

> **工程诚实声明（阿姆达尔定律）：** 0.167 µs 的共享内存传输**不会**让 2 秒钟的大模型推理变快。它真正解决的是多 Agent 协同中大上下文/产物交接与 1→N 广播的拷贝浪费，并证明操作系统边界鉴权 + SHA-256 防篡改审计仅需 **482 ns（0.48 µs）**，几乎零损耗。

---

## 二、5 秒本机一键验证（零外部依赖，离线可编译）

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
