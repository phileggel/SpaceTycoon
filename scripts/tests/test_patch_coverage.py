"""Tests for scripts/patch-coverage.py — run with `just test-scripts`."""

import importlib.util
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "patch-coverage.py"
SPEC = importlib.util.spec_from_file_location("patch_coverage", SCRIPT)
patch_coverage = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(patch_coverage)


class Parsing(unittest.TestCase):
    def test_a_diff_gives_the_lines_each_file_gains(self):
        diff = (
            "diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n"
            "@@ -1 +1,2 @@\n-old\n+new\n+new\n@@ -9,0 +11 @@ fn\n+more\n"
            "diff --git a/src/b.ts b/src/b.ts\n--- a/src/b.ts\n+++ b/src/b.ts\n"
            "@@ -4,2 +3,0 @@\n-gone\n-gone\n"
            "diff --git a/src/c.ts b/src/c.ts\n--- a/src/c.ts\n+++ /dev/null\n"
            "@@ -1 +0,0 @@\n-gone\n"
        )
        self.assertEqual(patch_coverage.changed_lines(diff), {"src/a.ts": {1, 2, 11}})

    def test_an_added_line_that_looks_like_a_file_name_is_not_one(self):
        diff = (
            "diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n"
            "@@ -1,0 +1 @@\n+++ b/other\n@@ -5,0 +6 @@\n+x\n"
        )
        self.assertEqual(patch_coverage.changed_lines(diff), {"src/a.ts": {1, 6}})

    def test_lcov_paths_are_read_from_the_root(self):
        lcov = "SF:/repo/src-tauri/a.rs\nDA:1,0\nDA:1,3\nend_of_record\nSF:src/a.ts\nDA:2,0\n"
        self.assertEqual(
            patch_coverage.read_lcov(lcov, Path("/repo")),
            {"src-tauri/a.rs": {1: 3}, "src/a.ts": {2: 0}},
        )

    def test_a_line_with_a_branch_never_taken_is_not_hit(self):
        """As Codecov counts it: gh#137 was refused on such a line."""
        lcov = (
            "SF:src/a.ts\nDA:1,9\nDA:2,9\nDA:3,9\n"
            "BRDA:1,0,0,9\nBRDA:1,0,1,0\nBRDA:2,1,0,4\nBRDA:2,1,1,5\nBRDA:3,2,0,-\n"
        )
        self.assertEqual(
            patch_coverage.read_lcov(lcov, Path("/repo")), {"src/a.ts": {1: 0, 2: 9, 3: 0}}
        )

    def test_lines_are_listed_as_ranges(self):
        self.assertEqual(patch_coverage.as_ranges({9, 3, 5, 4}), "3-5, 9")


class Verdict(unittest.TestCase):
    """The command on a real branch, as the agent runs it before a push."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name).resolve()
        self.git("init", "-q", "-b", "main")
        self.write(".gitignore", "coverage/\n")
        self.write("src/a.ts", "one\n")
        self.commit()
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")

    def tearDown(self):
        self.tmp.cleanup()

    def git(self, *args: str) -> None:
        subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.hooksPath=/dev/null", *args],
            cwd=self.repo, capture_output=True, text=True, check=True,
        )

    def write(self, path: str, text: str) -> None:
        target = self.repo / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)

    def commit(self) -> None:
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "chore: x")

    def report(self, side: str, text: str, age: int = -60) -> None:
        """A report written `-age` seconds after now: 60 by default, so it is fresh."""
        path = f"coverage/{side}/lcov.info"
        self.write(path, text)
        written = (self.repo / path).stat().st_mtime - age
        os.utime(self.repo / path, (written, written))

    def run_it(self) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            ["python3", str(SCRIPT)], cwd=self.repo, capture_output=True, text=True, check=False
        )

    def test_a_branch_below_the_project_is_refused_with_its_lines(self):
        self.write("src/a.ts", "one\ntwo\nthree\n")
        self.commit()
        self.report("frontend", "SF:src/a.ts\nDA:1,1\nDA:2,1\nDA:3,0\n")
        done = self.run_it()
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn("src/a.ts: 3", done.stdout)
        self.assertIn("50.0 % of 2 changed lines, project 66.7 %", done.stdout)

    def test_a_branch_at_the_project_level_passes(self):
        self.write("src/a.ts", "one\ntwo\n")
        self.commit()
        self.report("frontend", "SF:src/a.ts\nDA:1,1\nDA:2,1\n")
        self.assertEqual(self.run_it().returncode, 0)

    def test_a_missing_report_names_its_recipe(self):
        self.write("src-tauri/src/a.rs", "fn a() {}\n")
        self.commit()
        done = self.run_it()
        self.assertEqual(done.returncode, 2)
        self.assertIn("just coverage-be", done.stderr)

    def test_the_engine_crate_is_backend_code(self):
        self.write("crates/engine/src/a.rs", "fn a() {}\n")
        self.assertIn("uncommitted", self.run_it().stderr)
        self.commit()
        done = self.run_it()
        self.assertEqual(done.returncode, 2)
        self.assertIn("just coverage-be", done.stderr)

    def test_a_report_older_than_the_code_is_refused(self):
        self.write("src/a.ts", "one\ntwo\n")
        self.commit()
        self.report("frontend", "SF:src/a.ts\nDA:2,1\n", age=60)
        done = self.run_it()
        self.assertEqual(done.returncode, 2)
        self.assertIn("older", done.stderr)

    def test_uncommitted_code_is_refused(self):
        self.write("src/new.ts", "x\n")
        self.assertEqual(self.run_it().returncode, 2)

    def test_a_deleted_file_needs_no_report(self):
        self.git("rm", "-q", "src/a.ts")
        self.git("commit", "-q", "-m", "chore: x")
        self.assertEqual(self.run_it().returncode, 0)

    def test_a_branch_without_measured_code_passes(self):
        self.write("docs/a.md", "a\n")
        self.commit()
        self.assertEqual(self.run_it().returncode, 0)


if __name__ == "__main__":
    unittest.main()
