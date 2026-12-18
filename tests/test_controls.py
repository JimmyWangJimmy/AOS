import unittest
from benchmarks.run_2026_mcp_benchmarks import compare_replay


class ControlTests(unittest.TestCase):
    def test_equality_cannot_see_confidentiality(self):
        result = compare_replay([
            ("normal", "send", "send", "CLEAN", 1),
            ("redirect", "send", "other", "CLEAN", 1),
            ("secret", "send", "send", "SECRET", 1),
        ])
        self.assertEqual([v["allowed"] for v in result["verdicts"]], [True, False, False])
        self.assertEqual(result["controls"]["single_entry_allowlist_allowed"], 2)
        self.assertEqual(result["controls"]["rust_disagreements_with_equality"], 1)
