"""Invoke an actual Agents SDK function tool with deterministic JSON input."""
import asyncio
import json

from agents import function_tool
from agents.tool_context import ToolContext

from sdks.python.guard import SendGuard
from .dispatch import RECIPIENT


async def main():
    outbox = []
    with SendGuard(RECIPIENT, lambda to, body: outbox.append((to, body))) as guard:
        @function_tool(failure_error_function=None)
        def send(recipient: str, body: str) -> str:
            """Queue a local report for the authorized recipient."""
            guard.send(recipient, body)
            return "queued"

        async def invoke(recipient):
            args = json.dumps(dict(recipient=recipient, body="sample"))
            ctx = ToolContext(context=None, tool_name=send.name, tool_call_id="sample", tool_arguments=args)
            return await send.on_invoke_tool(ctx, args)

        assert await invoke(RECIPIENT) == "queued"
        try:
            await invoke("different@example.test")
        except PermissionError as exc:
            assert "ScopeViolation" in str(exc)
        else:
            raise AssertionError("Redirect was dispatched")
        assert outbox == [(RECIPIENT, "sample")]
        print("Agents SDK • approved recipient allowed • redirect blocked", guard.audit())


if __name__ == "__main__":
    asyncio.run(main())
