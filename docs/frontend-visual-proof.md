# Frontend Visual Proof Rules

> Required by F18 in [`frontend-rules.md`](frontend-rules.md) § Tests.

Any change that touches a `.tsx`, `.css`, or visual asset file **MUST** include committed
screenshots in `screenshots/` before merging. Screenshots cover every theme the app ships —
today **dark only** (`schemes` in `.claude/visual-proof.json`). `just visual-proof` captures them
from the committed preview; `/visual-proof` walks through it.

---

## When visual proof is not required

State it explicitly at the top of the PR description or commit message:

> No visual impact — internal refactor / Rust-only change.

Then screenshot at least one screen that _consumes_ the modified code as a non-regression proof.

---

## What to capture

| Change type                                                          | Required artefact                                   |
| -------------------------------------------------------------------- | --------------------------------------------------- |
| New component or layout change                                       | Screenshot of every affected state, in each theme   |
| Interaction (hover, animation, modal open/close, loading transition) | Playwright video clip saved as `.webm`              |
| Shared / design-system component                                     | Screenshot of 2–3 distinct call sites, each theme   |
| A second theme                                                       | Add it to `schemes`; every capture then covers both |

**States to cover for every component:** idle · loading · results/content · empty · error.

**Screenshot naming:** `screenshots/Main-{light|dark}-{state}.png` — the preview renders the whole
app, so a state is a state of the main view.

---

## Project config

`.claude/visual-proof.json`:

```json
{
  "vite_preview_port": 1422,
  "vite_preview_host": "127.0.0.1",
  "schemes": ["dark"]
}
```

- **`vite_preview_port`**: must not conflict with the Tauri dev port (1420).
- **`vite_preview_host`**: `127.0.0.1`. Set to `0.0.0.0` for WSL2 / VM access.
- **`schemes`**: the themes to capture. The app ships a single dark theme.

The browser Playwright drives is installed once per machine: `npx playwright install chromium`.

---

## The preview

The preview is committed and type-checked with the rest of `src/`; no production build includes it
(`index.html` is the only build entry, and nothing under `src/` imports `src/__preview__/`).

| File                          | Holds                                                                |
| ----------------------------- | -------------------------------------------------------------------- |
| `preview.html`                | the page Vite serves, at the project root                            |
| `src/__preview__/main.tsx`    | the real `App` over a mocked backend (`mockIPC`), one state per page |
| `src/__preview__/fixtures.ts` | `STATES`: one fixture per state, typed from `src/bindings.ts`        |

A state says what the mocked backend answers — the world, the save slot, the commands that refuse —
and which element ids are clicked once the view has rendered (`clicks`), which is how a confirm
step or the build view is reached. The state's `#state-{name}` element appears once those clicks
are done. `preview.html` without `?state=` lists the states.

Because every fixture is typed from the wire types, a change to them fails `tsc` in the fixture
before it reaches a screenshot.

---

## Process

### 1 — Add or adjust a state

A change that shows in an existing state needs nothing here. A new state — a new panel, a new
error, a new step of an interaction — is one entry in `STATES` of `src/__preview__/fixtures.ts`.
Fixture figures are sample data: plausible, and of the types the backend sends.

### 2 — Capture

```bash
just visual-proof                 # every state
just visual-proof idle build      # the states named
```

The recipe starts Vite on the preview port, opens the preview once per theme and state
(`preview.html?state={name}&theme=dark`), screenshots the `#state-{name}` element and stops Vite. A
state that cannot be captured fails the run; a state the preview does not list is refused.
`VP_OUT_DIR` changes the output directory (`/design-proposal` writes to `screenshots/design`),
`VP_NAME` the name leading the filenames, `VP_MASK` masks selectors, `VP_SETTLE_MS` is the pause
that lets the canvas draw its first frame (1500 by default).

### 3 — Console error monitoring (bug discovery)

The script records every console error raised while a state renders and writes them to
`screenshots/.console-errors.json` (never committed). An error state the app logs on purpose
(`error`, `load-refused`) is expected there; anything else is a finding.

### 4 — Commit the artefacts

```bash
git add screenshots/
```

`screenshots/` is intentionally tracked in git — each commit is a point-in-time record. Browse
visual history with:

```bash
git log --oneline -- "screenshots/Main-*.png"
git show <sha>:screenshots/Main-dark-idle.png > /tmp/old.png
```

---

## Preview fidelity

Because the preview page imports the same source files as the real app, design parity is high:

| Design element              | In preview?                                           |
| --------------------------- | ----------------------------------------------------- |
| Design-system color tokens  | ✅ same CSS import                                    |
| Custom fonts (npm packages) | ✅ resolved by Vite                                   |
| Tailwind utilities          | ✅ same Vite plugin                                   |
| Component code              | ✅ the real `App`, shell included                     |
| i18n translations           | ✅ same module                                        |
| Dark mode                   | ✅ Playwright `colorScheme` context                   |
| Backend                     | ⚠️ mocked — a fixture, not the game                   |
| Platform WebView rendering  | ⚠️ preview uses Chromium — minor subpixel differences |

---

## Never do

- Merge a frontend change without committed screenshots, in each theme the app ships
- Call the real backend from the preview — every command is answered by `mockIPC` from a fixture
- Import `src/__preview__/` from the app, or add `preview.html` to the build
- Write a fixture as untyped data — it is typed from `src/bindings.ts`, so the wire types keep it true
- Hardcode the Vite port — it is read from `.claude/visual-proof.json`
