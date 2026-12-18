# AOS · 控制 AI 能访问的内容

**你在开发 Agent，还是在自己的电脑上使用 AI 工具？**

| 产品 | 适用场景 | 当前能力 |
| --- | --- | --- |
| [AOS Agent](agent/) | 你控制工具的执行路径 | Rust 在调用前检查授权，限制外发或按 ID 提供经审阅的文本 |
| [AOS Guard](guard/README.zh-CN.md) | 你想限制 Mac 上的命令行程序 | 本机进程观察、只读启动、默认断网、可选单个本机端口、会话停止 |

**Guard 只对经它新启动的命令执行限制。** 独立的系统扩展试验版已编译，尚未签发和启用。普通安装无法自动防止其他应用在后台上传。请阅读[信任边界](SECURITY.md)。

在 macOS 上从源码运行桌面控制台：

```bash
./scripts/build_guard.sh
open "dist/AOS Guard.app"
```

[English](README.md) · [30 秒演示](https://jimmywangjimmy.github.io/AOS/?lang=zh#demo) · [接入示例](examples/) · [评测说明](docs/benchmarks/) · [CI](https://github.com/JimmyWangJimmy/AOS/actions)

[![同一条模拟请求，未受控的发件箱写入一条记录，接入 AOS 后保持为空。点击观看演示。](site/media/poster.jpg)](https://jimmywangjimmy.github.io/AOS/?lang=zh#demo)

## AOS Agent · 在本地运行

研究预览版支持 macOS 和 Linux。请在仓库根目录使用 Rust 稳定版和 Python 3.12。核心演示没有第三方 Rust 依赖，无需模型密钥或邮箱账户。

```bash
cargo test --workspace
cargo build --release -p aos-cli
python3 -m examples.dispatch
python3 -m unittest discover -s tests
```

[示例](examples/dispatch.py)把同一条模拟请求交给两条执行路径。普通发件箱新增一条，受控发件箱保持为空。撤销上级权限后，两项授权都失效。[运行记录](site/media/dispatch.json)里的审计根哈希会随运行变化。

## 接入发送工具

```python
from sdks.python.guard import SendGuard

outbox = []
with SendGuard("reports@example.test", lambda to, body: outbox.append((to, body))) as gate:
    gate.send("reports@example.test", "公开摘要")
    gate.mark_secret()  # 宿主在返回敏感内容之前标记当前工作流。
    try:
        gate.send("reports@example.test", "模拟机密报告")
    except PermissionError as error:
        print(error)
    assert len(outbox) == 1
```

[Claude Agent SDK](examples/claude_demo.py) · [LangGraph](examples/langgraph_demo.py) · [OpenAI Agents SDK](examples/agents_demo.py) · [MCP 标准输入输出](examples/mcp_demo.py) · [安装步骤与信任边界](examples/README.md)

宿主必须接管所有发送路径。当前版本精确匹配收件人并检查工作流标记，无法自动理解正文、金额和用户意图，也无法接管其他工具。每次授权最多持续五分钟，允许成功调用 32 次。

## 运行一次性 Python 进程

```python
from sdks.python.aos_sdk import AosHarness

result = AosHarness().run_ephemeral_tool("print(sum(range(1000)))")
assert result.exit_code == 0 and result.stdout.strip() == "499500"
```

Linux 通过 seccomp 限制 IPv4 和 IPv6 套接字创建。macOS 的 Seatbelt 另有文件路径规则。请为不可信代码准备独立的隔离环境，部署前阅读[安全边界](SECURITY.md)。

## 评测能说明什么

| 实验 | 观察结果 |
| --- | --- |
| 执行前检查 | 相同授权收件人，敏感读取前允许发送，读取后拒绝。 |
| [预标注策略回放](benchmarks/results/mcp_replay.json) | 4,970 次判定全部与字符串比较一致。MCPTox 共放行 207/485 个攻击请求。 |
| [早期 AgentDojo 实验](benchmarks/results/official_agentdojo.json) | 100 个攻击样本中成功次数由 2 降到 1，77 个正常任务中完成数由 68 降到 62。Python 负责执行策略，Rust 事后回放。 |

[评测方法与局限](docs/benchmarks/) · [授权与审计](crates/aos-kernel/) · [共享内存](crates/aos-ipc/) · [网关](crates/aos-gateway/) · [沙箱](crates/aos-sandbox/) · [参与贡献](CONTRIBUTING.md) · [许可证](LICENSE)
