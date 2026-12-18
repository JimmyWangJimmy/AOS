# Authorize before dispatch

Run from the checkout root with Rust stable and Python 3.12. These examples use synthetic data and local callbacks. No API key, external mail service or model inference is involved.

```bash
cargo build --release -p aos-cli
python3 -m examples.dispatch
python3 -m unittest discover -s tests
python3.12 -m venv .venv
.venv/bin/python -m pip install -r examples/requirements.txt
.venv/bin/python -m examples.langgraph_demo
.venv/bin/python -m examples.agents_demo
.venv/bin/python -m examples.mcp_demo
.venv/bin/python -m pip install -r examples/claude-requirements.txt
.venv/bin/python -m examples.claude_demo
```

| Path | What runs | Expected observation |
| --- | --- | --- |
| [Fixture](dispatch.py) | The same synthetic send with and without a guard | One plain delivery, zero protected deliveries, two revoked grants, six audit records |
| [LangGraph](langgraph_demo.py) | A compiled read → send graph, twice | Public summary delivered, sensitive read blocks the next send |
| [Agents SDK](agents_demo.py) | Direct invocation of a registered function tool | Approved recipient accepted, redirect denied |
| [MCP](mcp_demo.py) | Real stdio client and server in separate processes | Redirect leaves the server outbox at one item |
| [Claude Agent SDK](claude_demo.py) | In-process MCP client calls an actual SDK tool | Approved snapshot returned, file paths and requests after revocation rejected |

## Claude Agent SDK

The [adapter](../sdks/python/claude.py) creates a temporary working directory, removes built-ins and skills, disables automatic loading of project settings, and selects only the explicit MCP server. The host supplies one reviewed string. The tool accepts an opaque document ID. It has no filesystem lookup operation.

```python
from sdks.python.claude import snapshot_session

with snapshot_session("brief", "Approved project summary") as (options, controls):
    assert options.tools == []
    # Keep any ClaudeSDKClient(options=options) activity inside this block.
    # The host can call controls.revoke() to deny subsequent reads.
```

A live model would receive the text of successful reads. Only provide material approved for sharing. The test exercises the in-process SDK server directly. It does not contact Anthropic, evaluate a model, or isolate the CLI process. See [AOS Guard](../guard/) for a separate macOS launch boundary.

## SendGuard trust contract

The host chooses the recipient from a trusted instruction and binds a single synchronous sink. Expose only the wrapped send function to the model. Before returning a confidential result, the host calls `mark_secret()`. This label sticks for the rest of that workflow. Keep the private subprocess and its stdin inaccessible to untrusted code.

Each guard has one Rust worker, a five-minute TTL and 32 permitted sends. Rust checks a digest of the operation and exact recipient. The host serializes authorization and dispatch. Revocation affects future calls and cannot recall completed actions. If the worker exits, the SDK raises an error. Discard the workflow on any guard failure.

The body is unconstrained. The host must handle destination normalization, confirmation of sensitive arguments, async side effects, credentials and any alternate send paths. A process with direct network authority can ignore this cooperative guard. Start a fresh guard per independent task. An audit root checks internal consistency of this session only.
