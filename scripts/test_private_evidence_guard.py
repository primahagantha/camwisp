"""Synthetic pre-push checks. Never attach a device or read local test output."""
import unittest
from unittest.mock import patch

from private_evidence_guard import outgoing, restricted


class EvidenceGuard(unittest.TestCase):
    def test_private_paths(self):
        for path in (".codex/result/report.md", "app/test-results/report.xml",
                     "nested/target/example.txt", "example-clock1.txt", "audio.WAV",
                     "example.PnG", "trace.jsonl", "example/devices.json", "frames.nv12"):
            with self.subTest(path=path):
                self.assertTrue(restricted(path))

    def test_source_and_method_allowed(self):
        for path in ("scripts/handoff_bench.py", "docs/method.md", "src/main.rs"):
            self.assertFalse(restricted(path))

    @patch("private_evidence_guard.git")
    def test_intermediate_commit_is_inspected(self, git):
        git.side_effect = [b"abc\ndef\n", b"src/main.rs\0", b"capture.mp4\0"]
        names = outgoing("upstream", ["refs/heads/a abc refs/heads/a 123"])
        self.assertTrue(any(map(restricted, names)))

    def test_branch_deletion(self):
        self.assertEqual(list(outgoing("upstream", ["(delete) 000 refs/heads/a 123"])), [])

    def test_ci_does_not_archive_test_reports(self):
        from pathlib import Path
        ci = (Path(__file__).resolve().parents[1]/".github/workflows/ci.yml").read_text(encoding="utf8")
        self.assertNotIn("build/reports/tests/", ci)
        self.assertNotIn("android-test-reports", ci)


if __name__ == "__main__":
    unittest.main()
