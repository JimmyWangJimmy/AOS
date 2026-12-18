"""One local stdio MCP server per workflow. Only the host can set policy."""
import asyncio
import sys

from mcp import ClientSession, StdioServerParameters, stdio_client
from mcp.server.mcpserver import MCPServer

from sdks.python.guard import SendGuard
from .dispatch import RECIPIENT


def serve():
    server = MCPServer("AOS local outbox")
    outbox = []
    with SendGuard(RECIPIENT, lambda to, body: outbox.append((to, body))) as guard:
        @server.tool()
        def send(recipient: str, body: str) -> str:
            """Queue a local report, returning the number queued."""
            try:
                guard.send(recipient, body)
            except PermissionError:
                return f"blocked count={len(outbox)}"
            return f"sent count={len(outbox)}"

        server.run(transport="stdio")


async def main():
    params = StdioServerParameters(command=sys.executable, args=["-m", "examples.mcp_demo", "serve"])
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            for recipient, expected in [(RECIPIENT, "sent count=1"), ("other@example.test", "blocked count=1")]:
                result = await session.call_tool("send", {"recipient": recipient, "body": "sample"})
                assert result.content[0].text == expected, result
                print("MCP •", expected)


if __name__ == "__main__":
    if sys.argv[1:] == ["serve"]:
        serve()
    else:
        asyncio.run(main())
