#!/usr/bin/env python3
"""Move the pin of daneel's plugins to another tag, and install them at it.

    flow-pin.py <tag>

The pin is `extraKnownMarketplaces.daneel.source.ref` in `.claude/settings.json`. The
script checks that the marketplace's repository holds the tag, writes it in place of the
old one, points the machine's entry of the marketplace at it and updates each plugin of
the marketplace the project enables (installs it, where this project has none): the
order daneel's README gives. It then prints,
whole, each section of a plugin's changelog newer than the version it replaced: what the
project must act on. Run again at the same tag, it writes nothing and installs again.

It changes that one value and no other byte of the settings file, and commits nothing:
the change lands through a pull request. Exit 0 when every plugin is installed at the
version the tag gives it and the settings file holds nothing else new; 1 otherwise,
with what failed.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

MARKETPLACE = "daneel"
SETTINGS = Path(".claude") / "settings.json"
# A tag's name, never an option: it is handed to git and to claude.
TAG = re.compile(r"[A-Za-z0-9][A-Za-z0-9._/-]*")
VERSION = re.compile(r"\d+(?:\.\d+)*")
# A changelog section opens with its plugin and its version: `## flow 0.17.0 — 2026-12-26`.
SECTION = re.compile(rf"^## \S+ ({VERSION.pattern})\b.*$", re.MULTILINE)

Run = Callable[[list[str], Path, bool], bool]


class Refused(Exception):
    """The settings file is not one this script can move the pin of."""


def dig(value: object, *keys: str) -> object:
    """The value under the keys; {} where a level is missing or is no object."""
    for key in keys:
        value = value.get(key, {}) if isinstance(value, dict) else {}
    return value


def pin_of(settings: object) -> dict:
    """The marketplace's source, with its `repo` and its `ref`."""
    source = dig(settings, "extraKnownMarketplaces", MARKETPLACE, "source")
    named = isinstance(source, dict) and all(isinstance(source.get(key), str) and source[key] for key in ("repo", "ref"))
    if not named or source.get("source") != "github":
        raise Refused(f"{SETTINGS} pins no GitHub marketplace `{MARKETPLACE}` by a ref")
    return source


def plugins_of(settings: object) -> list[str]:
    """The plugins of the marketplace the project enables."""
    enabled = dig(settings, "enabledPlugins")
    names = enabled.items() if isinstance(enabled, dict) else []
    return [name for name, on in names if on is True and name.endswith(f"@{MARKETPLACE}")]


def move_ref(text: str, tag: str) -> str:
    """The settings file with the pin at `tag`, every other byte as it was."""
    settings = json.loads(text)
    source = pin_of(settings)
    line = f'"ref": {json.dumps(source["ref"])}'
    moved = text.replace(line, f'"ref": {json.dumps(tag)}')
    source["ref"] = tag
    if text.count(line) != 1 or json.loads(moved) != settings:
        raise Refused(f"{SETTINGS} does not hold `{line}` once, as the pin alone")
    return moved


def read_json(path: Path) -> object:
    """What a JSON file holds; {} when it cannot be read."""
    try:
        return json.loads(path.read_bytes().decode("utf-8"))
    except (OSError, ValueError):
        return {}


def installed(config: Path, root: Path) -> dict[str, tuple[str, str]]:
    """Each plugin installed for this project: its version and its folder."""
    plugins = dig(read_json(config / "plugins" / "installed_plugins.json"), "plugins")
    return {
        name: (str(entry.get("version", "")), str(entry.get("installPath", "")))
        for name, entries in (plugins.items() if isinstance(plugins, dict) else [])
        for entry in (entries if isinstance(entries, list) else [])
        if isinstance(entry, dict) and entry.get("projectPath") == str(root)
    }


def declared(config: Path, plugin: str) -> str:
    """The version the machine's copy of the marketplace gives a plugin; "" when it says none."""
    folder = config / "plugins" / "marketplaces" / MARKETPLACE
    name = plugin.removesuffix(f"@{MARKETPLACE}")
    listed = dig(read_json(folder / ".claude-plugin" / "marketplace.json"), "plugins")
    for entry in listed if isinstance(listed, list) else []:
        if isinstance(entry, dict) and entry.get("name") == name and isinstance(entry.get("source"), str):
            version = dig(read_json(folder / entry["source"] / ".claude-plugin" / "plugin.json"), "version")
            return version if isinstance(version, str) else ""
    return ""


def version_key(version: str) -> tuple[int, ...]:
    """A version as numbers, so that 0.10.0 is newer than 0.9.0."""
    return tuple(int(part) for part in version.split("."))


def newer_sections(changelog: str, since: str) -> str:
    """The sections of a changelog whose version is newer than `since`, whole."""
    opens = [(match.start(), match.group(1)) for match in SECTION.finditer(changelog)]
    ends = [start for start, _ in opens[1:]] + [len(changelog)]
    kept = [changelog[start:end] for (start, version), end in zip(opens, ends) if version_key(version) > version_key(since)]
    return "".join(kept).rstrip()


def run(command: list[str], cwd: Path, quiet: bool) -> bool:
    """True when the command ran and exited 0."""
    try:
        out = subprocess.run(command, cwd=cwd, check=False, stdout=subprocess.DEVNULL if quiet else None)
    except OSError as error:
        print(f"flow-pin: {command[0]}: {error}")
        return False
    return out.returncode == 0


def changes(plugin: str, old: str, folder: str) -> str:
    """What a plugin's changelog holds since the version replaced, or why it is not shown."""
    changelog = Path(folder) / "CHANGELOG.md"
    if not VERSION.fullmatch(old) or not changelog.is_file():
        return f"flow-pin: {plugin}: no changelog to read since `{old}` in {folder}: read its repository\n"
    sections = newer_sections(changelog.read_bytes().decode("utf-8", "replace"), old)
    if not sections:
        return f"flow-pin: {plugin}: {changelog} holds no section newer than {old}\n"
    return f"\n--- {plugin}: its changelog since {old} ---\n\n{sections}\n"


def report(plugin: str, before: dict, after: dict, wanted: str) -> bool:
    """Says what a plugin moved from and to, and what its changelog asks. True when it is at the tag's version."""
    old = before.get(plugin, ("", ""))[0]
    new, folder = after.get(plugin, ("", ""))
    print(f"flow-pin: {plugin} {old or 'not installed'} -> {new or 'not installed'}")
    if old and new and new != old:
        print(changes(plugin, old, folder), end="")
    if new and new == wanted:
        return True
    print(f"flow-pin: {plugin} is not at the version the tag gives it ({wanted or 'none read'})")
    return False


def config_folder() -> Path:
    """Where Claude Code keeps its records on this machine."""
    return Path(os.environ.get("CLAUDE_CONFIG_DIR") or Path.home() / ".claude")


def current(path: Path) -> bytes | None:
    """The bytes of a file; None when it cannot be read."""
    try:
        return path.read_bytes()
    except OSError:
        return None


def main(argv: list[str], root: Path | None = None, config: Path | None = None, run: Run = run) -> int:
    if len(argv) != 1 or not TAG.fullmatch(argv[0]):
        print(__doc__, file=sys.stderr)
        return 1
    tag = argv[0]
    root = root or Path(__file__).resolve().parents[1]
    config = config or config_folder()
    path = root / SETTINGS
    try:
        text = path.read_bytes().decode("utf-8")
        settings = json.loads(text)
        repo = pin_of(settings)["repo"]
        moved = move_ref(text, tag)
    except (OSError, ValueError, Refused) as error:
        print(f"flow-pin: {error}")
        return 1
    plugins = plugins_of(settings)
    if not plugins:
        print(f"flow-pin: {SETTINGS} enables no plugin of `{MARKETPLACE}`")
        return 1
    if not run(["git", "ls-remote", "--exit-code", f"https://github.com/{repo}.git", f"refs/tags/{tag}"], root, True):
        print(f"flow-pin: {repo} holds no tag `{tag}`, or cannot be read; nothing is changed")
        return 1
    before = installed(config, root)
    try:
        if moved != text:
            path.write_bytes(moved.encode("utf-8"))
    except OSError as error:
        print(f"flow-pin: {error}")
        return 1
    steps = [["claude", "plugin", "marketplace", "add", f"{repo}#{tag}", "--scope", "project"]]
    # `update` refuses a plugin this project has no record of: that one is installed.
    steps += [["claude", "plugin", "update" if plugin in before else "install", plugin, "--scope", "project"] for plugin in plugins]
    failed = next((step for step in steps if not run(step, root, False)), None)
    after = installed(config, root)
    done = all([report(plugin, before, after, declared(config, plugin)) for plugin in plugins])
    if current(path) != moved.encode("utf-8"):
        print(f"flow-pin: {SETTINGS} is not what this script wrote: read `git diff` before anything lands")
        done = False
    if failed:
        print(f"flow-pin: `{' '.join(failed)}` failed, after the pin was written: repair, then run this again")
        done = False
    if done:
        print(f"flow-pin: restart the session to load it; {SETTINGS} lands through a pull request.")
    return 0 if done else 1

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
