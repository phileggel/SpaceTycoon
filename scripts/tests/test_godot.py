"""Tests for scripts/godot.py — run with `just test-scripts`. Godot itself is not run."""

import hashlib
import importlib.util
import shutil
import tempfile
import unittest
import zipfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "godot.py"
SPEC = importlib.util.spec_from_file_location("godot", SCRIPT)
godot = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(godot)


class Fetch(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.archive = self.root / "godot.zip"
        with zipfile.ZipFile(self.archive, "w") as content:
            content.writestr(godot.ARCHIVE, "the binary")
        self.sha512 = hashlib.sha512(self.archive.read_bytes()).hexdigest()

    def fetch(self, sha512: str) -> Path:
        return godot.fetch(self.root / "tools", self.archive.as_uri(), sha512)

    def test_the_archive_that_matches_gives_a_binary_that_runs(self):
        binary = self.fetch(self.sha512)
        self.assertEqual(binary.read_text(), "the binary")
        self.assertTrue(binary.stat().st_mode & 0o100)

    def test_another_checksum_is_refused_and_leaves_nothing(self):
        with self.assertRaisesRegex(godot.CannotFetch, "checksum"):
            self.fetch("0" * 128)
        self.assertEqual([p for p in (self.root / "tools").rglob("*") if p.is_file()], [])

    def test_an_unreachable_address_is_refused(self):
        self.archive.unlink()
        with self.assertRaises(godot.CannotFetch):
            self.fetch(self.sha512)

    def test_a_binary_already_there_is_not_fetched_again(self):
        first = self.fetch(self.sha512)
        self.archive.unlink()
        self.assertEqual(self.fetch(self.sha512), first)


class FetchTemplates(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.archive = self.root / "templates.tpz"
        with zipfile.ZipFile(self.archive, "w") as content:
            for name in godot.LINUX_TEMPLATES:
                content.writestr(f"templates/{name}", name)
            content.writestr("templates/windows_release_x86_64.exe", "not wanted")
        self.sha512 = hashlib.sha512(self.archive.read_bytes()).hexdigest()

    def fetch(self, sha512: str) -> Path:
        return godot.fetch_templates(self.root / "tools", self.archive.as_uri(), sha512)

    def test_only_the_linux_templates_are_kept_where_godot_looks(self):
        data = self.fetch(self.sha512)
        kept = data / "godot" / "export_templates" / "4.8.stable"
        self.assertEqual(sorted(p.name for p in kept.iterdir()), sorted(godot.LINUX_TEMPLATES))
        self.assertTrue((kept / "linux_release.x86_64").stat().st_mode & 0o100)

    def test_another_checksum_is_refused_and_leaves_nothing(self):
        with self.assertRaisesRegex(godot.CannotFetch, "checksum"):
            self.fetch("0" * 128)
        self.assertEqual([p for p in (self.root / "tools").rglob("*") if p.is_file()], [])

    def test_templates_without_the_linux_ones_are_refused(self):
        with zipfile.ZipFile(self.archive, "w") as content:
            content.writestr("templates/version.txt", "4.8.stable")
        sha512 = hashlib.sha512(self.archive.read_bytes()).hexdigest()
        with self.assertRaisesRegex(godot.CannotFetch, "linux_release"):
            self.fetch(sha512)

    def test_templates_already_there_are_not_fetched_again(self):
        first = self.fetch(self.sha512)
        self.archive.unlink()
        self.assertEqual(self.fetch(self.sha512), first)


class Start(unittest.TestCase):
    def game(self, script: str) -> Path:
        folder = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: shutil.rmtree(folder))
        game = folder / "SpaceTycoon.x86_64"
        game.write_text(f"#!/bin/sh\n{script}\n")
        game.chmod(0o755)
        return game

    def test_a_game_that_shows_its_first_screen_has_started(self):
        game = self.game(f'echo "{godot.FIRST_SCREEN}"')
        self.assertEqual(godot.start(game), 0)

    def test_a_game_that_never_shows_it_has_not(self):
        self.assertEqual(godot.start(self.game("echo started")), 1)

    def test_a_game_that_shows_it_but_broke_has_not(self):
        game = self.game(f'echo "ERROR: no bridge"; echo "{godot.FIRST_SCREEN}"')
        self.assertEqual(godot.start(game), 1)

    def test_a_game_that_fails_has_not(self):
        game = self.game(f'echo "{godot.FIRST_SCREEN}"; exit 3')
        self.assertEqual(godot.start(game), 1)

    def test_no_package_is_a_failure(self):
        self.assertEqual(godot.start(Path(tempfile.gettempdir()) / "no-such-game"), 1)


class Headless(unittest.TestCase):
    def test_a_godot_that_does_not_end_is_a_failure(self):
        sleeper = Path(tempfile.mkdtemp()) / "godot"
        self.addCleanup(lambda: sleeper.unlink())
        sleeper.write_text("#!/bin/sh\necho started\nexec sleep 30\n")
        sleeper.chmod(0o755)
        original = godot.subprocess.run

        def quick(*args, **kwargs):
            return original(*args, **{**kwargs, "timeout": 0.5})

        godot.subprocess.run = quick
        self.addCleanup(lambda: setattr(godot.subprocess, "run", original))
        code, output = godot.headless(sleeper, [], {})
        self.assertEqual(code, 1)
        self.assertIn("did not end", output)


class Import(unittest.TestCase):
    def godot(self, script: str) -> Path:
        folder = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: shutil.rmtree(folder))
        binary = folder / "godot"
        binary.write_text(f"#!/bin/sh\n{script}\n")
        binary.chmod(0o755)
        return binary

    def test_a_first_import_that_aborts_is_run_again(self):
        mark = Path(tempfile.mkdtemp()) / "imported"
        self.addCleanup(lambda: shutil.rmtree(mark.parent))
        aborts_once = f'[ -e {mark} ] && echo second && exit 0; touch {mark}; echo "ERROR: font"; exit 134'
        self.assertEqual(godot.import_project(self.godot(aborts_once), {}), (0, "second\n"))

    def test_an_import_that_always_fails_is_a_failure(self):
        code, _ = godot.import_project(self.godot("exit 1"), {})
        self.assertEqual(code, 1)


class Output(unittest.TestCase):
    def test_what_broke_is_seen_though_godot_exits_0(self):
        output = "ok   test_a\nSCRIPT ERROR: Parse Error: x\n   ERROR: y\nno ERROR: here\n"
        self.assertEqual(
            godot.broken_lines(output), ["SCRIPT ERROR: Parse Error: x", "   ERROR: y"]
        )


if __name__ == "__main__":
    unittest.main()
