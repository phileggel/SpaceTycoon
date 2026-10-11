"""Tests for the guards of scripts/release.py — run with `just test-scripts`."""

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))  # release.py imports check.py as a sibling
SPEC = importlib.util.spec_from_file_location("release", SCRIPTS / "release.py")
release = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(release)


def git(cwd: Path, *args: str) -> str:
    done = subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.hooksPath=/dev/null", *args],
        cwd=cwd, capture_output=True, text=True, check=True,
    )
    return done.stdout.strip()


class ReleaseRepo(unittest.TestCase):
    """A clone on `main`, level with its origin, holding the files a release edits."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.origin = root / "origin.git"
        self.repo = root / "clone"
        git(root, "init", "-q", "--bare", "-b", "main", str(self.origin))
        git(root, "clone", "-q", str(self.origin), str(self.repo))
        git(self.repo, "checkout", "-q", "-b", "main")
        # The script commits and tags by itself: the clone carries its own identity.
        git(self.repo, "config", "user.name", "t")
        git(self.repo, "config", "user.email", "t@t")
        (self.repo / "src-tauri").mkdir()
        files = {
            "package.json": json.dumps({"name": "game", "version": "0.3.0"}, indent=2) + "\n",
            "package-lock.json": json.dumps(
                {
                    "name": "game",
                    "version": "0.2.0",
                    "packages": {"": {"name": "game", "version": "0.2.0"}, "node_modules/x": {"version": "9.9.9"}},
                },
                indent=2,
            )
            + "\n",
            "src-tauri/Cargo.toml": "",
            "src-tauri/Cargo.lock": "",
            "src-tauri/tauri.conf.json": "{}\n",
            "CHANGELOG.md": "# Changelog\n",
            "README.md": "game\n",
        }
        for name, text in files.items():
            (self.repo / name).write_text(text)
        self.commit("chore: start")
        git(self.repo, "push", "-q", "-u", "origin", "main")
        self.manager = release.ReleaseManager()
        self.manager.repo_root = self.repo
        self.manager.new_version = "0.4.0"

    def tearDown(self):
        self.tmp.cleanup()

    def commit(self, title: str):
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", title)


class StartingState(ReleaseRepo):
    """FLOW-010: a tag is only cut from a clean main that is what origin holds."""

    def test_a_clean_main_level_with_origin_may_release(self):
        self.assertIsNone(self.manager.starting_state_problem())
        self.assertTrue(self.manager.check_starting_state())

    def test_another_branch_is_refused(self):
        git(self.repo, "checkout", "-q", "-b", "feat/x")
        self.assertIn('"feat/x"', self.manager.starting_state_problem())
        self.assertFalse(self.manager.check_starting_state())

    def test_a_changed_file_is_refused(self):
        (self.repo / "README.md").write_text("edited\n")
        self.assertIn("README.md", self.manager.starting_state_problem())

    def test_an_untracked_file_is_refused(self):
        (self.repo / "notes.txt").write_text("x\n")
        self.assertIn("notes.txt", self.manager.starting_state_problem())

    def test_a_main_ahead_of_origin_is_refused(self):
        (self.repo / "README.md").write_text("edited\n")
        self.commit("docs: unpushed")
        self.assertIn("differs from origin/main", self.manager.starting_state_problem())

    def test_a_main_behind_origin_is_refused(self):
        other = Path(self.tmp.name) / "other"
        git(Path(self.tmp.name), "clone", "-q", str(self.origin), str(other))
        (other / "README.md").write_text("theirs\n")
        git(other, "add", "-A")
        git(other, "commit", "-q", "-m", "docs: theirs")
        git(other, "push", "-q", "origin", "main")
        self.assertIn("differs from origin/main", self.manager.starting_state_problem())

    def test_an_origin_that_cannot_be_fetched_is_refused(self):
        git(self.repo, "remote", "set-url", "origin", str(Path(self.tmp.name) / "gone.git"))
        self.assertIn("could not be fetched", self.manager.starting_state_problem())

    def test_a_dry_run_says_so_and_goes_on(self):
        (self.repo / "notes.txt").write_text("x\n")
        self.manager.mode = release.Mode.DRY_RUN
        self.assertTrue(self.manager.check_starting_state())


class ReleaseFiles(ReleaseRepo):
    """FLOW-010: the release commit holds package-lock.json and leaves nothing behind."""

    def test_package_lock_takes_the_new_version_in_both_places(self):
        self.manager._update_package_lock()
        lock = json.loads((self.repo / "package-lock.json").read_text())
        self.assertEqual(lock["version"], "0.4.0")
        self.assertEqual(lock["packages"][""]["version"], "0.4.0")
        self.assertEqual(lock["packages"]["node_modules/x"]["version"], "9.9.9")

    def test_only_files_outside_the_release_are_leftovers(self):
        (self.repo / "CHANGELOG.md").write_text("# Changelog\n\n## 0.4.0\n")
        (self.repo / "package-lock.json").write_text("{}\n")
        self.assertEqual(self.manager.leftover_changes(), [])
        (self.repo / "README.md").write_text("reformatted\n")
        self.assertEqual(self.manager.leftover_changes(), ["README.md"])

    def test_a_file_the_checks_changed_is_reported_before_anything_is_written(self):
        self.assertTrue(self.manager.report_leftovers("The checks changed"))
        (self.repo / "README.md").write_text("rewritten by a check\n")
        self.assertFalse(self.manager.report_leftovers("The checks changed"))

    def test_package_lock_keeps_text_that_is_not_ascii(self):
        lock = self.repo / "package-lock.json"
        data = json.loads(lock.read_text())
        data["packages"]["node_modules/x"]["author"] = "Zoë"
        lock.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
        self.manager._update_package_lock()
        self.assertIn("Zoë", lock.read_text())

    def test_a_leftover_file_stops_the_release_commit(self):
        (self.repo / "CHANGELOG.md").write_text("# Changelog\n\n## 0.4.0\n")
        (self.repo / "README.md").write_text("reformatted\n")
        before = git(self.repo, "rev-parse", "HEAD")
        self.assertFalse(self.manager.commit_and_tag())
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), before)
        self.assertEqual(git(self.repo, "tag"), "")

    def test_the_release_commit_holds_package_lock(self):
        self.manager._update_package_lock()
        (self.repo / "CHANGELOG.md").write_text("# Changelog\n\n## 0.4.0\n")
        self.assertTrue(self.manager.commit_and_tag())
        committed = git(self.repo, "show", "--name-only", "--pretty=", "HEAD").splitlines()
        self.assertEqual(sorted(committed), ["CHANGELOG.md", "package-lock.json"])
        self.assertEqual(git(self.repo, "tag"), "v0.4.0")
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")


if __name__ == "__main__":
    unittest.main()
