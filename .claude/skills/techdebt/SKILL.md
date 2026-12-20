---
name: techdebt
description: Files one tech-debt observation as a `task` issue on the board, or folds it into an open issue that already holds it (`docs/workflow.md` § 2). Use when a reviewer surfaces a pre-existing observation worth recording, when `/review-triage` grades a finding (b), or when the main agent notices a smell it will not fix now.
argument-hint: 'where=<path> obs="<one line>" found-by=<source> [severity=<emoji>]'
---

# Skill — `techdebt`

One observation, one issue.

## Step 1 — Inputs

- `where` — a path with an optional line (`src/foo.ts:42`), or a scope (`across the IPC layer`).
- `obs` — what is wrong, with its evidence. **Not** the fix.
- `found-by` — a reviewer's name or `manual`, and the branch.
- `severity` — 🔴 / 🟡 / 🔵, only when given.

A missing input is asked for, never invented. An `obs` that reads like an instruction
("refactor X") is rewritten as what is wrong.

## Step 2 — Fold or file

Run `/flow:backlog` with the paths, rule ids and symbols of `where`:

- an open issue holds the same observation → add the evidence to it, stop;
- it does not fit under the ceiling → do what the skill says, never file anyway;
- it fits → Step 3.

## Step 3 — File

Write the body to a temporary file, the fields of `.github/ISSUE_TEMPLATE/task.yml` as
sections:

```
### Found by
### Where
### Observation
### Size
### Waits on the owner
```

Then create it and put it on the board:

```bash
gh issue create --title "<the observation, one plain sentence>" --label task --label size:<S|M|L|XL> --label agent-filed --body-file <file>
```

```bash
gh project item-add 8 --owner phileggel --url <the issue's url>
```

The severity, when given, opens the Observation. The size is set by the method's § 2. An observation that is the owner's call
also gets `needs-owner`. What a player would see go wrong is a `bug`, from `bug.yml`.

Reply with the issue's number.
