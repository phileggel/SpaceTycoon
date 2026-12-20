"""Tests for scripts/reviews-ran.py (#148) — run with `just test-scripts`."""

import contextlib
import importlib.util
import io
import os
import re
import shutil
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "reviews-ran.py"
SPEC = importlib.util.spec_from_file_location("reviews_ran", SCRIPT)
reviews_ran = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(reviews_ran)


class Lanes(unittest.TestCase):
    """The lanes a path owes, as the table of docs/loop.md § 4 gives them."""

    def check(self, path, *lanes):
        self.assertEqual(reviews_ran.lanes_for([path]), {f"reviewer-{lane}" for lane in lanes}, path)

    def test_rust(self):
        self.check("src-tauri/src/context/fleet/domain/ship.rs", "backend", "arch")
        self.check("crates/engine/src/lib.rs", "backend", "arch")

    def test_the_command_surface_adds_security(self):
        self.check("src-tauri/src/use_cases/save_game/api.rs", "backend", "arch", "security")
        self.check("src-tauri/src/shared/infrastructure/specta_builder.rs", "backend", "arch", "security")
        self.check("src-tauri/capabilities/default.json", "security")

    def test_frontend(self):
        self.check("src/features/map/Map.tsx", "frontend", "arch")
        self.check("src/lib/money.ts", "frontend", "arch")
        self.check("vite.config.ts")

    def test_infrastructure(self):
        for path in (
            ".github/workflows/quality.yml",
            ".githooks/pre-push",
            "scripts/merge.py",
            "justfile",
            "package.json",
            "src-tauri/Cargo.toml",
            "src-tauri/tauri.conf.json",
            "rust-toolchain.toml",
            ".claude/settings.json",
            ".claude/agents/reviewer-arch.md",
            ".claude/skills/run-entry/SKILL.md",
        ):
            self.check(path, "infra")

    def test_e2e(self):
        self.check("e2e/build/build.test.ts", "e2e")

    def test_documents_and_data_owe_none(self):
        for path in ("docs/loop.md", "CLAUDE.md", ".githooks/README.md", "assets/data/balance.json", "src/index.css"):
            self.check(path)

    def test_every_lane_of_the_loop_is_known(self):
        section = (ROOT / "docs/loop.md").read_text(encoding="utf-8").split("## 4.")[1].split("Also:")[0]
        lanes = {lane for _, owed in reviews_ran.LANES for lane in owed}
        self.assertEqual(set(re.findall(r"`(reviewer-[a-z0-9]+)`", section)), lanes)


class Repository(unittest.TestCase):
    """A repository with a branch cut from origin/main."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name)
        self.git("init", "-q", "-b", "main")
        self.commit("README.md")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        self.git("checkout", "-q", "-b", "feat/1-x")

    def tearDown(self):
        self.tmp.cleanup()

    def git(self, *args):
        identity = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.hooksPath=/dev/null"]
        out = subprocess.run(["git", *identity, *args], cwd=self.repo, check=True, capture_output=True, text=True)
        return out.stdout.strip()

    def commit(self, path):
        file = self.repo / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(path, encoding="utf-8")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "x")

    def report(self, lane, age=-5, text="## report"):
        file = self.repo / ".review" / f"{lane}-2026-12-20-01.md"
        file.parent.mkdir(exist_ok=True)
        file.write_text(text, encoding="utf-8")
        os.utime(file, (time.time() - age,) * 2)


class Push(Repository):
    """What the script answers."""

    def push(self, branch="feat/1-x"):
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            code = reviews_ran.main([f"refs/heads/{branch}", self.git("rev-parse", "HEAD")], self.repo)
        return code, printed.getvalue()

    def test_code_with_no_report_is_refused_naming_each_lane(self):
        self.commit("src-tauri/src/lib.rs")
        code, printed = self.push()
        self.assertEqual(code, 1)
        self.assertIn("reviewer-backend", printed)
        self.assertIn("reviewer-arch", printed)

    def test_one_missing_lane_is_enough_to_refuse(self):
        self.commit("src-tauri/src/lib.rs")
        self.report("reviewer-arch")
        code, printed = self.push()
        self.assertEqual(code, 1)
        self.assertIn("reviewer-backend", printed)
        self.assertNotIn("reviewer-arch", printed)

    def test_every_report_made_on_the_branch_passes(self):
        self.commit("src-tauri/src/lib.rs")
        self.report("reviewer-arch")
        self.report("reviewer-backend")
        self.assertEqual(self.push()[0], 0)

    def test_a_report_older_than_the_branch_does_not_count(self):
        self.commit("justfile")
        self.report("reviewer-infra", age=3600)
        self.assertEqual(self.push()[0], 1)

    def test_an_empty_report_does_not_count(self):
        self.commit("justfile")
        self.report("reviewer-infra", text="")
        self.assertEqual(self.push()[0], 1)

    def test_documents_pass_with_no_report(self):
        self.commit("docs/a.md")
        self.assertEqual(self.push()[0], 0)

    def test_a_branch_with_no_reflog_is_dated_by_its_first_commit(self):
        self.commit("justfile")
        self.report("reviewer-infra")
        self.git("reflog", "expire", "--expire=now", "--all")
        self.assertEqual(self.push()[0], 0)

    def test_a_range_that_cannot_be_read_is_refused(self):
        self.git("update-ref", "-d", "refs/remotes/origin/main")
        self.commit("justfile")
        self.assertEqual(self.push()[0], 1)


class Hook(Repository):
    """The real `pre-push`, on real pushes to a bare repository."""

    def setUp(self):
        super().setUp()
        self.remote = tempfile.TemporaryDirectory()
        subprocess.run(["git", "init", "-q", "--bare", self.remote.name], check=True)
        self.git("remote", "add", "origin", self.remote.name)
        self.git("push", "-q", "origin", "main")
        for path in (".githooks/pre-push", "scripts/reviews-ran.py", "scripts/docs-only.py"):
            (self.repo / path).parent.mkdir(exist_ok=True)
            shutil.copy(ROOT / path, self.repo / path)

    def tearDown(self):
        self.remote.cleanup()
        super().tearDown()

    def pushes(self, *refs):
        hooks = f"core.hooksPath={self.repo}/.githooks"
        out = subprocess.run(
            ["git", "-c", hooks, "push", "origin", *refs], cwd=self.repo, capture_output=True, text=True, check=False
        )
        return out.returncode == 0

    def test_every_way_to_name_the_branch_is_held(self):
        self.commit("justfile")
        for ref in ("feat/1-x", "HEAD", "HEAD:refs/heads/y", self.git("rev-parse", "HEAD") + ":refs/heads/z"):
            self.assertFalse(self.pushes(ref), ref)
        self.report("reviewer-infra")
        for ref in ("HEAD:refs/heads/y", self.git("rev-parse", "HEAD") + ":refs/heads/z", "HEAD"):
            self.assertTrue(self.pushes(ref), ref)

    def test_a_report_older_than_the_branch_is_refused_for_head_too(self):
        self.commit("justfile")
        self.report("reviewer-infra", age=3600)
        self.assertFalse(self.pushes("HEAD"))

    def test_a_detached_head_is_dated_by_its_first_commit(self):
        self.git("checkout", "-q", "--detach")
        self.commit("justfile")
        self.report("reviewer-infra", age=3600)
        log = self.repo / ".git/logs/HEAD"
        commit = self.git("rev-parse", "HEAD")
        log.write_text(f"{commit} {commit} t <t@t> 1577836800 +0000\tlong ago\n" + log.read_text())
        self.assertFalse(self.pushes("HEAD:refs/heads/y"))

    def test_a_later_push_and_a_tag_are_not_held(self):
        self.commit("justfile")
        self.git("push", "-q", "--no-verify", "origin", "HEAD")
        self.commit("package.json")
        self.assertTrue(self.pushes("HEAD"))
        self.git("tag", "batch/2026-12-20")
        self.assertTrue(self.pushes("batch/2026-12-20"))


if __name__ == "__main__":
    unittest.main()
