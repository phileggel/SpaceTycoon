"""Tests for scripts/flow-pin.py — run with `just test-scripts`."""

import contextlib
import importlib.util
import io
import json
import os
import tempfile
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "flow-pin.py"
SPEC = importlib.util.spec_from_file_location("flow_pin", SCRIPT)
flow_pin = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(flow_pin)

SETTINGS = """{
  "extraKnownMarketplaces": {
    "daneel": {
      "source": {
        "source": "github",
        "repo": "owner/daneel",
        "ref": "app--v0.28.0"
      }
    }
  },
  "permissions": { "allow": ["Bash(just *)"] },
  "enabledPlugins": {
    "flow@daneel": true,
    "app@daneel": false,
    "other@elsewhere": true
  }
}
"""

CHANGELOG = """# Changelog — flow

What a project must act on.

## flow 0.10.0 — 2026-12-26

- Ten. To take it: delete the form.

## flow 0.9.0 — 2026-12-20

- Nine. To take it: nothing.

## flow 0.8.1 — 2026-12-19

- Eight.
"""


class MoveRef(unittest.TestCase):
    def test_only_the_ref_changes(self):
        moved = flow_pin.move_ref(SETTINGS, "flow--v0.17.0")
        self.assertEqual(moved, SETTINGS.replace("app--v0.28.0", "flow--v0.17.0"))
        self.assertEqual(json.loads(moved)["permissions"], {"allow": ["Bash(just *)"]})

    def test_the_same_ref_changes_nothing(self):
        self.assertEqual(flow_pin.move_ref(SETTINGS, "app--v0.28.0"), SETTINGS)

    def test_a_file_that_pins_no_marketplace_is_refused(self):
        for text in (
            "{}",
            "[]",
            '{"extraKnownMarketplaces": null}',
            '{"extraKnownMarketplaces": {"daneel": {"source": {"source": "git", "repo": "x", "ref": "y"}}}}',
            '{"extraKnownMarketplaces": {"daneel": {"source": {"source": "github", "repo": "x", "ref": 3}}}}',
        ):
            with self.assertRaises(flow_pin.Refused, msg=text):
                flow_pin.move_ref(text, "v1")

    def test_a_ref_written_twice_is_refused(self):
        twice = SETTINGS.replace('"permissions": {', '"elsewhere": { "ref": "app--v0.28.0" },\n  "permissions": {')
        with self.assertRaises(flow_pin.Refused):
            flow_pin.move_ref(twice, "v1")

    def test_a_pin_written_another_way_is_refused(self):
        with self.assertRaises(flow_pin.Refused):
            flow_pin.move_ref(SETTINGS.replace('"ref": "app', '"ref":"app'), "v1")

    def test_only_enabled_plugins_of_the_marketplace(self):
        self.assertEqual(flow_pin.plugins_of(json.loads(SETTINGS)), ["flow@daneel"])
        self.assertEqual(flow_pin.plugins_of({"enabledPlugins": ["flow@daneel"]}), [])


class NewerSections(unittest.TestCase):
    def test_sections_newer_than_the_version_whole(self):
        sections = flow_pin.newer_sections(CHANGELOG, "0.8.1")
        self.assertTrue(sections.startswith("## flow 0.10.0"))
        self.assertTrue(sections.endswith("- Nine. To take it: nothing."))
        self.assertNotIn("Eight", sections)

    def test_versions_compare_as_numbers(self):
        self.assertIn("Ten", flow_pin.newer_sections(CHANGELOG, "0.9.0"))
        self.assertNotIn("Nine", flow_pin.newer_sections(CHANGELOG, "0.9.0"))

    def test_nothing_newer(self):
        self.assertEqual(flow_pin.newer_sections(CHANGELOG, "0.10.0"), "")


class Main(unittest.TestCase):
    """The whole run, in a folder of its own, with commands that are recorded and not run."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name) / "project"
        self.home = Path(folder.name) / "home"
        self.path = self.root / ".claude" / "settings.json"
        self.path.parent.mkdir(parents=True)
        self.path.write_bytes(SETTINGS.encode())
        self.commands = []
        self.failing = ""  # a command holding this text exits 1
        self.installs = True  # `claude plugin update` installs what the marketplace gives
        self.records = {}
        self.declare_at = "0.10.0"  # the version the tag asked for gives each plugin
        self.declare("0.8.1")
        self.install("flow@daneel", "0.8.1")

    def declare(self, version):
        """The machine's copy of the marketplace, at a tag whose plugins are at a version."""
        folder = self.home / ".claude" / "plugins" / "marketplaces" / "daneel"
        listed = [{"name": name, "source": f"./plugins/{name}"} for name in ("flow", "app")]
        for name in ("flow", "app"):
            plugin = folder / "plugins" / name / ".claude-plugin"
            plugin.mkdir(parents=True, exist_ok=True)
            (plugin / "plugin.json").write_text(json.dumps({"name": name, "version": version}), encoding="utf-8")
        (folder / ".claude-plugin").mkdir(exist_ok=True)
        (folder / ".claude-plugin" / "marketplace.json").write_text(json.dumps({"plugins": listed}), encoding="utf-8")
        self.served = version

    def install(self, plugin, version, changelog=CHANGELOG):
        """What Claude Code records once a plugin is installed at a version."""
        folder = self.home / "cache" / plugin / version
        folder.mkdir(parents=True, exist_ok=True)
        if changelog:
            (folder / "CHANGELOG.md").write_text(changelog, encoding="utf-8")
        self.records[plugin] = [
            {"projectPath": "/another/project", "version": "0.1.0", "installPath": "/nowhere"},
            {"projectPath": str(self.root), "version": version, "installPath": str(folder)},
        ]
        record = self.home / ".claude" / "plugins" / "installed_plugins.json"
        record.write_text(json.dumps({"plugins": self.records}), encoding="utf-8")

    def run_command(self, command, cwd, quiet):
        line = " ".join(command)
        self.commands.append(line)
        if self.failing and self.failing in line:
            return False
        if "marketplace add" in line:
            self.declare(self.declare_at)
        if command[:2] == ["claude", "plugin"] and command[2] in ("update", "install"):
            if (command[2] == "update") != (command[3] in self.records):
                return False  # as Claude Code: no update without a record, no install over one
            if self.installs:
                self.install(command[3], self.served)
        return True

    def main(self, *argv):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = flow_pin.main(list(argv), self.root, self.home / ".claude", self.run_command)
        return code, out.getvalue()

    def test_the_records_are_read_where_claude_code_keeps_them(self):
        with unittest.mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": "/elsewhere/claude"}):
            self.assertEqual(flow_pin.config_folder(), Path("/elsewhere/claude"))
        with unittest.mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": ""}):
            self.assertEqual(flow_pin.config_folder(), Path.home() / ".claude")

    def test_moves_the_pin_then_installs_in_order(self):
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.path.read_text(encoding="utf-8"), SETTINGS.replace("app--v0.28.0", "flow--v0.17.0"))
        self.assertEqual(
            self.commands,
            [
                "git ls-remote --exit-code https://github.com/owner/daneel.git refs/tags/flow--v0.17.0",
                "claude plugin marketplace add owner/daneel#flow--v0.17.0 --scope project",
                "claude plugin update flow@daneel --scope project",
            ],
        )

    def test_prints_what_the_changelog_asks_since_the_old_version(self):
        _, out = self.main("flow--v0.17.0")
        self.assertIn("flow@daneel 0.8.1 -> 0.10.0", out)
        self.assertIn("To take it: delete the form.", out)
        self.assertIn("- Nine. To take it: nothing.", out)
        self.assertNotIn("Eight", out)

    def test_a_tag_the_repository_does_not_hold_changes_nothing(self):
        self.failing = "ls-remote"
        code, out = self.main("flow--v9.9.9")
        self.assertEqual(code, 1)
        self.assertIn("nothing is changed", out)
        self.assertEqual(self.path.read_text(encoding="utf-8"), SETTINGS)
        self.assertEqual(len(self.commands), 1)

    def test_an_install_that_moves_nothing_fails(self):
        self.installs = False
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("flow@daneel 0.8.1 -> 0.8.1", out)
        self.assertIn("is not at the version the tag gives it (0.10.0)", out)
        self.assertNotIn("restart the session", out)

    def test_a_marketplace_that_gives_no_version_fails(self):
        self.declare = lambda version: None
        marketplace = self.home / ".claude" / "plugins" / "marketplaces" / "daneel" / ".claude-plugin" / "marketplace.json"
        marketplace.unlink()
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("(none read)", out)

    def test_a_failed_install_says_the_pin_is_written(self):
        self.failing = "marketplace add"
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("failed, after the pin was written", out)
        self.assertEqual(len(self.commands), 2)

    def test_a_failed_install_that_wrote_the_settings_file_says_both(self):
        run_command = self.run_command

        def writing_then_failing(command, cwd, quiet):
            if "marketplace add" in " ".join(command):
                self.path.write_text("{}", encoding="utf-8")
                return False
            return run_command(command, cwd, quiet)

        self.run_command = writing_then_failing
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("is not what this script wrote", out)
        self.assertIn("failed, after the pin was written", out)

    def test_a_settings_file_gone_after_the_install_fails(self):
        run_command = self.run_command

        def removing(command, cwd, quiet):
            if "marketplace add" in " ".join(command):
                self.path.unlink()
            return run_command(command, cwd, quiet)

        self.run_command = removing
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("is not what this script wrote", out)

    def test_a_settings_file_that_cannot_be_written_is_said(self):
        self.path.chmod(0o444)
        self.addCleanup(self.path.chmod, 0o644)
        if os.access(self.path, os.W_OK):
            self.skipTest("this user writes a read-only file")
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("flow-pin: ", out)
        self.assertEqual(len(self.commands), 1)

    def test_a_plugin_this_project_has_no_record_of_is_installed(self):
        self.records = {}
        (self.home / ".claude" / "plugins" / "installed_plugins.json").unlink()
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.commands[-1], "claude plugin install flow@daneel --scope project")
        self.assertIn("flow@daneel not installed -> 0.10.0", out)

    def test_a_changelog_with_nothing_newer_is_said(self):
        self.install("flow@daneel", "0.10.0")
        self.declare_at = "0.9.0"
        code, out = self.main("flow--v0.9.0")
        self.assertEqual(code, 0, out)
        self.assertIn("flow@daneel 0.10.0 -> 0.9.0", out)
        self.assertIn("holds no section newer than 0.10.0", out)

    def test_a_later_plugin_that_fails_still_shows_what_the_first_one_asks(self):
        self.path.write_text(SETTINGS.replace('"app@daneel": false', '"app@daneel": true'), encoding="utf-8")
        self.install("app@daneel", "0.8.1")
        self.failing = "update app@daneel"
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("To take it: delete the form.", out)
        self.assertIn("app@daneel 0.8.1 -> 0.8.1", out)
        self.assertIn("`claude plugin update app@daneel --scope project` failed", out)

    def test_the_same_tag_installs_again(self):
        code, out = self.main("app--v0.28.0")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.path.read_text(encoding="utf-8"), SETTINGS)
        self.assertEqual(len(self.commands), 3)

    def test_a_plugin_not_installed_after_the_run_fails(self):
        self.records = {}
        self.installs = False
        (self.home / ".claude" / "plugins" / "installed_plugins.json").unlink()
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("flow@daneel not installed -> not installed", out)

    def test_line_endings_stay_as_they_were(self):
        crlf = SETTINGS.replace("\n", "\r\n").encode()
        self.path.write_bytes(crlf)
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.path.read_bytes(), crlf.replace(b"app--v0.28.0", b"flow--v0.17.0"))

    def test_an_install_that_writes_the_settings_file_fails(self):
        run_command = self.run_command

        def writing(command, cwd, quiet):
            if "marketplace add" in " ".join(command):
                self.path.write_text(self.path.read_text(encoding="utf-8").replace("}\n", ', "added": 1}\n'), encoding="utf-8")
            return run_command(command, cwd, quiet)

        self.run_command = writing
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 1)
        self.assertIn("is not what this script wrote", out)

    def test_a_version_that_is_no_number_shows_no_changelog_and_says_so(self):
        self.install("flow@daneel", "unknown")
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 0, out)
        self.assertIn("no changelog to read since `unknown`", out)

    def test_a_missing_changelog_is_said(self):
        self.install = lambda plugin, version: Main.install(self, plugin, version, changelog="")
        code, out = self.main("flow--v0.17.0")
        self.assertEqual(code, 0, out)
        self.assertIn("no changelog to read since `0.8.1`", out)

    def test_an_option_is_not_a_tag(self):
        for argv in ((), ("--upload-pack=x",), ("a b",), ("one", "two")):
            code, _ = self.main(*argv)
            self.assertEqual(code, 1, argv)
        self.assertEqual(self.commands, [])

    def test_a_settings_file_without_the_pin_is_refused(self):
        for text in ("{}", "[]", "not json"):
            self.path.write_text(text, encoding="utf-8")
            code, out = self.main("v1")
            self.assertEqual(code, 1, text)
            self.assertIn("flow-pin:", out)
        self.assertEqual(self.commands, [])

    def test_no_enabled_plugin_is_refused(self):
        self.path.write_text(SETTINGS.replace('"flow@daneel": true', '"flow@daneel": false'), encoding="utf-8")
        code, out = self.main("v1")
        self.assertEqual(code, 1)
        self.assertIn("enables no plugin", out)
        self.assertEqual(self.commands, [])


class RunCommand(unittest.TestCase):
    def test_true_on_exit_zero_false_otherwise(self):
        self.assertTrue(flow_pin.run(["python3", "-c", "print('hidden')"], ROOT, True))
        self.assertFalse(flow_pin.run(["python3", "-c", "raise SystemExit(3)"], ROOT, True))

    def test_a_missing_program_is_a_failure(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertFalse(flow_pin.run(["no-such-program-flow-pin"], ROOT, True))
        self.assertIn("no-such-program-flow-pin", out.getvalue())


if __name__ == "__main__":
    unittest.main()
