#!/usr/bin/env python3
"""Run Godot on the project in godot/, at the one version this repository uses.

    godot.py fetch          download Godot into tools/ when it is not there
    godot.py run [ARG...]   open the game (`just dev-godot`); ARGs go to Godot
    godot.py types          load every script: a missing type is an error (`just check`)
    godot.py test           the same, then the tests of godot/tests/ (`just test-godot`)
    godot.py package        export the game for Linux into build/godot/ (`just package-godot`)
    godot.py start          start that package without a window, to its first screen

Godot is fetched once, checked against the checksum below, on first use by any command;
its export templates, likewise, by `package`. `run`, `types` and `test` first build the
bridge (`crates/godot-bridge/`) they load, `package` its release build.

Exit 0 when all went well, 1 when a script, a test or the game failed or Godot did not
end, 2 when Godot could not be fetched or cannot run on this machine (Linux on x86_64
only, as godot/spacetycoon.gdextension). `types` and `test` save in a folder of their own, never in the
player's.
"""

from __future__ import annotations

import hashlib
import os
import platform
import shutil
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
TEMPLATES = f"Godot_v{VERSION}_export_templates.tpz"
TEMPLATES_URL = f"https://github.com/godotengine/godot/releases/download/{VERSION}/{TEMPLATES}"
TEMPLATES_SHA512 = (
    "1a9f118018565249d83751c9278940b08c1c00bf5c02951a55741a122cefed49"
    "7fe7178832ec3818b3887f7adab03b0e4f07b0526080325292d2a08679f7e307"
)
# The members of the templates the Linux package needs, of the 1.3 GB of every platform.
LINUX_TEMPLATES = ("version.txt", "linux_release.x86_64", "linux_debug.x86_64")
PACKAGE = ROOT / "build" / "godot" / "SpaceTycoon.x86_64"
# What the game prints once its first screen shows a world (godot/main.gd).
FIRST_SCREEN = "the first screen shows the world"
# What Godot prints when something broke while it still exits 0.
BROKEN = ("SCRIPT ERROR:", "ERROR:", "FAILED:", "WARNING: ObjectDB")


class CannotRun(Exception):
    """Godot cannot run here, or did not end; the message says why."""


class CannotFetch(CannotRun):
    """Godot is not there and cannot be; the message says why."""


def download(url: str, sha512: str, into: Path) -> Path:
    """The archive at `url` in the folder `into`, refused unless its checksum matches."""
    archive = into / "archive.zip"
    digest = hashlib.sha512()
    try:
        with urllib.request.urlopen(url, timeout=60) as answer, archive.open("wb") as kept:
            while chunk := answer.read(1 << 20):
                digest.update(chunk)
                kept.write(chunk)
    except (urllib.error.URLError, TimeoutError) as error:
        raise CannotFetch(f"{url}: {error}") from error
    if digest.hexdigest() != sha512:
        raise CannotFetch(f"{url}: checksum {digest.hexdigest()}, expected {sha512}")
    return archive


def fetch(tools: Path, url: str = URL, sha512: str = SHA512) -> Path:
    """Godot's binary under `tools`, downloaded and checked when it is not there."""
    binary = tools / f"godot-{VERSION}" / ARCHIVE
    if binary.exists():
        return binary
    print(f"fetching Godot {VERSION} (about 70 MB, once)...", flush=True)
    binary.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=binary.parent) as folder:
        archive = download(url, sha512, Path(folder))
        with zipfile.ZipFile(archive) as content:
            unpacked = Path(content.extract(ARCHIVE, folder))
        unpacked.chmod(0o755)
        # Last, and whole: an interrupted fetch leaves no binary to trust.
        unpacked.replace(binary)
    return binary


def fetch_templates(
    tools: Path, url: str = TEMPLATES_URL, sha512: str = TEMPLATES_SHA512
) -> Path:
    """The folder Godot's data lives in, holding the Linux export templates, fetched and
    checked when they are not there. Godot finds them there by `XDG_DATA_HOME`."""
    data = tools / f"godot-{VERSION}" / "data"
    kept = data / "godot" / "export_templates" / VERSION.replace("-", ".")
    if all((kept / name).exists() for name in LINUX_TEMPLATES):
        return data
    print(f"fetching the export templates of Godot {VERSION} (about 1.3 GB, once)...")
    kept.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=kept.parent) as folder:
        archive = download(url, sha512, Path(folder))
        unpacked = Path(folder) / "templates"
        try:
            with zipfile.ZipFile(archive) as content:
                for name in LINUX_TEMPLATES:
                    content.extract(f"templates/{name}", folder)
        except (zipfile.BadZipFile, KeyError) as error:
            raise CannotFetch(f"{url}: {error}") from error
        for name in LINUX_TEMPLATES[1:]:
            (unpacked / name).chmod(0o755)
        if kept.exists():
            shutil.rmtree(kept)
        # Last, and whole, as the binary.
        unpacked.replace(kept)
    return data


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


def import_project(godot: Path, env: dict[str, str]) -> tuple[int, str]:
    """Import the project's files. On a fresh checkout Godot loads the project font
    before importing it and aborts: the first import has done the rest, the second
    one is the one that counts."""
    code, output = headless(godot, ["--import"], env)
    if code != 0:
        code, output = headless(godot, ["--import"], env)
    return code, output


def check(godot: Path, with_tests: bool) -> int:
    """Import the project, then load its scripts and, if asked, run its tests."""
    with tempfile.TemporaryDirectory() as home:
        env = {**os.environ, "XDG_DATA_HOME": home}
        # The import also registers the bridge's classes, which the scripts name. Its
        # complaints do not count: a script that does not load is reported again by
        # the run.
        code, output = import_project(godot, env)
        if code == 0:
            asked = [] if with_tests else ["--", "types"]
            code, output = headless(godot, ["--script", "res://tests/run.gd", *asked], env)
        print(output, end="", flush=True)
        return 1 if code != 0 or broken_lines(output) else 0


def package(godot: Path, data: Path) -> int:
    """Export the game for Linux, with the bridge's release build beside it."""
    build = ["cargo", "build", "--quiet", "--locked", "--release", "-p", "spacetycoon-godot"]
    if subprocess.run(build, cwd=ROOT / "src-tauri", check=False).returncode != 0:
        return 1
    if PACKAGE.parent.exists():
        shutil.rmtree(PACKAGE.parent)
    PACKAGE.parent.mkdir(parents=True)
    env = {**os.environ, "XDG_DATA_HOME": str(data)}
    # Unlike the checks', this import counts: what it could not import, nothing ships.
    code, output = import_project(godot, env)
    if code == 0:
        code, exported = headless(godot, ["--export-release", "Linux", str(PACKAGE)], env)
        output += exported
    print(output, end="", flush=True)
    if code != 0 or broken_lines(output) or not PACKAGE.exists():
        return 1
    for made in sorted(PACKAGE.parent.iterdir()):
        print(f"{made.relative_to(ROOT)}  {made.stat().st_size // 1024} KiB")
    return 0


def start(game: Path = PACKAGE) -> int:
    """Start the package without a window, for long enough to show its first screen."""
    if not game.exists():
        print(f"godot: no package at {game}: `godot.py package` first", file=sys.stderr)
        return 1
    with tempfile.TemporaryDirectory() as home:
        env = {**os.environ, "XDG_DATA_HOME": home}
        try:
            done = subprocess.run(
                [str(game), "--headless", "--quit-after", "120"],
                env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                timeout=120, check=False,
            )  # fmt: skip
        except subprocess.TimeoutExpired:
            print("FAILED: the game did not end", file=sys.stderr)
            return 1
    print(done.stdout, end="", flush=True)
    if done.returncode != 0 or broken_lines(done.stdout):
        return 1
    if FIRST_SCREEN not in done.stdout:
        print(f"FAILED: the game never said \"{FIRST_SCREEN}\"", file=sys.stderr)
        return 1
    return 0


def main(argv: list[str]) -> int:
    command, rest = (argv[0], argv[1:]) if argv else ("", [])
    commands = ("fetch", "run", "types", "test", "package", "start")
    if command not in commands or (rest and command != "run"):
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
    if command == "start":
        return start()
    if command == "package":
        try:
            data = fetch_templates(ROOT / "tools")
        except CannotRun as error:
            print(f"godot: {error}", file=sys.stderr)
            return 2
        return package(godot, data)
    build = ["cargo", "build", "--quiet", "--locked", "-p", "spacetycoon-godot"]
    if subprocess.run(build, cwd=ROOT / "src-tauri", check=False).returncode != 0:
        return 1
    if command == "run":
        opened = [str(godot), "--path", str(ROOT / "godot"), *rest]
        return min(subprocess.run(opened, check=False).returncode, 1)
    return check(godot, with_tests=command == "test")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
