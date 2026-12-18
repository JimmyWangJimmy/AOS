"""Optional end-to-end smoke test with installed Claude Code and synthetic loopback responses."""
import json
import os
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from sessions import invoke


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if not self.path.startswith("/v1/messages"):
            self.send_error(404)
            return
        self.server.calls += 1
        usage = {"input_tokens": 1, "output_tokens": 3}
        body = {"id": "msg_fixture", "type": "message", "role": "assistant", "content": [],
                "model": "local-fixture", "stop_reason": None, "stop_sequence": None, "usage": usage}
        events = [
            ("message_start", {"message": body}),
            ("content_block_start", {"index": 0, "content_block": {"type": "text", "text": ""}}),
            ("content_block_delta", {"index": 0, "delta": {"type": "text_delta", "text": "AOS_FIXTURE_OK"}}),
            ("content_block_stop", {"index": 0}),
            ("message_delta", {"delta": {"stop_reason": "end_turn", "stop_sequence": None}, "usage": usage}),
            ("message_stop", {}),
        ]
        payload = "".join(
            f"event: {name}\ndata: {json.dumps(dict(type=name, **content))}\n\n"
            for name, content in events
        ).encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server, tempfile.TemporaryDirectory() as root:
        server.calls = 0
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            result = invoke("run", os.environ.get("AOS_CLAUDE_BIN", "claude"), "--workspace", root, "--local-port", str(server.server_port),
                            "--", "-p", "Reply briefly.", "--tools", "", "--model", "local-fixture")
            assert result.returncode == 0 and "AOS_FIXTURE_OK" in result.stdout and server.calls, result
            print("Claude Code completed a synthetic request through the selected loopback port.")
        finally:
            server.shutdown()
