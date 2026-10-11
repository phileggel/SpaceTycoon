#!/usr/bin/env python3
"""Every rule has one home, every piece of the agentic setup one line (`just rule-homes`).

Three checks against drift:

1. Rule homes. A rule or an entry is defined where its ID opens a line followed
   by an em dash — `**B24** —`, `## E11 —`, `**LIN-010 (R1) —`, `# TODO-003 —`,
   `# 2026-10-04 — DEBT-008 —`, `# FLOW-001 —`. Anywhere else an ID is a
   mention. One ID defined in two places fails: the copy is removed and the
   other document links to the home.
2. Entry files. A todo, debt or flow entry is one file under `docs/work/`, named
   by the one ID it defines (`docs/work/debt/DEBT-008.md`), in the folder of its
   kind. Each carries the lines of its kind.
3. The agentic setup. `docs/agentic-setup.md` gives one list item to each piece,
   opened by its backticked path. Every script, skill, agent prompt and git hook
   that exists is listed once, and everything listed exists.

Use: python3 scripts/rule-homes.py
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFINITION = re.compile(
    r"^(?:\*\*([A-Z]{1,3}\d+)\*\* —"
    r"|#{2,3} ([A-Z]{1,3}\d+) —"
    r"|\*\*([A-Z]{3}-\d{3}[A-Z]?)(?: \([^)]*\))? —"
    r"|#{1,3} ((?:TODO|FLOW)-\d{3}) —"
    r"|#{1,2} \d{4}-\d{2}-\d{2} — (DEBT-\d{3}) —)"
)
ENTRY_FILE = re.compile(r"docs/work/(todo|debt|flow)/(.+)\.md")
# The lines an entry of each kind carries when it is filed (docs/workflow.md § 2).
REQUIRED = {
    "todo": ("**User value:**", "**Done when:**", "**Design:**", "**Open questions:**"),
    "debt": ("**Found by:**", "**Where:**", "**Observation:**"),
    "flow": ("- Kind:", "- Observed"),
}
SETUP = "docs/agentic-setup.md"
PIECE = re.compile(r"^- `([^`\s]+)`")
SKILL = re.compile(r"(\.claude/skills/[^/]+/).+")


def defined_ids(text: str) -> list[str]:
    """The IDs a document defines, in order."""
    ids = []
    for line in text.splitlines():
        match = DEFINITION.match(line)
        if match:
            ids.append(next(group for group in match.groups() if group))
    return ids


def duplicates(found: dict[str, list[str]]) -> dict[str, list[str]]:
    """IDs defined more than once, with every place, sorted."""
    homes: dict[str, list[str]] = {}
    for path, ids in found.items():
        for rule_id in ids:
            homes.setdefault(rule_id, []).append(path)
    return {rule_id: sorted(paths) for rule_id, paths in homes.items() if len(paths) > 1}


def misnamed(found: dict[str, list[str]]) -> list[str]:
    """Entry files whose name, folder and heading do not say the same ID."""
    problems = []
    for path, ids in sorted(found.items()):
        entry = ENTRY_FILE.fullmatch(path)
        if not entry:
            continue
        folder, name = entry.groups()
        if not re.fullmatch(rf"{folder.upper()}-\d{{3}}", name):
            problems.append(f"{path}: an entry of {folder}/ is named {folder.upper()}-NNN.md")
        elif ids != [name]:
            problems.append(f"{path}: defines {', '.join(ids) or 'no ID'}, not the one ID {name} it is named after")
    return problems


def incomplete(texts: dict[str, str]) -> list[str]:
    """Entry files that lack a line of their kind."""
    problems = []
    for path, text in sorted(texts.items()):
        entry = ENTRY_FILE.fullmatch(path)
        if not entry:
            continue
        lines = text.splitlines()
        problems += [
            f"{path}: lacks `{line}`"
            for line in REQUIRED[entry.group(1)]
            if not any(candidate.startswith(line) for candidate in lines)
        ]
    return problems


def listed_pieces(setup_text: str) -> list[str]:
    """The paths the setup document gives a line to, in order: each opens a list item."""
    return [match.group(1) for line in setup_text.splitlines() if (match := PIECE.match(line))]


def setup_pieces(files: list[str]) -> list[str]:
    """The pieces that owe a line: scripts, skills (as their folder), agent prompts, git hooks."""
    pieces = set()
    for f in files:
        skill = SKILL.fullmatch(f)
        if skill:
            pieces.add(skill.group(1))
        elif re.fullmatch(r"scripts/[^/]+|\.claude/agents/[^/]+\.md", f):
            pieces.add(f)
        elif re.fullmatch(r"\.githooks/[^/.]+", f):
            pieces.add(f)
    return sorted(pieces)


def setup_problems(pieces: list[str], listed: list[str], exists) -> list[str]:
    """Pieces without a line, lines without their piece, and pieces listed twice."""
    problems = [f"{piece}: exists but has no line in {SETUP}" for piece in pieces if piece not in listed]
    problems += [f"{path}: listed in {SETUP} but missing" for path in dict.fromkeys(listed) if not exists(path)]
    problems += [f"{path}: listed twice in {SETUP}" for path in dict.fromkeys(listed) if listed.count(path) > 1]
    return problems


def tracked(*patterns: str) -> list[str]:
    out = subprocess.run(["git", "ls-files", *patterns], cwd=ROOT, capture_output=True, text=True, check=True)
    return [line for line in out.stdout.splitlines() if (ROOT / line).is_file()]


def main() -> int:
    files = tracked("*.md")
    documents = [f for f in files if f in ("CLAUDE.md", "ARCHITECTURE.md") or f.startswith(("docs/", ".claude/"))]
    texts = {f: (ROOT / f).read_text(encoding="utf-8") for f in documents}
    defined = {f: defined_ids(text) for f, text in texts.items()}
    problems = [f"{rule_id}: defined in {', '.join(paths)}" for rule_id, paths in sorted(duplicates(defined).items())]
    problems += misnamed(defined)
    problems += incomplete(texts)

    pieces = setup_pieces(tracked("scripts", ".claude", ".githooks"))
    if (ROOT / SETUP).is_file():
        listed = listed_pieces((ROOT / SETUP).read_text(encoding="utf-8"))
        problems += setup_problems(pieces, listed, exists=lambda path: (ROOT / path).exists())
    else:
        problems.append(f"{SETUP}: missing")

    if problems:
        print(f"❌ rule homes: {len(problems)} problem(s)")
        for problem in problems:
            print(f"   {problem}")
        return 1
    print(f"✅ rule homes: {len(documents)} documents, every ID defined once, {len(pieces)} setup pieces listed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
