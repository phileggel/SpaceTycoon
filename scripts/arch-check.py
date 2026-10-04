#!/usr/bin/env python3
"""Mechanical architecture rules (`just arch-check`).

A1  The interface makes no game decision (docs/frontend-rules.md F29). In
    src/features, src/ui and src/infra (tests excluded) four shapes are counted
    per file as "decision sites":

      - a collection call that selects or aggregates:
        .filter( .sort( .toSorted( .reduce( .find( .findIndex( .findLast(
        .findLastIndex( .some( .every(
      - an ordering comparison: <  <=  >  >=
      - arithmetic on values: *  /  %  and any `Math.` call
      - a literal index: [0]

    Asking whether a list is empty to choose what to draw is not counted:
    `{list.length > 0 && …}` or `{list.length > 0 ? … : …}` directly inside a
    JSX expression. The same test anywhere else — in an `if`, stored in a
    variable — is.

    An operator is seen as the formatter writes it: after an operand and a
    space, followed by a space and an operand or by the end of the line.

    Today's sites are frozen per file in arch-allowlist.json and may only
    disappear: a file above its recorded count — or an unrecorded file with any
    site — fails, and so does a file below its count until the allowlist is
    lowered. Files listed under "drawing" turn a position the backend sent into
    what is drawn — pixels, or the glide between two reported places;
    arithmetic and `Math.` are not counted there, the other shapes are.

The check is a floor, not a proof: it cannot see an equality test on a state or
a value held in a hook, and a string that contains `//` or `/*` hides the rest
of its line. The local frontend reviewer reads for those.

A moved or renamed file keeps its sites: move its entry in arch-allowlist.json
by hand, in the same change.

Use:
  python3 scripts/arch-check.py                     check
  python3 scripts/arch-check.py --write-allowlist   lower the frozen counts to
      today's state; never raises a count or adds a file (creates the
      allowlist when there is none)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ALLOWLIST = "arch-allowlist.json"
SCOPES = ("src/features", "src/ui", "src/infra")
SUFFIXES = (".ts", ".tsx")
TEST_MARKERS = (".test.", ".spec.", ".d.ts")

BLOCK_COMMENT = re.compile(r"/\*.*?\*/", re.DOTALL)
# `//` not preceded by `:` — keeps the `//` of a URL inside a string.
LINE_COMMENT = re.compile(r"(?<!:)//.*")

# An operator is matched after an operand and a space, and before a space and
# an operand or the end of the line (the formatter breaks a long expression
# after its operator). This leaves out `=>`, generics (`Map<K, V>`), JSX tags
# (including a closing `>` alone on its line) and JSX text such as `{a} / {b}`.
AFTER_OPERAND = r"(?<=[\w)\]] )"
BEFORE_OPERAND = r"(?= [\w(\-!\"']|$)"
COLLECTION = re.compile(r"\.(?:filter|sort|toSorted|reduce|find|findIndex|findLast|findLastIndex|some|every)\(")
ORDERING = re.compile(AFTER_OPERAND + r"(?:<=?|>=?)" + BEFORE_OPERAND)
# "Is this list empty?" as the head of a JSX expression chooses what to draw.
# The brace must touch the operand, as the formatter writes a JSX expression
# (an object literal has a space after its brace); the `?` of a wrapped ternary
# sits on the next line.
EMPTINESS = re.compile(r"(?<=\{)[\w.?]+\.length > 0(?= &&| \?|$)")
INDEX = re.compile(r"\[\d+\]")
ARITHMETIC = re.compile(AFTER_OPERAND + r"[*/%]" + BEFORE_OPERAND)
MATH = re.compile(r"\bMath\.")
# `import * as x from` and `export * from` are not a multiplication.
MODULE_LINE = re.compile(r"^\s*(?:import|export)\b.*\bfrom\b")

DECISION_SHAPES = (COLLECTION, ORDERING, INDEX)
DRAWING_SHAPES = (ARITHMETIC, MATH)


def strip_comments(source: str) -> str:
    """Blank out comments, keeping every line where it was."""
    without_blocks = BLOCK_COMMENT.sub(lambda m: "\n" * m.group(0).count("\n"), source)
    return "\n".join(LINE_COMMENT.sub("", line) for line in without_blocks.split("\n"))


def decision_sites(source: str, drawing: bool = False) -> list[tuple[int, str]]:
    """Every decision site of a source file as (line number, line), one per match."""
    shapes = DECISION_SHAPES if drawing else DECISION_SHAPES + DRAWING_SHAPES
    sites = []
    for number, line in enumerate(strip_comments(source).split("\n"), start=1):
        text = EMPTINESS.sub("", line.rstrip())
        for shape in shapes:
            if shape is ARITHMETIC and MODULE_LINE.match(line):
                continue
            sites += [(number, line.strip())] * len(shape.findall(text))
    return sites


def interface_files(root: Path) -> list[str]:
    """Repository-relative paths of the interface's non-test source files."""
    found = []
    for scope in SCOPES:
        for path in sorted((root / scope).rglob("*")):
            name = path.name
            if path.is_file() and name.endswith(SUFFIXES) and not any(m in name for m in TEST_MARKERS):
                found.append(path.relative_to(root).as_posix())
    return found


def current_state(root: Path, drawing: list[str]) -> dict[str, list[tuple[int, str]]]:
    """Decision sites per file, for the files that have any."""
    state = {}
    for rel in interface_files(root):
        sites = decision_sites((root / rel).read_text(encoding="utf-8"), drawing=rel in drawing)
        if sites:
            state[rel] = sites
    return state


def read_allowlist(root: Path) -> dict | None:
    path = root / ALLOWLIST
    if not path.exists():
        return None
    data = json.loads(path.read_text(encoding="utf-8"))
    return {"decision_sites": data.get("decision_sites", {}), "drawing": data.get("drawing", [])}


def check(root: Path) -> list[str]:
    """Every violation of A1 as a printable line; empty when the rule holds."""
    recorded = read_allowlist(root)
    if recorded is None:
        return [f"A1 {ALLOWLIST} is missing — run --write-allowlist once"]
    hits = [
        f"A1 {ALLOWLIST}: drawing file `{rel}` does not exist — remove it"
        for rel in recorded["drawing"]
        if not (root / rel).is_file()
    ]
    state = current_state(root, recorded["drawing"])
    frozen = recorded["decision_sites"]
    for rel in sorted(set(state) | set(frozen)):
        count, allowed = len(state.get(rel, [])), frozen.get(rel, 0)
        if count > allowed:
            hits.append(
                f"A1 {rel}: {count} decision sites, {allowed} recorded — "
                "a game decision belongs to the backend (F29)"
            )
            hits += [f"     {rel}:{number}: {line}" for number, line in state[rel]]
        elif count < allowed:
            hits.append(
                f"A1 {rel}: {count} decision sites, {allowed} recorded — "
                "lower the allowlist: python3 scripts/arch-check.py --write-allowlist "
                "(a moved file: move its entry by hand)"
            )
    return hits


def write_allowlist(root: Path) -> dict:
    """Lower the frozen counts to today's state; never raise one, never add a file."""
    recorded = read_allowlist(root)
    drawing = [rel for rel in (recorded or {}).get("drawing", []) if (root / rel).is_file()]
    state = {rel: len(sites) for rel, sites in current_state(root, drawing).items()}
    if recorded is None:
        frozen = state
    else:
        frozen = {
            rel: min(allowed, state[rel])
            for rel, allowed in recorded["decision_sites"].items()
            if rel in state
        }
    data = {"decision_sites": dict(sorted(frozen.items())), "drawing": sorted(drawing)}
    (root / ALLOWLIST).write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    return data


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--write-allowlist", action="store_true", help="lower the frozen counts to today's state")
    args = parser.parse_args()

    if args.write_allowlist:
        data = write_allowlist(ROOT)
        total = sum(data["decision_sites"].values())
        print(f"{ALLOWLIST} written: {total} decision sites frozen in {len(data['decision_sites'])} files")
    hits = check(ROOT)
    if hits:
        print("\n".join(hits), file=sys.stderr)
        print(f"❌ architecture check: {len([h for h in hits if h.startswith('A1')])} violation(s)", file=sys.stderr)
        return 1
    frozen = read_allowlist(ROOT)["decision_sites"]
    print(f"✅ architecture check: A1 holds ({sum(frozen.values())} decision sites frozen in {len(frozen)} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
