---
name: visual-proof
description: Captures and stages visual proof screenshots for any `.tsx` / `.css` change, from the committed preview (`src/__preview__/`) with `just visual-proof`. Adds the state the change needs to the typed fixtures, captures every theme the app ships, and reports any console errors found.
tools: Read, Glob, Grep, Edit, Bash
---

# Skill — `visual-proof`

Automate the visual proof workflow defined in `docs/frontend-visual-proof.md` — that doc owns the rules; this file owns the steps. Console errors detected during capture are reported automatically — making this skill useful for bug discovery as well as visual proof.

---

## When to use

- **After frontend implementation** — any change touching `.tsx` or `.css` files
- **Before the commit** — screenshots get staged with the commit
- **For bug discovery** — capture the existing states; the console-error capture surfaces latent rendering issues even when nothing has changed

## When NOT to use

- **Non-visual refactors** (logic, naming, imports without UI changes) — state the exemption in the PR description per `docs/frontend-visual-proof.md`
- **Rust-only changes** — no rendered output to capture
- **Config-only edits** (`vite.config.ts`, `tsconfig.json`) — no component output

---

## Step 1 — Find the states the change shows in

```bash
bash scripts/branch.sh files --frontend
```

Read the changed `.tsx` files and `src/__preview__/fixtures.ts`. List the states of `STATES` in which the change is visible. A change no existing state shows — a new panel, a new error, a new step of an interaction — needs a new state.

## Step 2 — Add the missing state

One entry in `STATES` (`src/__preview__/fixtures.ts`): the world and the save slot the mocked backend answers, the commands that refuse (`refusals`), the element ids to click once the view has rendered (`clicks`). Build it from the helpers already in the file; every figure is typed from `src/bindings.ts`. A command the preview does not answer yet gets its case in `mockBackend` (`src/__preview__/main.tsx`).

`npx tsc --noEmit` must pass before the capture.

## Step 3 — Capture

```bash
just visual-proof {state1} {state2}
```

With no state, every state is captured — do that when the change shows everywhere (the header, the shell). The recipe starts Vite, captures each theme of `.claude/visual-proof.json` and stops Vite. If the browser is missing: `npx playwright install chromium`.

Look at each image before staging it: a capture that ran is not a capture that shows the change.

## Step 4 — Stage and report

Read `screenshots/.console-errors.json` first: the block below removes it. A console error is expected for a state the app logs on purpose (`error`, `load-refused`); any other one is a finding.

```bash
rm -f screenshots/.console-errors.json
git add screenshots/ src/__preview__/
git status --short -- screenshots/
```

---

## Output format

```
## visual-proof — {states}

Screenshots staged ({count}):
- screenshots/Main-dark-{state}.png

States added: {names, or none}
Console errors: {none | expected: {states} | ⚠️ {scheme}/{state}: {text}}
```

---

## Critical Rules

1. **The preview is committed** — `preview.html` and `src/__preview__/` stay; a state added for a change ships with it.
2. **No real backend in the preview** — every command is answered by `mockIPC` from a fixture.
3. **Fixtures are typed** — from `src/bindings.ts`, never `as` casts or untyped objects.
4. **Screenshots go to `screenshots/`** — intentionally git-tracked for visual history.
5. **Capture every theme the app ships** — the `schemes` of `.claude/visual-proof.json`.
6. **Real app only** — the preview renders `App`; no stubs or placeholders.
7. **Target preview elements by `id`, never by `aria-label` or text content** — locale-invariant and refactor-stable (see E4 in `docs/e2e-rules.md`, F25 in `docs/frontend-rules.md`).
