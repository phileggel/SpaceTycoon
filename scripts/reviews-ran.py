#!/usr/bin/env python3
"""Refuse a branch's first push while a reviewer its changes owe has no report (#148).

    reviews-ran.py <local ref> <local commit>

`pre-push` runs it for each branch the remote does not hold yet. The lanes are those of
docs/loop.md § 4, by the paths the branch changes since `origin/main`. A lane has run
when the `.review/` of this worktree holds a report of it written after the branch was
created: its oldest reflog entry or, with none left, its first commit's author date.

Exit 0 when every lane owed has run, or none is owed; 1 otherwise, each missing lane
named. It proves that a review ran, not that its findings were handled.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

BASE = "origin/main"
BACKEND, FRONTEND, ARCH = "reviewer-backend", "reviewer-frontend", "reviewer-arch"
INFRA, SECURITY, E2E = "reviewer-infra", "reviewer-security", "reviewer-e2e"

# The table of docs/loop.md § 4. A path owes the lanes of every line it matches.
LANES = [
    (r".*\.rs", (BACKEND, ARCH)),
    (r"src/.*\.tsx?", (FRONTEND, ARCH)),
    (r"(.*/)?api\.rs|(.*/)?capabilities/.*|(.*/)?specta_builder\.rs", (SECURITY,)),
    (r"e2e/.*\.test\.ts", (E2E,)),
    (
        r"\.github/.*\.ya?ml|\.githooks/[^.]*|scripts/.*|justfile"
        r"|(.*/)?(Cargo\.toml|package\.json|tauri\.conf\.json|rust-toolchain\.toml)"
        r"|\.claude/(agents|skills)/.*|\.claude/[^/]*\.json",
        (INFRA,),
    ),
]


def lanes_for(paths: list[str]) -> set[str]:
    """The reviewer lanes the changed paths owe."""
    return {lane for path in paths for pattern, owed in LANES if re.fullmatch(pattern, path) for lane in owed}


def git(root: Path, *args: str) -> str | None:
    """What git prints, or None when it fails."""
    out = subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, check=False)
    return out.stdout if out.returncode == 0 else None


def branch_of(root: Path, ref: str, commit: str) -> str:
    """The branch a push names, or "": `git push origin HEAD` gives `HEAD`, or a bare commit."""
    if ref.startswith("refs/heads/"):
        return ref
    current = (git(root, "symbolic-ref", "-q", "HEAD") or "").strip()
    here = (git(root, "for-each-ref", "--points-at", commit, "--format=%(refname)", "refs/heads/") or "").split()
    return current if current in here else next(iter(here), "")


def branch_start(root: Path, ref: str, commit: str) -> int:
    """When the branch was created: its oldest reflog entry, else its first commit."""
    reflog = git(root, "reflog", "show", "--date=unix", "--format=%gd", ref, "--") if ref else None
    entries = re.findall(r"@\{(\d+)\}", reflog or "")
    if entries:
        return int(entries[-1])
    own = (git(root, "log", "--reverse", "--format=%at", f"{BASE}..{commit}") or "").split()
    return int(own[0]) if own else 0


def has_run(root: Path, lane: str, since: int) -> bool:
    """True when a report of the lane, not empty, was written since."""
    found = (root / ".review").glob(f"{lane}-*.md")
    return any(file.stat().st_size and file.stat().st_mtime >= since for file in found)


def main(argv: list[str], root: Path | None = None) -> int:
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 1
    commit = argv[1]
    root = root or Path(__file__).resolve().parents[1]
    ref = branch_of(root, argv[0], commit)
    changed = git(root, "diff", "--name-only", "--no-renames", "-z", f"{BASE}...{commit}")
    if changed is None:
        print(f"reviews-ran: cannot read {BASE}...{commit}; fetch origin, then push again")
        return 1
    since = branch_start(root, ref, commit)
    missing = [lane for lane in sorted(lanes_for(changed.split("\0"))) if not has_run(root, lane, since)]
    if not missing:
        return 0
    print(f"reviews-ran: {ref.removeprefix('refs/heads/') or commit} changes code these reviewers have not read:")
    for lane in missing:
        print(f"   {lane}: no report in {root}/.review/ since the branch was created")
    print("Run them, put their fixes in the commit, then push (docs/loop.md § 4).")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
