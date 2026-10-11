#!/usr/bin/env python3
"""The state of the work queue, for the /plan-queue skill and `just queue`.

Reads the entries of docs/work/ (one file each), the queue and the open pull
requests and prints what is queued (in order), what is ready to queue, what is
blocked and on what, and the debt and flow entries not queued. It classifies; it
never ranks or recommends — ordering is the owner's, proposed by the skill
(docs/workflow.md § 2).

The queue (docs/work/queue.md) is written once per batch and no closure edits
it: a queued reference whose entry file is gone has shipped.

`work-queue.py close <id>...` is the closure of a task: it deletes each entry's
file, in the pull request that ships it.
`work-queue.py remaining` prints the queued references not shipped yet.
`work-queue.py next-id <TODO|DEBT|FLOW>` prints the next free id of a kind.
`work-queue.py new <todo|debt|flow> "<title>"` files an entry: the next id, the
date and the required lines of its kind, to fill in.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIELDS = ("User value", "Done when", "Design", "Open questions")
# A Where path is checked only when it starts at the repository root.
PATH_ROOTS = ("src/", "src-tauri/", "assets/", "docs/", "scripts/", "e2e/", ".github/", ".claude/")
PASSING = ("SUCCESS", "NEUTRAL", "SKIPPED")
QUEUE_HOME = "docs/work/queue.md"
# What a queued reference reads as once its work is done: the queue is not edited.
SHIPPED = "shipped"
# An entry is one file named by its id, so two closures never touch the same file.
ENTRY_DIRS = {"TODO": "docs/work/todo", "DEBT": "docs/work/debt", "FLOW": "docs/work/flow"}
ENTRY_REF = re.compile(r"(TODO|DEBT|FLOW)-(\d{3})")
# The highest id each kind had given when the entries moved to one file each
# (2026-10-11): the ids of entries closed before the move are in no folder's history.
ID_FLOORS = {"TODO": 5, "DEBT": 40, "FLOW": 16}

TODO_HEADING = re.compile(r"^# (TODO-\d{3}) — (.+?)\s*$", re.MULTILINE)
DEBT_HEADING = re.compile(r"^# (\d{4}-\d{2}-\d{2}) — (DEBT-\d{3}) — (.+?)\s*$", re.MULTILINE)
FLOW_HEADING = re.compile(r"^# (FLOW-\d{3}) — (.+?)\s*$", re.MULTILINE)
# One reference per line, as a plain list item. A numbered item is still read, so a
# hand-edited queue is never silently empty.
QUEUE_LINE = re.compile(r"^(?:-|\d+\.)\s+((?:TODO|DEBT|FLOW)-\d{3})\b", re.MULTILINE)
TEMPLATES = {
    "TODO": "# {ref} — {title}\n\n**User value:** \n\n**Done when:** \n\n**Design:** \n\n**Open questions:** \n",
    "DEBT": "# {today} — {ref} — {title}\n\n**Found by:** \n\n**Where:** \n\n**Observation:** \n",
    "FLOW": "# {ref} — {title}\n\n- Kind: \n- Observed: \n- Proposal: \n- Costs: \n",
}
FIELD = re.compile(r"^\*\*(" + "|".join(FIELDS) + r"):\*\*", re.MULTILINE)


@dataclass
class Todo:
    id: str
    title: str
    fields: dict[str, str]


@dataclass
class Debt:
    id: str
    date: str
    title: str
    where: str


@dataclass
class Flow:
    id: str
    title: str


def queue(queue_text: str) -> list[str]:
    """The references of the queue file, in order; a comment queues nothing."""
    return QUEUE_LINE.findall(re.sub(r"<!--.*?-->", "", queue_text, flags=re.DOTALL))


def notes(queue_text: str) -> list[str]:
    """What the owner wrote beside the queue — its comments: the bundles, the slices."""
    return [
        " ".join(comment.split())
        for comment in re.findall(r"<!--(.*?)-->", queue_text, flags=re.DOTALL)
        if comment.strip()
    ]


def _bodies(text: str, heading: re.Pattern) -> list[tuple[re.Match, str]]:
    matches = list(heading.finditer(text))
    ends = [m.start() for m in matches[1:]] + [len(text)]
    return [(m, text[m.end() : end]) for m, end in zip(matches, ends)]


def todo_entries(todo_text: str) -> list[Todo]:
    """The todo entries of `todo_text`: the files of a kind, one after the other."""
    entries = []
    for match, body in _bodies(todo_text, TODO_HEADING):
        marks = list(FIELD.finditer(body))
        ends = [m.start() for m in marks[1:]] + [len(body)]
        fields = {m.group(1): body[m.end() : end].strip() for m, end in zip(marks, ends)}
        entries.append(Todo(match.group(1), match.group(2), fields))
    return entries


def debt_entries(debt_text: str) -> list[Debt]:
    entries = []
    for match, body in _bodies(debt_text, DEBT_HEADING):
        where = re.search(r"^\*\*Where:\*\*\s*(.*)$", body, re.MULTILINE)
        entries.append(Debt(match.group(2), match.group(1), match.group(3), where.group(1).strip() if where else ""))
    return entries


def flow_entries(flow_text: str) -> list[Flow]:
    return [Flow(match.group(1), match.group(2)) for match in FLOW_HEADING.finditer(flow_text)]


def waits_on(entry: Todo) -> list[str]:
    """What keeps an entry from being ready (docs/workflow.md § 2); empty when ready."""
    waits = [name for name in ("User value", "Done when") if not entry.fields.get(name)]
    design = entry.fields.get("Design", "")
    if design not in ("none", "validated"):
        waits.append("design approval")
    questions = entry.fields.get("Open questions", "")
    if questions != "none":
        items = re.findall(r"^- \[ \]\s+(.+)$", questions, re.MULTILINE) or [questions or "not written"]
        waits += [f"open question: {item}" for item in items]
    return waits


def missing_paths(where: str, exists) -> list[str]:
    """Root-anchored paths a Where line names that are gone — the entry may be obsolete."""
    gone = []
    for token in re.findall(r"`([^`]+)`", where):
        path = token.split(":", 1)[0]
        if path.startswith(PATH_ROOTS) and not re.search(r"[{*…\s]", path) and not exists(path):
            gone.append(path)
    return gone


def classify(
    refs: list[str],
    todos: list[Todo],
    debts: list[Debt],
    flows: Sequence[Flow] = (),
    deleted: Sequence[str] = (),
) -> dict:
    """Sort every entry into its bucket.

    `deleted` names the entries that had a file and no longer do: queued, they have shipped.
    """
    by_id: dict[str, Todo | Debt | Flow] = {e.id: e for e in [*todos, *debts, *flows]}

    def waits(ref: str) -> list[str]:
        entry = by_id.get(ref)
        if entry is None:
            return [SHIPPED] if ref in deleted else ["no such entry"]
        return waits_on(entry) if isinstance(entry, Todo) else []

    loose = [t for t in todos if t.id not in refs]
    return {
        "queued": [(ref, by_id.get(ref), waits(ref)) for ref in refs],
        "ready": [t for t in loose if not waits_on(t)],
        "blocked": [(t, waits_on(t)) for t in loose if waits_on(t)],
        "debt": [d for d in debts if d.id not in refs],
        "flow": [f for f in flows if f.id not in refs],
    }


def remaining(queued: Sequence[tuple]) -> list[str]:
    """The queued references still to work, in order."""
    return [ref for ref, _, waits in queued if waits != [SHIPPED]]


def checks_state(rollup: list[dict]) -> str:
    if not rollup:
        return "no checks"

    def running(check: dict) -> bool:
        return check.get("status", "COMPLETED") != "COMPLETED" or check.get("state") in ("PENDING", "EXPECTED")

    # Anything finished that is not a pass counts as failing, whatever GitHub calls it.
    failing = sorted(
        c.get("name") or c.get("context") or "?"
        for c in rollup
        if not running(c) and (c.get("conclusion") or c.get("state")) not in PASSING
    )
    if failing:
        return f"failing ({', '.join(failing)})"
    return "running" if any(running(c) for c in rollup) else "green"


def open_pull_requests() -> list[dict] | None:
    """Open pull requests, or None when GitHub cannot be asked (unknown, not empty)."""
    try:
        result = subprocess.run(
            ["gh", "pr", "list", "--state", "open", "--json", "number,title,headRefName,statusCheckRollup"],
            capture_output=True, text=True, check=True, timeout=20, cwd=ROOT,
        )
        return json.loads(result.stdout)
    except (OSError, subprocess.SubprocessError, json.JSONDecodeError):
        return None


def render(buckets: dict, pulls: list[dict] | None, exists, queue_notes: Sequence[str] = ()) -> str:
    left = len(remaining(buckets["queued"]))
    lines = [f"Queued ({QUEUE_HOME}, in order; {left} of {len(buckets['queued'])} remaining):"]
    for position, (ref, entry, waits) in enumerate(buckets["queued"], start=1):
        title = f" — {entry.title}" if entry else ""
        state = SHIPPED if waits == [SHIPPED] else f"waits on: {'; '.join(waits)}" if waits else "ready"
        lines.append(f"{position}. {ref}{title} — {state}")
    if not buckets["queued"]:
        lines.append("(empty)")
    if queue_notes:
        lines += ["", "Notes of the queue:"] + [f"  {note}" for note in queue_notes]

    lines += ["", "Ready, not queued:"]
    lines += [f"- {t.id} — {t.title}" for t in buckets["ready"]] or ["(none)"]

    lines += ["", "Blocked, not queued:"]
    lines += [f"- {t.id} — {t.title} — waits on: {'; '.join(waits)}" for t, waits in buckets["blocked"]] or ["(none)"]

    lines += ["", "Debt, not queued (newest first):"]
    for debt in buckets["debt"]:
        gone = missing_paths(debt.where, exists)
        stale = f" — path gone: {', '.join(gone)}" if gone else ""
        lines.append(f"- {debt.id} ({debt.date}) — {debt.title}{stale}")
    if not buckets["debt"]:
        lines.append("(none)")

    lines += ["", "Flow, not queued:"]
    lines += [f"- {flow.id} — {flow.title}" for flow in buckets["flow"]] or ["(none)"]

    lines.append("")
    if pulls is None:
        lines.append("Open pull requests: unknown (GitHub could not be asked)")
    elif not pulls:
        lines.append("Open pull requests: none")
    else:
        lines.append("Open pull requests:")
        for pull in pulls:
            state = checks_state(pull.get("statusCheckRollup") or [])
            lines.append(f"- gh#{pull['number']} — {pull['title']} ({pull['headRefName']}) — {state}")
    return "\n".join(lines)


class NoSuchEntry(Exception):
    """`close` was given a reference that names no entry."""


def entry_path(ref: str) -> str | None:
    """The file of the entry `ref`; None when `ref` is not an entry id."""
    match = ENTRY_REF.fullmatch(ref)
    return f"{ENTRY_DIRS[match.group(1)]}/{ref}.md" if match else None


def close(refs: list[str], exists) -> list[str]:
    """The files closing `refs` deletes (docs/workflow.md § 3, closure); the queue is left as written.

    Raises before anything is decided unless every reference names an entry.
    """
    gone: list[str] = []
    for ref in refs:
        path = entry_path(ref)
        if path is None:
            raise NoSuchEntry(f"{ref}: not an entry id (TODO-NNN, DEBT-NNN or FLOW-NNN)")
        if path in gone or not exists(path):
            raise NoSuchEntry(f"{ref}: no such entry ({path})")
        gone.append(path)
    return gone


def next_id(kind: str, names: Sequence[str]) -> str:
    """The next free id of `kind`, given every file name the kind has had: ids are never reused."""
    given = [int(m.group(2)) for m in map(ENTRY_REF.search, names) if m and m.group(1) == kind]
    return f"{kind}-{max([ID_FLOORS[kind], *given]) + 1:03d}"


def new_entry(kind: str, title: str, ref: str, today: str) -> tuple[str, str]:
    """The file of a new entry and its text: the heading and the required lines of its kind, empty."""
    title = title.strip()
    if not title or "\n" in title:
        raise ValueError("an entry's title is one line of text")
    return str(entry_path(ref)), TEMPLATES[kind].format(ref=ref, title=title, today=today)


def names_ever(kind: str, history: str = "--all") -> list[str]:
    """Every file the folder of `kind` holds or has held, from the working tree and the git history.

    `history` is every branch by default, so an id taken on a branch not merged yet is never given twice.
    """
    folder = ROOT / ENTRY_DIRS[kind]
    names = [path.name for path in folder.glob("*.md")] if folder.is_dir() else []
    log = subprocess.run(
        ["git", "log", history, "--diff-filter=A", "--name-only", "--format=", "--", ENTRY_DIRS[kind]],
        capture_output=True, text=True, check=True, cwd=ROOT,
    )
    return names + log.stdout.split()


def deleted_ids() -> set[str]:
    """The entries that had a file on this branch and no longer do.

    This branch's history only: an entry filed on a branch not merged yet has not shipped.
    """
    ever = {m.group(0) for kind in ENTRY_DIRS for m in map(ENTRY_REF.search, names_ever(kind, "HEAD")) if m}
    return {ref for ref in ever if not (ROOT / str(entry_path(ref))).is_file()}


def kind_text(kind: str) -> str:
    """The entries of `kind`, one file after the other; debt newest first."""
    folder = ROOT / ENTRY_DIRS[kind]
    files = sorted(folder.glob(f"{kind}-*.md"), reverse=kind == "DEBT") if folder.is_dir() else []
    return "\n".join(path.read_text(encoding="utf-8") for path in files)


def main(argv: list[str] | None = None) -> int:
    argv = sys.argv[1:] if argv is None else argv
    if argv[:1] == ["close"]:
        if len(argv) < 2:
            print("usage: work-queue.py close <TODO-NNN | DEBT-NNN | FLOW-NNN>...", file=sys.stderr)
            return 2
        try:
            gone = close(argv[1:], lambda path: (ROOT / path).is_file())
        except NoSuchEntry as error:
            print(f"❌ {error} — nothing was changed", file=sys.stderr)
            return 1
        for path in gone:
            (ROOT / path).unlink()
            print(f"{path} deleted")
        return 0
    if argv[:1] == ["next-id"]:
        if len(argv) != 2 or argv[1] not in ENTRY_DIRS:
            print("usage: work-queue.py next-id <TODO | DEBT | FLOW>", file=sys.stderr)
            return 2
        print(next_id(argv[1], names_ever(argv[1])))
        return 0
    if argv[:1] == ["new"]:
        kind = argv[1].upper() if len(argv) == 3 else ""
        if kind not in ENTRY_DIRS:
            print('usage: work-queue.py new <todo | debt | flow> "<title>"', file=sys.stderr)
            return 2
        try:
            path, text = new_entry(kind, argv[2], next_id(kind, names_ever(kind)), date.today().isoformat())
        except ValueError as error:
            print(f"❌ {error} — nothing was written", file=sys.stderr)
            return 1
        (ROOT / path).parent.mkdir(parents=True, exist_ok=True)
        (ROOT / path).write_text(text, encoding="utf-8")
        print(f"{path} created — fill in its lines")
        return 0
    if argv and argv != ["remaining"]:
        print(
            'usage: work-queue.py [remaining | close <id>... | next-id <TODO | DEBT | FLOW> | new <todo | debt | flow> "<title>"]',
            file=sys.stderr,
        )
        return 2
    queue_text = (ROOT / QUEUE_HOME).read_text(encoding="utf-8")
    buckets = classify(
        queue(queue_text),
        todo_entries(kind_text("TODO")),
        debt_entries(kind_text("DEBT")),
        flow_entries(kind_text("FLOW")),
        deleted_ids(),
    )
    if argv[:1] == ["remaining"]:
        print("\n".join(remaining(buckets["queued"])))
        return 0
    print(render(buckets, open_pull_requests(), lambda path: (ROOT / path).exists(), notes(queue_text)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
