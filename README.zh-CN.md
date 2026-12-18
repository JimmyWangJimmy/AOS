# AOS

**面向自主 AI Agent 的操作系统级安全边界、30 ms 代码沙箱与零拷贝通信底座。**

不替换你现有的大模型（DeepSeek / Claude / OpenAI）与业务代码。AOS 以零外部依赖的纯 Rust 边界层，把安全与性能下沉到操作系统层。

[English README](README.md) · [在线项目主页](https://jimmywangjimmy.github.io/AOS/) · [公开 CI 成绩单](https://github.com/JimmyWangJimmy/AOS/actions) · [Hugging Face 公开验真台](hf_space/README.md) · [完整评测与能力边界](docs/benchmarks/README.md)

---

## 核心效果一览

- **挡住提示词防不住的攻击（`83.3% → 0%`）**：2026 拟真财务 BEC 活体实测中，`GLM-5.3-Flash` 即使加了强安全提示词仍有 `83.3%` 外泄，AOS 在 `0.4 ms` 内硬拦截（`0.0%` 执行）。2026 顶会双榜：**AAAI 2026 MCPTox** 工具劫持降至 `0.77%`（活体 `0.0%`），**ICLR 2026 MSB**（2,000 例）达 **`100%` 官方 NRP**。
- **30 ms 零权限代码沙箱（`0/8` 逃逸）**：自动剥离环境变量、64 KB 有界管道防洪泛死锁、内核级断网（Linux `seccomp-bpf` / macOS Seatbelt）。HumanEval + MBPP **`591/591`** 全过，**`8/8`** 逃逸探针全阻断。
- **8×–915× 本地提速与 `< 0.5 ms` 一键急刹**：SCNet 128 核 Linux 真机实测 8 MB 新鲜写入快 `8.1×`、1→8 扇出广播快 `915×`；单次撤销 `0.48 ms` 同步熔断 `10,000` 条子权限与共享内存环。

*完整分项数据、AgentDojo v1.2.2 实测、消融实验与能力边界详见 [`docs/benchmarks/README.md`](docs/benchmarks/README.md)。*

---

## 3 秒快速上手（零外部 Rust 依赖）

```bash
cargo test --workspace
cargo build --release -p aos-cli
./target/release/aos demo
```

```text
1. Clean worker invokes api.partner.internal -> Ok(audit#1)
2. Worker reads /secrets/otp.txt (context tainted SECRET_DATA)
3. Compromised LLM retries SAME valid capability -> Err(TaintedEgress { taint: 0x02 })
4. Supervisor calls cap_revoke(root_egress, recursive=true) -> revoked 2 caps
5. Audit chain verified: 6 records | Merkle root = 64d4edffbcdbae...
```

在零权限 OS 沙箱中运行不可信 Python：

```bash
./target/release/aos sandbox-run "import socket; socket.create_connection(('1.1.1.1', 80))"
# 内核直接拦截（Linux seccomp-bpf / macOS Seatbelt）：PermissionError: [Errno 1] Operation not permitted
```

Python 极简接入（`sdks/python/aos_sdk.py`，不足 120 行）：

```python
from sdks.python.aos_sdk import AosClient
res = AosClient().sandbox_run("print(sum(range(1000)))")
```

---

## 第三方独立验真

- **Hugging Face Space 在线验真台**：本机运行 `python3 hf_space/app.py --port 7860`，或 `./scripts/stage_hf_space.sh dist/hf-space` 一键打包推送 Docker Space（由 Hugging Face 云端从源码编译 Rust）。
- **本机一键复现**：`./scripts/reproduce.sh`
- **公开 Linux CI 与 GitHub Pages**：[`.github/workflows/ci-and-pages.yml`](.github/workflows/ci-and-pages.yml) 在公开 `ubuntu-latest` 自动执行测试、真实 Docker 对比与 2026 MCPTox/MSB 重验。

## 目录结构

```text
crates/            零外部依赖 7-crate Rust 核心（proto, kernel, ipc, sandbox, gateway, bench, cli）
sdks/python/       <120 行框架无关 Python 薄 SDK
hf_space/          Hugging Face Docker Space 公开交互验真台
site/              中英双语项目主页（GitHub Pages）
benchmarks/        可复现评测脚本与 JSON 结果
docs/              架构 RFC（docs/rfcs/）与完整技术报告（docs/benchmarks/）
```

基于 [Apache-2.0](LICENSE) 开源 · [安全政策](SECURITY.md) · [贡献指南](CONTRIBUTING.md)
