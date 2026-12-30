"""Synthetic pre-push checks. Never attach a device or read local test output."""
from hashlib import sha256
from pathlib import Path
import unittest
from unittest.mock import patch

from private_evidence_guard import PUBLIC_ARTWORK, outgoing, restricted, restricted_change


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
        changes = outgoing("upstream", ["refs/heads/a abc refs/heads/a 123"])
        self.assertTrue(any(restricted_change(commit, name) for commit, name in changes))

    @patch("private_evidence_guard.git")
    def test_artwork_must_match_reviewed_bytes(self, git):
        root = Path(__file__).resolve().parents[1]
        for path, expected in PUBLIC_ARTWORK.items():
            artwork = (root / path).read_bytes()
            self.assertEqual(sha256(artwork).hexdigest(), expected)
            git.return_value = artwork
            self.assertFalse(restricted_change("abc", path))
            git.assert_called_with("show", f"abc:{path}")
            git.return_value = b"different content"
            self.assertTrue(restricted_change("abc", path))
            self.assertTrue(restricted_change("abc", f"target/{path}"))

    def test_branch_deletion(self):
        self.assertEqual(list(outgoing("upstream", ["(delete) 000 refs/heads/a 123"])), [])

    def test_ci_does_not_archive_test_reports(self):
        ci = (Path(__file__).resolve().parents[1]/".github/workflows/ci.yml").read_text(encoding="utf8")
        self.assertNotIn("build/reports/tests/", ci)
        self.assertNotIn("android-test-reports", ci)

    def test_all_workflow_artifact_uploads_are_allowlisted(self):
        import re

        allowed_artifact_paths = {
            "apps/android/app/build/outputs/apk/release/*.apk",
            "dist/android/*.apk",
            "dist/installer/PhoneCam-Setup-*.exe",
            "dist/PhoneCam-*-windows-x64.zip",
            "dist/PhoneCam-*-linux-x64.tar.gz",
            "dist/CamWisp-*-linux-x64.deb",
        }
        allowed_release_signing_paths = {
            "${{ runner.temp }}/signpath-binaries-in.zip",
            "${{ steps.build-installer.outputs.installer_path }}",
            "release-manifests/",
        }
        workflows = sorted((Path(__file__).resolve().parents[1] / ".github/workflows").glob("*.yml"))
        self.assertEqual(len(workflows), 4)
        for wf_path in workflows:
            lines = wf_path.read_text(encoding="utf8").splitlines()
            for i, line in enumerate(lines):
                m = re.match(r"^(\s*)(?:-\s*)?uses:\s*['\"]?([^'\"\s]+)['\"]?", line)
                if not m:
                    continue
                uses = m.group(2)
                is_artifact = "upload-artifact@" in uses
                is_pages = "upload-pages-artifact@" in uses
                if not (is_artifact or is_pages):
                    continue
                step_indent = len(m.group(1))
                found_path = None
                for nxt in lines[i + 1 :]:
                    stripped = nxt.strip()
                    if not stripped or stripped.startswith("#"):
                        continue
                    indent = len(nxt) - len(nxt.lstrip())
                    if indent < step_indent or (re.match(r"^\s*-\s+", nxt) and indent <= step_indent):
                        break
                    pm = re.match(r"^\s*path:\s*['\"]?(.+?)['\"]?\s*$", nxt)
                    if pm:
                        found_path = pm.group(1).strip()
                        break
                with self.subTest(workflow=wf_path.name, uses=uses, path=found_path):
                    self.assertIsNotNone(found_path)
                    if is_artifact:
                        allowed = set(allowed_artifact_paths)
                        if wf_path.name == "release.yml":
                            allowed |= allowed_release_signing_paths
                        self.assertIn(found_path, allowed)
                    else:
                        self.assertEqual(found_path, "website")


if __name__ == "__main__":
    unittest.main()
