---
name: run-batch
description: Runs the approved batch, every Queued item of the board through /run-entry in order, then ends it with its tag, its audit and the closing brief. Only when the owner says to run the batch.
---

# Skill — `run-batch`

It chains what exists and decides nothing: each item is `/run-entry`'s, the batch is the
owner's. `{flow}` is the folder `/run-entry` names.

## Step 1 — Show the batch

`git status --short` is empty and `main` is fresh (`git pull --ff-only`). Otherwise stop
and say so.

`python3 {flow}/scripts/project.py batch` prints the items in order. `TaskCreate` one task
per item not Done, then "End of the batch". Show the list and start: the owner's launch is
the yes.

## Step 2 — Run the items

`/run-entry #123` for each, in order, from a clean tree: the branch of an item left stays
as it is, its work committed. An item that waits on the owner is named, left, and
the next one taken, unless the next one needs it.

A stop of `/run-entry` by a stop rule stops the batch too: say where.

## Step 3 — End the batch

Once every item is Done or left:

1. An item left Queued or In progress goes back:
   `python3 {flow}/scripts/project.py back 123`.
2. On a fresh `main` whose checks are green (`gh run list --branch main --limit 1`), the tag `batch/{date}`, the batch's name on
   the board: `git tag -a batch/{date} -m "Batch {date}"`, then
   `git push origin batch/{date}`.
3. The batch's issue, titled `Batch {date}`, its body one line per item, landed or left,
   written to `{file}` in the scratchpad:
   `gh issue create --label batch-audit --title "Batch {date}" --body-file {file}`.
4. `/flow:flow-audit`.
5. The repository is left clean: no branch but `main`, no worktree but this one, nothing
   uncommitted. Say what is not; repair nothing.

## Step 4 — The closing brief, last

What landed, each with its pull request; what a player notices, or "nothing"; what was
filed; what was left and why; what the audit asks of the owner, one question at a time;
whether a release is due (a `feat` or a `fix` since the last one).

## Rules

1. The batch is never added to, reordered or cut without the owner's yes.
2. No release is cut and nothing is published.
