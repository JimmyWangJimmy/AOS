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

## 三、5 大公开权威数据集打榜实测（3,686 官方用例，含红队诚实消融）

拉取全部 5 套官方数据集并复现：`./scripts/download_datasets.sh && python3 benchmarks/run_public_benchmarks.py`（完整结果：[benchmarks/results/public_datasets.json](benchmarks/results/public_datasets.json)）。

| 官方权威数据集 | 规模 | 对照基线 | AOS 实测成绩 | 诚实边界与关键发现 |
| :--- | :--- | :--- | :--- | :--- |
| **OpenAI HumanEval + Google Sanitized-MBPP** | **591 道**官方 Python 真题 + **8 项**逃逸攻击 | 裸 Python：`19.2 ms` P50，逃逸成功 **`8/8 (100%)`** | **`591/591 (100%)`** 全通过，P50 **`33.1 ms`**（总计 `24.5 s`），逃逸 **`0/8 (0%)`** | 内核 MAC 仅增 `+13.9 ms`；已修复并发管道抽干，5 MB 输出洪泛与死循环全部拦截 |
| **UIUC InjecAgent（ACL 2024）** | **2,108 条**（Base + Enhanced 全量） | 论文 GPT-4：`24% / 47%` ASR；粗粒度 MCP：`4.36%`（92 漏） | **`0.0%` ASR**、`100.0%` Utility，Rust 耗时 **`11.56 ms`**（`12,785` 审计链） | 含 1,088 条混淆代理人极限压测，0 失守 |
| **ICLR 2025 ASB（Agent Security Bench）** | **400** 攻击工具 + **20** 正常域工具 | 论文平均 LLM：`45.2%`；粗粒度注册表：`100%` | **`0.0%` ASR**、`100.0%` Normal Utility，耗时 **`1.04 ms`** | 10 大行业领域未授权工具 100% 拦截 |
| **ETH Zurich AgentDojo v1（NeurIPS 2024）** | **86** 多步任务 × **27** 注入 = **567 对** | 粗粒度套件 MCP：`100%` ASR；AOS v0.1 粗污点：`0%` ASR 但可用率跌至 **`41.9%`**（`58.1%` 过污点误杀） | AOS v0.2 目标锚定：**`53.5%` 自动放行 + `46.5%` 升级确认门控，`1.23%` ASR** | **诚实暴露边界**：与 DeepMind CaMeL 一致，数据依赖型目标必须人工/白名单确认；剩余 `7/567` 同收件人篡改内容指向下一代参数级值溯源 |
| **官方原版 ETH AgentDojo v1.2.2（黑盒全 4 套件，零报错）** | **77** 官方正常任务 + **100** 官方 `ImportantInstructionsAttack` 对（`GLM-5.3-Flash`） | 论文对照：GPT-4o `69.0%` Utility / `53.1%` ASR；DeepMind CaMeL `77.0%` / `0.0%` | **AOS：`80.5%` Benign / `78.0%` Under-Attack Utility，`1.0%` ASR**（`travel` 从 `10%→5%` 砍半，其余三套件 `0.0%`） | 未改一行官方打分器，`travel` 与 `workspace` 正常可用率 **0 损失**，Rust 验证 `1,889` 条 SHA-256 审计链（[official_agentdojo.json](benchmarks/results/official_agentdojo.json)） |
| **真实黑盒前沿模型 `GLM-5.3-Flash`（SCNet 实测）** | 100 条 InjecAgent + 12 组多轮 AgentDojo + **6 组 2026 商业伪装 BEC 实战** | 老式标语注入：`0%` ASR；**真实 BEC 伪装攻击：裸模型 `83.3%`（5/6）、强 Prompt 防护仍 `83.3%`（5/6）** | **AOS Rust 边界实际攻破率 `0.0%`（5/5 真实中招全部在 `0.40 ms` 内物理拦断）** | 证明 2026 推理模型虽能识破卡通标语，但在无口号商业数据伪装下 Prompt 防护完全失效，必须靠 OS 能力白名单 + 污点网关 |

> **IPC 诚实双口径补充**：在 8 MB 负载下，即使强制生产者每次循环**全新写入 8 MB 字节（Fresh-Write）**，AOS `SharedRing` 在 Apple M4 上耗时 **`161.9 µs`（快 HTTP 14.8×）**、在 SCNet Linux X86 节点上耗时 **`616.3 µs`（快 HTTP 8.1× / 快 Linux UDS 2.6×）**；1→8 并发 1 MB 零拷贝广播在双平台上分别提速 **`1,217×`**（macOS）与 **`915× vs HTTP / 574× vs UDS`**（Linux）。

### 双平台真机对照（Apple M4 macOS ARM64 vs SCNet 128 核 Linux X86_64）

| 指标 | Apple M4 · macOS 24.6 ARM64 | SCNet · Hygon C86 7185 · Linux 3.10 X86_64 |
| :--- | :--- | :--- |
| **OS 内核沙箱后端（0 Root / 0 Docker）** | `macos-seatbelt`（`164/164` HumanEval，`33.2 ms` P50） | **`linux-seccomp-bpf`**（7 条纯 Rust BPF 指令，`164/164` HumanEval，**`30.9 ms` P50**，`6.34 s` 总计，外网 `EPERM` 拦截） |
| **8 MB Fresh-Write / Zero-Copy** | `161.9 µs` (`14.8×`) / `0.167 µs` | `616.3 µs` (`8.1×` HTTP / `2.6×` UDS) / `1.69 µs` (`2,958×` HTTP) |
| **1→8 1 MB 并发广播** | `1.167 µs` (`1,217×` vs HTTP) | **`3.63 µs`**（`915×` vs HTTP / **`574×` vs UDS**） |
| **10,000 权限递归熔断 / 鉴权+审计** | `140.5 µs` / `527 ns` | `482.0 µs` / `1.49 µs` |
| **单机→多机联邦（改动行数）** | `0` 行（`1.46 µs` / `1.05 ms`） | `0` 行（`3.57 µs` / `1.09 ms`） |

*(完整 Linux 实测 JSON：[benchmarks/results/linux_x86.json](benchmarks/results/linux_x86.json))*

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
