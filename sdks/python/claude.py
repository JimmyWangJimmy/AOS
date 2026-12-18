"""Optional Claude Agent SDK adapter. Never pass secrets into a model-visible snapshot."""
import asyncio
from contextlib import contextmanager
from tempfile import TemporaryDirectory

from claude_agent_sdk import ClaudeAgentOptions, create_sdk_mcp_server, tool

from .guard import SnapshotGuard


@contextmanager
def snapshot_session(document_id, approved_text, *, aos_bin=None):
    """Yield restricted SDK options and host-only controls for one session.

    The SDK process still has its OS account's privileges. Tool configuration
    does not isolate a hostile client. Use only reviewed, shareable content.
    """
    with TemporaryDirectory(prefix="aos-claude-") as cwd, SnapshotGuard(
        document_id, approved_text, aos_bin=aos_bin
    ) as guard:
        @tool(
            "read_snapshot",
            "Return one approved text snapshot by exact document ID.",
            {
                "type": "object",
                "properties": {"document_id": {"type": "string", "minLength": 1}},
                "required": ["document_id"],
                "additionalProperties": False,
            },
        )
        async def read_snapshot(args):
            try:
                text = await asyncio.to_thread(guard.read, args["document_id"])
            except (OSError, ValueError, RuntimeError):
                return {
                    "is_error": True,
                    "content": [{"type": "text", "text": "Snapshot unavailable"}],
                }
            return {"content": [{"type": "text", "text": text}]}

        server = create_sdk_mcp_server(name="aos", tools=[read_snapshot])
        options = ClaudeAgentOptions(
            cwd=cwd,
            tools=[],
            skills=[],
            setting_sources=[],
            mcp_servers={"aos": server},
            strict_mcp_config=True,
            permission_mode="dontAsk",
            allowed_tools=["mcp__aos__read_snapshot"],
        )
        yield options, guard
