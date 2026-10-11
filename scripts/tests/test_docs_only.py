"""Tests for scripts/docs-only.py — run with `just test-scripts`."""

import importlib.util
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "docs-only.py"
SPEC = importlib.util.spec_from_file_location("docs_only", SCRIPT)
docs_only = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(docs_only)


class Classification(unittest.TestCase):
    def test_markdown_alone_is_docs_only(self):
        self.assertTrue(docs_only.is_docs_only(["docs/work/queue.md", "CLAUDE.md"]))

    def test_one_other_file_makes_it_code(self):
        self.assertFalse(docs_only.is_docs_only(["docs/workflow.md", "justfile"]))

    def test_a_name_that_only_contains_md_is_code(self):
        self.assertFalse(docs_only.is_docs_only(["src/notes.md.ts", "docs/readme.mdx"]))

    def test_no_change_is_not_docs_only(self):
        self.assertFalse(docs_only.is_docs_only([]))


class Range(unittest.TestCase):
    """DEBT-024: the verdict on a real range, as the hook and CI ask for it."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name)
        self.git("init", "-q", "-b", "main")
        self.commit("src/app.ts", "first")

    def tearDown(self):
        self.tmp.cleanup()

    def git(self, *args: str) -> str:
        done = subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.hooksPath=/dev/null", *args],
            cwd=self.repo, capture_output=True, text=True, check=True,
        )
        return done.stdout.strip()

    def commit(self, path: str, text: str) -> str:
        target = self.repo / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
        self.git("add", "-A")
        self.git("commit", "-q", "-m", f"chore: {path}")
        return self.git("rev-parse", "HEAD")

    def verdict(self, base: str, head: str) -> int:
        return subprocess.run(
            ["python3", str(SCRIPT), base, head], cwd=self.repo, capture_output=True, check=False
        ).returncode

    def test_a_markdown_commit_is_docs_only(self):
        base = self.git("rev-parse", "HEAD")
        head = self.commit("docs/a.md", "a")
        self.assertEqual(self.verdict(base, head), 0)

    def test_a_code_commit_among_markdown_ones_is_code(self):
        base = self.git("rev-parse", "HEAD")
        self.commit("docs/a.md", "a")
        self.commit("src/app.ts", "second")
        head = self.commit("docs/b.md", "b")
        self.assertEqual(self.verdict(base, head), 1)

    def test_a_code_file_renamed_to_markdown_is_code(self):
        base = self.git("rev-parse", "HEAD")
        self.git("mv", "src/app.ts", "notes.md")
        self.git("commit", "-q", "-m", "chore: rename")
        self.assertEqual(self.verdict(base, self.git("rev-parse", "HEAD")), 1)

    def test_only_the_branch_side_counts_when_the_base_moved(self):
        fork = self.git("rev-parse", "HEAD")
        self.git("checkout", "-q", "-b", "docs/x")
        head = self.commit("docs/a.md", "a")
        self.git("checkout", "-q", "main")
        base = self.commit("src/app.ts", "moved")
        self.assertNotEqual(base, fork)
        self.assertEqual(self.verdict(base, head), 0)

    def test_a_base_that_cannot_be_read_is_code(self):
        head = self.commit("docs/a.md", "a")
        for base in ("", "0" * 40, "f" * 40):
            self.assertEqual(self.verdict(base, head), 1, base)

    def test_an_empty_range_is_code(self):
        head = self.git("rev-parse", "HEAD")
        self.assertEqual(self.verdict(head, head), 1)


if __name__ == "__main__":
    unittest.main()
