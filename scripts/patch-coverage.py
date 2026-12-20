#!/usr/bin/env python3
"""Say which changed lines of the branch no test reaches, before CI does.

    patch-coverage.py            (`just patch-coverage`)

Reads the commits of the branch (`origin/main...HEAD`) against the lcov reports of
`just coverage-fe` and `just coverage-be`, lists the changed lines not hit, and prints
the share that is hit beside the project's. As for Codecov, a line run by a test that
leaves one of its branches untaken is not hit. Only the report of a side the branch
changes is required; the project's figure is that of the reports there are.

Exit 0 when the branch covers at least the project's share, or changes no line a report
measures; 1 when it covers less, as `codecov/patch` would refuse; 2 when it cannot tell:
uncommitted code, or a report missing or older than the code it measures.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

# The report of each side, the recipe that writes it, and the code it measures.
SIDES = {
    "frontend": ("coverage/frontend/lcov.info", "just coverage-fe", ("src/",), (".ts", ".tsx")),
    "backend": ("coverage/backend/lcov.info", "just coverage-be", ("src-tauri/", "crates/"), (".rs",)),
}
# reviewer-infra FP: compared from the merge base, so a stale fetch changes nothing — see PR #134
BASE = "origin/main"

Lines = dict[str, set[int]]
Hits = dict[str, dict[int, int]]


class CannotTell(Exception):
    """The figure cannot be trusted; the message says what to do."""


def changed_lines(diff: str) -> Lines:
    """The line numbers each file gains, from a `git diff -U0`."""
    lines: Lines = {}
    path = None
    in_header = False
    for line in diff.splitlines():
        if line.startswith("diff --git "):
            path, in_header = None, True
        elif in_header and line.startswith("+++ b/"):
            path = line[len("+++ b/") :]
        elif hunk := re.match(r"@@ -\S+ \+(\d+)(?:,(\d+))? @@", line):
            in_header = False
            start, count = int(hunk[1]), int(hunk[2] or 1)
            if path and count:
                lines.setdefault(path, set()).update(range(start, start + count))
    return lines


def read_lcov(text: str, root: Path) -> Hits:
    """The hits of each measured line, by path from the root of the repository: none for
    a line with a branch no test takes."""
    hits: Hits = {}
    current: dict[int, int] = {}
    # The times each branch was taken, by file then by line, block and branch.
    taken: dict[str, dict[tuple[str, ...], int]] = {}
    branches: dict[tuple[str, ...], int] = {}
    for line in text.splitlines():
        if line.startswith("SF:"):
            path = Path(line[3:])
            if path.is_absolute() and path.is_relative_to(root):
                path = path.relative_to(root)
            current = hits.setdefault(path.as_posix(), {})
            branches = taken.setdefault(path.as_posix(), {})
        elif line.startswith("DA:"):
            number, count = line[3:].split(",")[:2]
            current[int(number)] = max(current.get(int(number), 0), int(count))
        elif line.startswith("BRDA:"):
            *branch, count = line[5:].split(",")
            times = 0 if count == "-" else int(count)
            branches[tuple(branch)] = max(branches.get(tuple(branch), 0), times)
    for path, in_file in taken.items():
        for (number, *_), times in in_file.items():
            if times == 0 and int(number) in hits[path]:
                hits[path][int(number)] = 0
    return hits


def share(hit: int, measured: int) -> float:
    return 100 * hit / measured


def missed_lines(changed: Lines, hits: Hits) -> tuple[Lines, int]:
    """The changed lines no test hits, and how many changed lines are measured."""
    missed: Lines = {}
    measured = 0
    for path, numbers in changed.items():
        counts = hits.get(path, {})
        seen = numbers & counts.keys()
        measured += len(seen)
        if not_hit := {number for number in seen if counts[number] == 0}:
            missed[path] = not_hit
    return missed, measured


def as_ranges(numbers: set[int]) -> str:
    """`{3, 4, 5, 9}` as `3-5, 9`."""
    ranges: list[list[int]] = []
    for number in sorted(numbers):
        if ranges and number == ranges[-1][1] + 1:
            ranges[-1][1] = number
        else:
            ranges.append([number, number])
    return ", ".join(str(a) if a == b else f"{a}-{b}" for a, b in ranges)


def git(root: Path, *args: str) -> str:
    # reviewer-infra FP: a missing git is not handled, this runs in a checkout — see PR #134
    done = subprocess.run(
        ["git", *args], cwd=root, capture_output=True, text=True, check=False
    )
    if done.returncode != 0:
        raise CannotTell(f"git {args[0]} failed: {done.stderr.strip()}")
    return done.stdout


def load_hits(root: Path, changed: Lines) -> Hits:
    """The reports there are; refuses when one the branch needs is missing or stale."""
    hits: Hits = {}
    for side, (report, recipe, folders, suffixes) in SIDES.items():
        file = root / report
        code = [p for p in changed if p.startswith(folders) and p.endswith(suffixes)]
        if not file.exists():
            if code:
                raise CannotTell(f"no {side} report: run `{recipe}`")
            continue
        written = file.stat().st_mtime
        if any((root / path).stat().st_mtime > written for path in code):
            raise CannotTell(
                f"the {side} report is older than the code (or than a rebase): run `{recipe}`"
            )
        hits.update(read_lcov(file.read_text(), root))
    return hits


def run(root: Path) -> int:
    folders = [folder for _, _, folders, _ in SIDES.values() for folder in folders]
    if git(root, "status", "--porcelain", "--", *folders).strip():
        raise CannotTell("uncommitted code: commit it first, only commits are read")
    # The prefixes are set here: a user's git settings can remove or rename them.
    diff = git(
        root, "diff", "-U0", "--no-color", "--no-ext-diff",
        "--src-prefix=a/", "--dst-prefix=b/", f"{BASE}...HEAD",
    )  # fmt: skip
    changed = changed_lines(diff)
    hits = load_hits(root, changed)
    missed, measured = missed_lines(changed, hits)
    if not measured:
        print("patch-coverage: the branch changes no line a report measures")
        return 0

    for path in sorted(missed):
        print(f"  not hit  {path}: {as_ranges(missed[path])}")
    patch = share(measured - sum(map(len, missed.values())), measured)
    counts = [count for lines in hits.values() for count in lines.values()]
    project = share(sum(count > 0 for count in counts), len(counts))
    verdict = "ok" if patch >= project else "below the project"
    print(
        f"patch-coverage: {patch:.1f} % of {measured} changed lines, "
        f"project {project:.1f} %: {verdict}"
    )
    return 0 if patch >= project else 1


def main() -> int:
    try:
        root = Path(git(Path.cwd(), "rev-parse", "--show-toplevel").strip())
        return run(root)
    except CannotTell as reason:
        print(f"patch-coverage: {reason}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
