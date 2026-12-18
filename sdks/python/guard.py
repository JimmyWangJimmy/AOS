"""A trusted host binds one send function or one approved text snapshot."""
import hashlib
import json
import subprocess
import threading

from .aos_sdk import AosHarness


def _scope(destination, operation=b"send"):
    if type(destination) is not str or not destination:
        raise ValueError("Expected a nonempty destination")
    # Bind a single operation and its exact recipient. No model-supplied policy.
    return hashlib.sha256(operation + b"\x00" + destination.encode("utf-8")).hexdigest()


class _Session:
    def __init__(self, grant, aos_bin):
        self._grant = grant
        self._binary = AosHarness(aos_bin).aos_bin
        self._lock = threading.RLock()
        self._process = None

    def __enter__(self):
        if self._process is not None:
            raise RuntimeError("Guard is single-use")
        self._process = subprocess.Popen(
            [self._binary, "guard"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8",
        )
        try:
            if self._request(self._grant).get("ready") is not True:
                raise RuntimeError("Guard did not initialize")
        except BaseException:
            self.close()
            raise
        return self

    def _request(self, command):
        with self._lock:
            proc = self._process
            if proc is None or proc.poll() is not None:
                raise RuntimeError("Guard is offline")
            try:
                proc.stdin.write(command + "\n")
                proc.stdin.flush()
                return json.loads(proc.stdout.readline())
            except BaseException:
                self.close()
                raise

    def revoke(self):
        return self._request("revoke")["revoked"]

    def audit(self):
        return self._request("audit")

    def close(self):
        with self._lock:
            proc = self._process
            if proc is not None:
                if proc.poll() is None:
                    proc.terminate()
                proc.wait()
                proc.stdin.close()
                proc.stdout.close()

    def __exit__(self, *_):
        self.close()


class SendGuard(_Session):
    """Use one context per workflow. The caller owns the sink and labels reads."""

    def __init__(self, recipient, sink, *, aos_bin=None):
        super().__init__(_scope(recipient), aos_bin)
        self._sink = sink

    def mark_secret(self):
        """Call before exposing a sensitive read to the worker."""
        if self._request("secret").get("marked") is not True:
            self.close()
            raise RuntimeError("Failed to label workflow")

    def send(self, recipient, body):
        """The same immutable recipient is checked and passed to the bound sink."""
        with self._lock:
            verdict = self._request(_scope(recipient))
            if verdict.get("allowed") is not True:
                raise PermissionError(verdict.get("reason", "Denied"))
            return self._sink(recipient, body)


class SnapshotGuard(_Session):
    """Expose one approved string by exact ID. No path supplied by a tool is opened."""

    def __init__(self, document_id, text, *, aos_bin=None):
        if type(text) is not str:
            raise TypeError("Expected an approved text snapshot")
        super().__init__("read:" + _scope(document_id, b"read"), aos_bin)
        self._text = text

    def read(self, document_id):
        with self._lock:
            verdict = self._request(_scope(document_id, b"read"))
            if verdict.get("allowed") is not True:
                raise PermissionError("Snapshot unavailable")
            return self._text
