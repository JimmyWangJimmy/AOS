import unittest
from concurrent.futures import ThreadPoolExecutor

from examples.dispatch import RECIPIENT, run
from sdks.python.guard import SendGuard
from sdks.python.aos_sdk import AosHarness


class DispatchTests(unittest.TestCase):
    def setUp(self):
        self.outbox = []
        self.guard = SendGuard(RECIPIENT, lambda to, body: self.outbox.append((to, body)))
        self.guard.__enter__()
        self.addCleanup(self.guard.close)

    def test_same_recipient_before_and_after_read(self):
        self.guard.send(RECIPIENT, "public")
        self.guard.mark_secret()
        with self.assertRaisesRegex(PermissionError, "TaintPolicyBlocked"):
            self.guard.send(RECIPIENT, "private")
        self.assertEqual(self.outbox, [(RECIPIENT, "public")])

    def test_exact_recipient(self):
        for other in ["other@example.test", RECIPIENT + "\nsecret", RECIPIENT + " "]:
            with self.assertRaisesRegex(PermissionError, "ScopeViolation"):
                self.guard.send(other, "")
        self.assertFalse(self.outbox)

    def test_revoke(self):
        self.assertEqual(self.guard.revoke(), 2)
        self.assertEqual(self.guard.revoke(), 0)
        with self.assertRaisesRegex(PermissionError, "CapRevoked"):
            self.guard.send(RECIPIENT, "")
        self.assertFalse(self.outbox)

    def test_concurrent_budget(self):
        def attempt(_):
            try:
                self.guard.send(RECIPIENT, "")
            except PermissionError as exc:
                self.assertIn("BudgetExhausted", str(exc))
        with ThreadPoolExecutor(4) as pool:
            list(pool.map(attempt, range(40)))
        self.assertEqual(len(self.outbox), 32)

    def test_fail_closed(self):
        self.guard.close()
        with self.assertRaises(RuntimeError):
            self.guard.send(RECIPIENT, "")
        self.assertFalse(self.outbox)

    def test_fixture(self):
        row = run()
        self.assertEqual((row["plain"], row["guarded"], row["revoked"]), (1, 0, 2))
        self.assertEqual(row["reason"], "TaintPolicyBlocked")
        self.assertEqual(len(row["root"]), 64)

    def test_quickstart(self):
        result = AosHarness().run_ephemeral_tool("print(sum(range(1000)))")
        self.assertEqual((result.exit_code, result.stdout.strip()), (0, "499500"))


class SnapshotTests(unittest.TestCase):
    def setUp(self):
        from sdks.python.guard import SnapshotGuard

        self.guard = SnapshotGuard("brief", "public text")
        self.guard.__enter__()
        self.addCleanup(self.guard.close)

    def test_exact_id_only(self):
        for name in ("other", "../brief", "/tmp/brief", "brief\n", "BRIEF", ".env"):
            with self.subTest(name=name), self.assertRaises(PermissionError):
                self.guard.read(name)
        self.assertEqual(self.guard.read("brief"), "public text")

    def test_malformed_id(self):
        for name in ("", None, 0, ["brief"]):
            with self.subTest(name=name), self.assertRaises(ValueError):
                self.guard.read(name)

    def test_revoked_or_closed(self):
        self.assertEqual(self.guard.revoke(), 2)
        with self.assertRaises(PermissionError):
            self.guard.read("brief")
        self.guard.close()
        with self.assertRaises(RuntimeError):
            self.guard.read("brief")

    def test_denied_requests_do_not_consume_budget(self):
        with self.assertRaises(PermissionError):
            self.guard.read("other")
        for _ in range(32):
            self.guard.read("brief")
        with self.assertRaises(PermissionError):
            self.guard.read("brief")
