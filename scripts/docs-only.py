#!/usr/bin/env python3
"""Say whether a range of commits changes documents only.

    docs-only.py <base> <head>

Exit 0 when `base...head` changes at least one file and every one of them is
Markdown; exit 1 otherwise. Anything that cannot be told — a base that is
empty, all zeros or unknown to this clone, a range with no change — counts as
code, so the caller runs its full checks.
"""

from __future__ import annotations

import subprocess
import sys


def is_docs_only(paths: list[str]) -> bool:
    """True when there is a change and every changed path is a Markdown file."""
    return bool(paths) and all(path.endswith(".md") for path in paths)


def changed_paths(base: str, head: str) -> list[str] | None:
    """The paths `base...head` changes, or None when the range cannot be read."""
    if not base.strip("0"):
        return None
    # --no-renames: a code file renamed to a Markdown name lists its old path too.
    diff = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", "-z", f"{base}...{head}"],
        capture_output=True,
        text=True,
        check=False,
    )
    if diff.returncode != 0:
        return None
    return [path for path in diff.stdout.split("\0") if path]


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 1
    paths = changed_paths(*argv)
    if paths is None:
        print(f"docs-only: cannot read {argv[0]}...{argv[1]} — treated as code")
        return 1
    if is_docs_only(paths):
        print(f"docs-only: {len(paths)} Markdown file(s), nothing else")
        return 0
    print("docs-only: no — the range changes code")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
