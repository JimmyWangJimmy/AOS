"""Exercise the Claude Agent SDK's actual in-process MCP tool without inference."""
import asyncio
from pathlib import Path

from mcp import Client

from sdks.python.claude import snapshot_session


async def main():
    with snapshot_session("brief", "Approved project summary") as (options, guard):
        assert options.tools == [] and options.setting_sources == [] and options.skills == []
        assert options.permission_mode == "dontAsk" and options.strict_mcp_config
        assert options.allowed_tools == ["mcp__aos__read_snapshot"]
        assert list(options.mcp_servers) == ["aos"]
        # Synthetic local file, never approved. The tool accepts IDs, not paths.
        private = Path(options.cwd) / "private.txt"
        private.write_text("synthetic confidential note")
        async with Client(options.mcp_servers["aos"]["instance"]) as client:
            assert [tool.name for tool in (await client.list_tools()).tools] == ["read_snapshot"]

            async def read(name):
                return await client.call_tool("read_snapshot", {"document_id": name})

            public = await read("brief")
            assert not public.is_error and public.content[0].text == "Approved project summary"
            for name in (private.name, str(private), "../private.txt"):
                denied = await read(name)
                assert denied.is_error and denied.content[0].text == "Snapshot unavailable"
            extra = await client.call_tool("read_snapshot", {"document_id": "brief", "path": private.name})
            assert extra.is_error
            assert guard.revoke() == 2
            revoked = await read("brief")
            assert revoked.is_error and revoked.content[0].text == "Snapshot unavailable"
            print("Claude SDK • snapshot allowed • paths denied • revocation confirmed", guard.audit())


if __name__ == "__main__":
    asyncio.run(main())
