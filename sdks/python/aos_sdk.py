"""
AOS Ultra-Thin Python Harness (<120 LOC, zero external dependencies).

Philosophy: Thin Cognition, Hard Boundary.
- No heavy workflow graph DSL.
- No prompt-based security theater.
- Delegates disposable LLM-generated tool execution directly to the Rust `aos` OS-boundary sandbox.
"""

from __future__ import annotations

import json
import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Dict, Optional


@dataclass
class SandboxExecResult:
    exit_code: int
    elapsed_us: int
    backend: str
    code_sha256: str
    stdout: str
    stderr: str


class AosHarness:
    """Thin client connecting any LLM loop to the Rust AOS OS-boundary CLI/daemon."""

    def __init__(self, aos_bin: Optional[str] = None) -> None:
        if aos_bin:
            self.aos_bin = aos_bin
        else:
            local_release = Path(__file__).resolve().parents[2] / "target" / "release" / "aos"
            if local_release.exists():
                self.aos_bin = str(local_release)
            else:
                found = shutil.which("aos")
                if not found:
                    raise FileNotFoundError(
                        "Could not locate `aos` binary. Build it with `cargo build --release -p aos-cli`."
                    )
                self.aos_bin = found

    def run_ephemeral_tool(self, python_code: str) -> SandboxExecResult:
        """Executes LLM-generated Python code inside AOS's zero-ambient-authority OS sandbox."""
        proc = subprocess.run(
            [self.aos_bin, "sandbox-run", python_code],
            capture_output=True,
            text=True,
            check=False,
        )
        if proc.returncode != 0:
            raise RuntimeError(f"AOS sandbox boundary rejected execution: {proc.stderr.strip()}")
        data: Dict[str, Any] = json.loads(proc.stdout)
        return SandboxExecResult(
            exit_code=data["exit_code"],
            elapsed_us=data["elapsed_us"],
            backend=data["backend"],
            code_sha256=data["code_sha256"],
            stdout=data["stdout"],
            stderr=data["stderr"],
        )

    def run_all_benchmarks(self, out_json: Optional[str] = None) -> Dict[str, Any]:
        """Runs the full Rust comparative benchmark suite and returns parsed JSON results."""
        cmd = [self.aos_bin, "bench", "all"]
        tmp_path = Path(out_json) if out_json else Path("/tmp/aos_bench_latest.json")
        cmd.extend(["--out", str(tmp_path)])
        subprocess.run(cmd, check=True)
        return json.loads(tmp_path.read_text(encoding="utf-8"))


if __name__ == "__main__":
    harness = AosHarness()
    res = harness.run_ephemeral_tool("print('hello from zero-authority AOS sandbox:', 6 * 7)")
    print(f"[{res.backend}] exit={res.exit_code} elapsed={res.elapsed_us}us sha256={res.code_sha256[:12]}...")
    print(res.stdout.strip())
