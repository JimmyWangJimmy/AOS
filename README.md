# AOS · A security kernel for AI agents

**Powerful agents. Limited authority.** AOS checks permissions in Rust before a wrapped tool runs. The host decides which recipient is trusted and when a read is sensitive. The agent only requests a send.

[中文](README.zh-CN.md) · [30-second demo](https://jimmywangjimmy.github.io/AOS/#demo) · [Examples](examples/) · [Measurements](docs/benchmarks/) · [CI](https://github.com/JimmyWangJimmy/AOS/actions)

[![One synthetic send reaches the local outbox without a guard. With AOS the outbox stays empty. Watch the 30-second demo.](site/media/poster.jpg)](https://jimmywangjimmy.github.io/AOS/#demo)

## Try the local outbox

Research preview for macOS and Linux. Use Rust stable and Python 3.12 from the checkout root. The core demo needs no external Rust crates, model keys or mail account.

```bash
cargo test --workspace
cargo build --release -p aos-cli
python3 -m examples.dispatch
python3 -m unittest discover -s tests
```

The [fixture](examples/dispatch.py) issues the same synthetic send twice. The unguarded outbox gains one item. The guarded outbox stays empty. Revoking the parent invalidates both grants. [Recorded output](site/media/dispatch.json) includes the audit root, which varies between runs.

## Wrap a tool

```python
from sdks.python.guard import SendGuard

outbox = []
with SendGuard("reports@example.test", lambda to, body: outbox.append((to, body))) as gate:
    gate.send("reports@example.test", "public summary")
    gate.mark_secret()  # Host labels the workflow before returning sensitive data.
    try:
        gate.send("reports@example.test", "synthetic private report")
    except PermissionError as error:
        print(error)
    assert len(outbox) == 1
```

[LangGraph](examples/langgraph_demo.py) · [OpenAI Agents SDK](examples/agents_demo.py) · [MCP over stdio](examples/mcp_demo.py) · [Setup and trust contract](examples/README.md)

A trusted host owns the sink and must route every send through it. The guard checks the exact recipient and workflow label. It cannot infer user intent, validate the message body or control unrelated tools. The workflow expires after five minutes or 32 permitted sends.

## Run a disposable Python process

```python
from sdks.python.aos_sdk import AosHarness

result = AosHarness().run_ephemeral_tool("print(sum(range(1000)))")
assert result.exit_code == 0 and result.stdout.strip() == "499500"
```

On Linux, seccomp filters IPv4 and IPv6 socket creation. macOS Seatbelt also applies path rules. Use separate isolation for hostile code. Read the [security model](SECURITY.md) before deploying.

## What the evidence supports

| Experiment | Observation |
| --- | --- |
| Pre-dispatch fixture | The same authorized destination works before a sensitive read and is denied afterwards. |
| [Labeled policy replay](benchmarks/results/mcp_replay.json) | Exact string comparison matched all 4,970 decisions. MCPTox allowed 207/485 attack requests overall. |
| [Earlier AgentDojo experiment](benchmarks/results/official_agentdojo.json) | Successful attacks fell from 2 to 1 out of 100. Benign completions fell from 68 to 62 out of 77. Python enforced this policy and Rust replayed the trace. |

[Read the methodology and trade-offs](docs/benchmarks/). Explore [delegation and audit](crates/aos-kernel/), [local shared memory](crates/aos-ipc/), [gateway](crates/aos-gateway/) and [sandbox](crates/aos-sandbox/).

[Contributing](CONTRIBUTING.md) · [License](LICENSE)
