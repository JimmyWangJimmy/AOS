# AOS Agent

Use this path when you own the host application and can mediate its tools. To restrict another executable on macOS, see [AOS Guard](../guard/).

## Choose a boundary

| Adapter | Who chooses the grant | What reaches the tool |
| --- | --- | --- |
| [SendGuard](../sdks/python/guard.py) | A trusted host pins one recipient and marks sensitive reads | The original callback receives the exact approved address only after authorization |
| [SnapshotGuard](../sdks/python/guard.py) | A trusted host selects one ID and a reviewed text snapshot | A successful read returns the in-memory text. Model input is never opened as a file path |

The Rust worker keeps separate READ and EGRESS grants. Both support a 32-call budget, five-minute expiry, revocation and per-session audit verification. The child communicates over a private pipe. Hosts must discard the workflow on errors. Approved text can reach the model, and an unrelated process with its own filesystem or networking privileges remains outside this control.

## Run all four integrations

From the checkout root, use Rust stable and Python 3.12.

```bash
cargo build --locked --release -p aos-cli
python3 -m unittest discover -s tests
python3.12 -m venv .venv
.venv/bin/python -m pip install -r examples/requirements.txt -r examples/claude-requirements.txt
.venv/bin/python -m examples.claude_demo
.venv/bin/python -m examples.agents_demo
.venv/bin/python -m examples.langgraph_demo
.venv/bin/python -m examples.mcp_demo
```

[Claude Agent SDK](../sdks/python/claude.py) uses a fresh working directory and a single explicitly configured MCP server. Its custom tool is exercised through an in-process MCP client, including mismatched IDs, extra fields and revocation. This example uses no provider calls. See the [framework guide](../examples/) and [measurement notes](../docs/benchmarks/).
