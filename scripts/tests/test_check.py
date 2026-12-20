"""Tests for scripts/check.py — run with `just test-scripts`."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import check  # noqa: E402


class Documents(unittest.TestCase):
    """#86: the Markdown check reads what git sees, and nothing git ignores."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name)
        self.git("init", "-q")
        for path in ("README.md", "docs/é a.md", "gone.md", "src/app.ts", "logs/a.md", ".pytest_cache/README.md"):
            file = self.repo / path
            file.parent.mkdir(exist_ok=True)
            file.write_text("x\n", encoding="utf-8")
        (self.repo / ".gitignore").write_text("logs/\n", encoding="utf-8")
        (self.repo / ".pytest_cache/.gitignore").write_text("*\n", encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.repo, check=True, capture_output=True)

    def test_tracked_and_new_documents_are_read_ignored_ones_are_not(self):
        self.git("add", "README.md")
        self.assertEqual(check.markdown_files(self.repo), ["README.md", "docs/é a.md", "gone.md"])

    def test_a_deleted_document_is_not_read(self):
        self.git("add", "-A")
        (self.repo / "gone.md").unlink()
        self.assertEqual(check.markdown_files(self.repo), ["README.md", "docs/é a.md"])


if __name__ == "__main__":
    unittest.main()
