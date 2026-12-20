"""Tests for scripts/godot.py — run with `just test-scripts`. Godot itself is not run."""

import hashlib
import importlib.util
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


class Output(unittest.TestCase):
    def test_what_broke_is_seen_though_godot_exits_0(self):
        output = "ok   test_a\nSCRIPT ERROR: Parse Error: x\n   ERROR: y\nno ERROR: here\n"
        self.assertEqual(
            godot.broken_lines(output), ["SCRIPT ERROR: Parse Error: x", "   ERROR: y"]
        )


if __name__ == "__main__":
    unittest.main()
