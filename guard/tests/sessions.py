"""Black-box process tests against synthetic macOS fixtures. No credentials or outside services."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

CLI = Path(__file__).resolve().parents[2] / "target/release/aos"


def invoke(*args):
    return subprocess.run([CLI, *args], capture_output=True, text=True, timeout=15)


class Sessions(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.project = self.root / 'sample ("read me")'
        self.project.mkdir()
        (self.project / "note").write_text("safe")

    def test_doctor(self):
        result = invoke("doctor")
        self.assertEqual(result.returncode, 0, result)
        self.assertGreaterEqual(result.stdout.count("PASS"), 13)

    def test_special_chars(self):
        result = invoke("run", "/bin/cat", "--workspace", self.project, "--", "note")
        self.assertEqual(result.stdout, "safe", result)

    def test_refuse_invalid_options(self):
        for flags in [
            ["--workspace", "/"], ["--workspace", self.root / "missing"],
            ["--workspace", self.root, "--local-port", "0"],
            ["--workspace", self.root, "--local-port", "443"],
            ["--workspace", self.root, "--local-port", "65536"],
            ["--workspace", self.root, "--allow-all"],
        ]:
            result = invoke("run", "/bin/echo", *flags, "--", "should not execute")
            self.assertEqual(result.returncode, 2, result)
            self.assertFalse(result.stdout)

    def test_inventory_minimizes_data(self):
        rows = json.loads(invoke("inventory").stdout)
        for row in rows:
            self.assertEqual(set(row), {"pid", "name", "mode", "files", "sockets"})
            self.assertEqual(row["mode"], "observed")

    def test_exit_and_cleanup(self):
        result = invoke("run", "/bin/sh", "--workspace", self.project,
                        "--", "-c", 'echo "$HOME"; exit 17')
        self.assertEqual(result.returncode, 17)
        home = result.stdout.strip()
        self.assertTrue(home.startswith("/private/tmp/aos-"))
        self.assertFalse(Path(home).exists())

    def test_stop_own_session(self):
        with subprocess.Popen([CLI, "run", "/bin/sh", "--workspace", self.project,
                               "--", "-c", 'echo ready; /bin/sleep 20'],
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as proc:
            try:
                self.assertEqual(proc.stdout.readline().strip(), "ready")
                proc.terminate()
                self.assertEqual(proc.wait(timeout=3), 137)
                self.assertEqual(proc.stdout.read(), "")
            finally:
                if proc.poll() is None:
                    proc.terminate()

    def test_regular_secret_names(self):
        for item in (".env.local", "id_ed25519", "auth.PEM", "client.key", "vault.kdbx"):
            (self.project / item).write_text("synthetic")
            res = invoke("run", "/bin/cat", "--workspace", self.project, "--", item)
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("Operation not permitted", res.stderr)
            self.assertEqual(res.stdout, "")


if __name__ == "__main__":
    unittest.main()
