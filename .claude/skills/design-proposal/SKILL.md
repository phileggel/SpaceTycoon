---
name: design-proposal
description: Produces the design proposal required before anything the user sees changes — rendered mocks of the target state under screenshots/design/, plus a five-line note — for an issue or a chat request. Invoked as `/design-proposal <id>` (an issue's number, or a short slug for a chat request). The human validates; nothing visible is built before that.
argument-hint: "[issue number | slug]"
---

# Skill — `design-proposal`

The proposal is the screenshot the human confirms before the work starts
(`docs/loop.md` § 2). It shows the target state with the real components and
tokens, so what they approve is what ships.

The capture needs Playwright (a dev dependency; its browser is installed once per
machine with `npx playwright install chromium`).

## Step 1 — Read the task

Load the issue (`gh issue view <number> --comments`) or take the chat request. From it and its Done when, list the
screens and states that change: one state per distinct thing the human must see (the
row with the new column, the dialog with the moved buttons, the empty case if it
changes).

## Step 2 — Build the target state in the preview

The preview is committed (`preview.html`, `src/__preview__/`; `docs/frontend-visual-proof.md`).
Add one state per thing the human must see to `STATES` in `src/__preview__/fixtures.ts`.

- The target is the current components over new data: the state's fixture is enough.
- The target needs a component that does not exist yet, or a changed layout: write the
  **proposed** copy under `src/__preview__/proposal/` and render it from `main.tsx` for
  that state. Never modify the real component for a proposal; the copy is deleted in
  the commit that ships the work, and the state then renders the real component.

Sample data is invented, and typed from `src/bindings.ts`.

## Step 3 — Capture into the design folder

```bash
VP_OUT_DIR=screenshots/design VP_NAME={id} just visual-proof {state1} {state2}
```

Produces `screenshots/design/{id}-{scheme}-{state}.png`, in each theme of
`.claude/visual-proof.json`.

## Step 4 — Write the note

`screenshots/design/{id}.md`, five lines at most: what moves, what is added, what is
removed, what stays the same, one open point if any.

## Step 5 — Ask

Show the images and the note, and ask once. On a yes, set the issue's Design to
`validated` (a chat request has no issue: say so in the PR body) and
continue the task; the images land in the same PR. On a no, write what the human
wants as a question on the issue (`needs-owner`) and move to the next ready one.

## Rules

1. Real components and tokens only; no drawing tools, no hand-made images.
2. Every state the human must judge, in each theme the app ships (the `schemes` of `.claude/visual-proof.json`).
3. The proposal never touches production code.
4. The proposal images are deleted in the closure commit of the work that ships them.
