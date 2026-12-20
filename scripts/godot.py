#!/usr/bin/env python3
"""Run Godot on the project in godot/, at the one version this repository uses.

    godot.py fetch          download Godot into tools/ when it is not there
    godot.py run [ARG...]   open the game (`just dev-godot`); ARGs go to Godot
    godot.py types          load every script: a missing type is an error (`just check`)
    godot.py test           the same, then the tests of godot/tests/ (`just test-godot`)

Godot is fetched once, checked against the checksum below, on first use by any command.
Every command but `fetch` first builds the bridge (`crates/godot-bridge/`) it loads.

Exit 0 when all went well, 1 when a script, a test or the game failed or Godot did not
end, 2 when Godot could not be fetched or cannot run on this machine (Linux on x86_64
only, as godot/spacetycoon.gdextension). `types` and `test` save in a folder of their own, never in the
player's.
"""

from __future__ import annotations

import hashlib
import os
import platform
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION = "4.8-stable"
ARCHIVE = f"Godot_v{VERSION}_linux.x86_64"
URL = f"https://github.com/godotengine/godot/releases/download/{VERSION}/{ARCHIVE}.zip"
# From SHA512-SUMS.txt of the same release; a new version changes both lines.
SHA512 = (
    "3b56f9fe8f0ea24c9af9ed820d6f7897664aef4aa0fba5fa8cfc2ed6022782bb"
    "a1a7a1ca69b940e680b0e942b3e154c651db1609c9eb9c96f31f2fad8352193b"
)
# What Godot prints when something broke while it still exits 0.
BROKEN = ("SCRIPT ERROR:", "ERROR:", "FAILED:", "WARNING: ObjectDB")


class CannotRun(Exception):
    """Godot cannot run here, or did not end; the message says why."""


class CannotFetch(CannotRun):
    """Godot is not there and cannot be; the message says why."""


def fetch(tools: Path, url: str = URL, sha512: str = SHA512) -> Path:
    """Godot's binary under `tools`, downloaded and checked when it is not there."""
    binary = tools / f"godot-{VERSION}" / ARCHIVE
    if binary.exists():
        return binary
    print(f"fetching Godot {VERSION} (about 70 MB, once)...", flush=True)
    binary.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=binary.parent) as folder:
        archive = Path(folder) / "godot.zip"
        try:
            with urllib.request.urlopen(url, timeout=60) as answer:
                archive.write_bytes(answer.read())
        except (urllib.error.URLError, TimeoutError) as error:
            raise CannotFetch(f"{url}: {error}") from error
        found = hashlib.sha512(archive.read_bytes()).hexdigest()
        if found != sha512:
            raise CannotFetch(f"{url}: checksum {found}, expected {sha512}")
        with zipfile.ZipFile(archive) as content:
            unpacked = Path(content.extract(ARCHIVE, folder))
        unpacked.chmod(0o755)
        # Last, and whole: an interrupted fetch leaves no binary to trust.
        unpacked.replace(binary)
    return binary


def broken_lines(output: str) -> list[str]:
    """The lines that say something broke."""
    return [line for line in output.splitlines() if line.lstrip().startswith(BROKEN)]


def headless(godot: Path, args: list[str], env: dict[str, str]) -> tuple[int, str]:
    """Run Godot without a window; its exit code and what it printed."""
    try:
        done = subprocess.run(
            [str(godot), "--headless", "--path", str(ROOT / "godot"), *args],
            env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
            timeout=300, check=False,
        )  # fmt: skip
    except subprocess.TimeoutExpired as late:
        output = late.stdout.decode() if isinstance(late.stdout, bytes) else late.stdout or ""
        return 1, f"{output}FAILED: Godot did not end within {late.timeout} s\n"
    return done.returncode, done.stdout


def check(godot: Path, with_tests: bool) -> int:
    """Import the project, then load its scripts and, if asked, run its tests."""
    with tempfile.TemporaryDirectory() as home:
        env = {**os.environ, "XDG_DATA_HOME": home}
        # The import also registers the bridge's classes, which the scripts name. Its
        # complaints do not count: a first one asks for files it has yet to import, and
        # a script that does not load is reported again by the run.
        code, output = headless(godot, ["--import"], env)
        if code == 0:
            asked = [] if with_tests else ["--", "types"]
            code, output = headless(godot, ["--script", "res://tests/run.gd", *asked], env)
        print(output, end="", flush=True)
        return 1 if code != 0 or broken_lines(output) else 0


def main(argv: list[str]) -> int:
    command, rest = (argv[0], argv[1:]) if argv else ("", [])
    if command not in ("fetch", "run", "types", "test") or (rest and command != "run"):
        print(__doc__, file=sys.stderr)
        return 2
    try:
        if (platform.system(), platform.machine()) != ("Linux", "x86_64"):
            raise CannotRun("the game is built for Linux on x86_64 only, for now")
        godot = fetch(ROOT / "tools")
    except CannotRun as error:
        print(f"godot: {error}", file=sys.stderr)
        return 2
    if command == "fetch":
        print(godot)
        return 0
    build = ["cargo", "build", "--quiet", "--locked", "-p", "spacetycoon-godot"]
    if subprocess.run(build, cwd=ROOT / "src-tauri", check=False).returncode != 0:
        return 1
    if command == "run":
        opened = [str(godot), "--path", str(ROOT / "godot"), *rest]
        return min(subprocess.run(opened, check=False).returncode, 1)
    return check(godot, with_tests=command == "test")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
