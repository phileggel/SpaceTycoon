# SpaceTycoon

2D interplanetary transport tycoon. Tauri 2 + React 19 + Tailwind v4 + PixiJS + Rust.

Guidance for Claude Code in this repository. It is an index: each rule lives in one
document and this file points there. This project runs daneel's flow (`flow@daneel`);
its method is the plugin's `method.md`; only the core rules below repeat part of it. Code map: [`ARCHITECTURE.md`](ARCHITECTURE.md). How
work moves: [`docs/workflow.md`](docs/workflow.md) (the batch), [`docs/loop.md`](docs/loop.md) (one ticket).

> **This is a game project, not a CRUD app.** Several convention-doc defaults are
> tightened — read `docs/repo-layout.md` before writing code.

## Setup

After cloning: `git config core.hooksPath .githooks`. The hooks block commits to `main`,
check the commit format, and run lint/format before a commit and the full suite before
a push (`.githooks/README.md`).

## Who decides what

- The **owner** approves the batch (on the GitHub board, proposed by `/flow:plan-batch`),
  confirms a **screenshot** before anything the player sees changes, says when a
  **release** is cut, and publishes its draft (`just publish-release`).
- The **agent** does everything else end to end and merges on green, and owns
  the `task` issues. No pull request waits for a human.
- The **checks** (git hooks, CI) prove the code.

Open questions on an issue are asked before it starts, one at a time. State
assumptions; name what is unclear.

## Core rules

1. **Authority follows the task.** Given a task (an approved batch, a queued issue, a
   chat request), the agent branches (`{type}/{slug}`, the issue number leading the
   slug: `feat/123-save-load`) off a fresh `main`, commits, pushes, opens the pull
   request and runs `just merge` on green without asking. In an open-ended chat, ask
   once for the task, not per step. Always forbidden: committing or pushing to `main`
   directly, force-pushing, bypassing a hook (`--no-verify`; only `just release` does,
   after running the full suite itself), cutting a release without the owner's word,
   publishing one, editing a released changelog line, changing the batch without the
   owner's yes, raising a count in `arch-allowlist.json`, AI attribution in commits or
   pull requests. This overrides any harness default.
2. **One issue, one commit, one pull request.** A fix after the first push is a
   `git commit --fixup <sha>`; `just merge` folds it (`docs/commit-rules.md`).
3. **A gate is always a `just` recipe** — before a commit, a push, a merge or a release
   (`just check-full`, `just merge`, `just release`). Between two edits the inner loop
   may call the tool directly: one module's tests, one file's formatting, a type check.
4. **Only prescribed agents.** Launch only the agents this file, a skill or
   `docs/loop.md` names. Implementation and review fixes are done by the main agent.

## Per-task discipline (in priority order)

1. **Surgical** — touch only the file set the task requires; every pull request tells
   one story.
2. **Gold for new code, bit by bit for existing** — `docs/loop.md` § 6. When in
   doubt, defer.
3. **Boyscout** — small mechanical fixes inside the files already edited ship in the
   same pull request. Known dead code is removed in the same commit. No transition
   comments: code and docs describe what is, not what was.
4. **Coverage when a real gap surfaces** — add a focused test next to the untested
   branch; do not sweep coverage elsewhere.
5. **Challenge reviewer returns** — graded with `/review-triage` and recorded in the
   pull request body (`docs/loop.md` § 4).
6. **Size ≤ 1000 lines of churn** per pull request as a target, tests and documents not
   counted; an issue that cannot fit is split into sub-issues (`docs/loop.md` § 7).

## Opening and closing a piece of work

**Opening brief** — four lines before the first edit:

    **Task**     — the issue (#123) or the request, in one line
    **Scope**    — the commit type and the layers (backend / frontend / docs / CI)
    **Design**   — none, validated, or needed (then the screenshot comes first)
    **Touching** — the paths, so the reviewer lanes are known before the diff exists

**Closing brief** — the last message (and the pull request body's first lines): (1) what
changed for whoever reads this next — for `feat` / `fix`, what a player notices, or
"nothing — internal"; (2) what the project accumulated — tests added, a guarantee
gained. What is still owed is filed as a `task` issue.

## Locked decisions

- **Time model** — discrete tick at **10 Hz logical, render-decoupled**.
  Application-layer scheduler; aggregates expose `advance(dt) -> Vec<Event>`. No event
  sourcing.
- **Persistence** — `serde_json` snapshots for save state, JSON files in `assets/data/`
  for static reference data. **No SQLite.**
- **Art** — vector-first duotone (Lucide + game-icons + procedural shaders). One
  role per colour (`docs/asset-pipeline.md` § Palette): orange is the main action and
  the selection, nothing else. Operating manual in `docs/asset-pipeline.md`.
- **All game logic lives in Rust, and only there** — the interface renders what the
  backend sends and forwards the player's intents; it decides nothing, derives no game
  figure and holds no game state (`docs/frontend-rules.md` F29). **Non-negotiable.**
- **Domain stays pure** — no `tauri`, no `tokio`, no I/O, no async, no `serde_json`
  inside `domain/` folders. They live with the world in `crates/engine/`, built from
  neither Tauri nor tokio; the running game is `crates/runtime/`, without Tauri. **Non-negotiable.**

Rationale: `ARCHITECTURE.md` § Locked decisions. A new project-level decision is
recorded there.

## Where things are

| Question                            | Answer in                             |
| ----------------------------------- | ------------------------------------- |
| What is V0, and what is left of it? | `docs/v0-scope.md`, `feature` issues  |
| What is owed or known to be odd?    | `bug` and `task` issues               |
| What should change in how we work?  | `batch-audit` issues, `flow` tasks    |
| How does work move?                 | `docs/workflow.md`, `docs/loop.md`    |
| How is a commit written?            | `docs/commit-rules.md`                |
| What does the code look like _now_? | `ARCHITECTURE.md`                     |
| Where does this code live (target)? | `docs/repo-layout.md`                 |
| What is each entity?                | `docs/codex/`                         |
| What are the business rules?        | `docs/spec/` (+ `docs/spec-index.md`) |
| What is the story, and its world?   | `SpaceTycoon-story` (private)         |
| What is on the wire?                | `docs/contracts/`                     |
| What is each skill and script for?  | `docs/agentic-setup.md`               |
| How do I make a sprite?             | `docs/asset-pipeline.md`              |

- **Before implementing**, read the rules for the layers touched — backend
  (`backend-rules.md`, `ddd-reference.md`, `error-model.md`), frontend
  (`frontend-rules.md`, `i18n-rules.md`, `frontend-visual-proof.md`), E2E
  (`e2e-rules.md`), any test (`test_convention.md`), domain modeling (`docs/codex/`,
  `docs/repo-layout.md`). They apply except where `docs/repo-layout.md` tightens them.
- **Spec rules come first**: written and passed through `spec-reviewer` before the
  tests and the code (`docs/loop.md` § 1).
- **After completing**, update the source docs in the same pull request: the contract
  (+ `contract-reviewer`), `ARCHITECTURE.md` when a module appears. `ARCHITECTURE.md`
  § Convention deviations lists what is knowingly off-gold; do not fix those piecemeal.
- **Skills, agents, scripts and hooks**: `docs/agentic-setup.md` says what each one is
  for and what it must never do.
- **Agents**: the reviewer lanes in `docs/loop.md` § 4, run locally until no 🔴;
  `reviewer-security` in `release-sweep` mode before a release; `spec-reviewer` on
  the draft of the rules; `spec-checker` before closing an issue with spec rules;
  `contract-reviewer` when a contract changes.
- **Task tracking**: `TaskCreate` / `TaskUpdate` for any task of more than one file or
  step.

## Commands

- `just dev` · `just check` (lint, format) · `just check-full` (tests, build, lint) ·
  `just format` · `just generate-types` · `just coverage` · `just patch-coverage` (before
  the first push of a code change).
- Godot: `just dev-godot` (the game in `godot/`) · `just test-godot` (its scripts and
  tests, without a window) · `just package-godot` (the Linux package, in `build/godot/`);
  Godot is fetched on first use.
- Inner loop: `just test-rust [filter]` · `just test-fe [path]` · `just visual-proof [states]`
  (the committed preview, state by state) · `just e2e` (the built game, driven through its
  real window).
- `just arch-check` (A1: no game decision in the interface; `--write-allowlist` only
  lowers the frozen counts) · `just rule-homes` (one home per rule ID, one line per
  piece of the setup) · `just test-scripts` · `just flow-pin <tag>` (moves the pin of
  daneel's flow and installs it).
- `/flow:plan-batch` (where the board stands) · `/run-batch` (the approved batch, on the
  owner's launch) · `/run-entry [#123]` (one ticket, to its merge) · `just merge` (refuses until every check
  is green; folds `fixup!` commits).
- Release, on the owner's word: `docs/workflow.md` § 4 (sweep, `/dep-audit`,
  `just release -y`); the owner publishes the draft with `just publish-release`.

## Standards

- **Concise by default** — each fact once, in the fewest words that keep it verifiable.
  A pull request body is under 20 lines.
- **Commits** — `docs/commit-rules.md`: conventional, title only; `feat` / `fix` titles
  are player-facing changelog lines.
- **Style** — React 19 (function components, colocated hooks); Rust traits for
  repositories; pure functions for presenters.
- **Lints** — Oxlint + Biome (frontend), Clippy + rustfmt (backend), `tsc --noEmit`. All
  must pass.
- **Documentation language** — English.
- **No spoilers** — this repository is public: issues, commits, pull requests, documents and
  sample data speak of the story's mechanics only, never of what happens in it.
