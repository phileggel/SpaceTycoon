---
name: run-entry
description: Runs one ticket end to end under docs/loop.md, to its merge on green. The ticket is the next one of the batch (no argument), an issue the owner names (#123), or a plain request typed in chat. Use when the owner asks for one ticket, and for each item of /run-batch.
argument-hint: "[#123 | a request]"
---

# Skill — `run-entry`

The rules are `docs/loop.md`: read it whole before Step 1. This skill gives the order and
the proof that each step is done; where the two differ, the loop wins.

`{flow}` is the folder of daneel's `flow` plugin: the `installPath` of `flow@daneel` for
this project in `~/.claude/plugins/installed_plugins.json`.

## Step 0 — Which ticket

- `git status --short` is empty. Otherwise stop and say so.
- No argument: `python3 {flow}/scripts/project.py next` names the item that resumes, else
  the Queued items in order; take the first that waits on nobody.
- The issue: `gh issue view 123 --json title,body,labels,comments`. A plain request has
  none; its Done when goes in the opening brief.
- A new item starts from a fresh `main` (`git checkout main`, `git pull --ff-only`). One
  that resumes: check out its branch and go on from the first step not done.
- The questions only the owner can answer, read from the issue and the code it names,
  are asked now, one at a time; each answer goes on the issue.

## Step 1 — Open

The opening brief (`CLAUDE.md`), then the branch `{type}/123-{slug}`, then
`python3 {flow}/scripts/project.py start 123`.

`TaskCreate`, one task per line below, each completed only once its proof exists:

| Task       | Loop       | Proof                                                       |
| ---------- | ---------- | ----------------------------------------------------------- |
| Screenshot | § 1.2, § 2 | the owner's yes, or nothing the player sees changes         |
| Rules      | § 1.3      | `spec-reviewer` has run, or no business rule changes        |
| Red tests  | § 1.3      | each Done-when clause's test was run and failed             |
| Code       | § 1.4      | the same tests pass, and the work is committed locally      |
| Checks     | § 1.5      | `just check-full` exits 0; `just patch-coverage` for code   |
| Documents  | § 1.10     | spec, contract, `ARCHITECTURE.md` say what the code does    |
| Reviews    | § 1.6, § 4 | every lane of § 4 has its report, no 🔴 left, all graded    |
| Evidence   | § 1.7      | the captures were looked at, or no component changed        |
| Request    | § 1.8      | one commit, pushed; the pull request's body follows § 1.8   |
| Merge      | § 1.9      | `just merge` exits 0                                        |
| Closure    | § 1.10     | the issue is closed, what is owed is filed and on the board |

A step that does not apply is completed with its reason, never dropped in silence.

## Step 2 — Run

The tasks in order. **The first push waits for Reviews**: no branch is pushed and no pull
request opened before every lane has reported and its fixes are in the commit
(`git commit --amend`; a `fixup!` only after the first push).

After a push, wait for the checks in the background (`gh pr checks --watch`), never by
asking again and again. A red check: its log first (the method's § 4).

## Step 3 — Close

The closing brief (`CLAUDE.md`).

## Rules

1. The stop rules of `docs/loop.md` § 5 hold: stop, say at which step and why, and leave
   the branch as it is.
2. One ticket. What is met on the way is graded like a finding (§ 4), not worked.
