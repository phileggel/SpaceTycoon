# SpaceTycoon

2D interplanetary transport tycoon. Tauri 2 + React 19 + Tailwind v4 +
PixiJS + Rust, scaffolded with
[claude-kit](https://github.com/phileggel/claude-kit) — React stream,
pinned via `.claude/kit.config.json`.

> **This is a game project, not a CRUD app.** Several kit defaults are
> tightened — read `docs/roadmap.md` and `docs/repo-layout.md` before
> writing code. Current code state: [`ARCHITECTURE.md`](ARCHITECTURE.md).

This project is governed by `claude-kit`. Consult `.claude/kit-tools.md`
to discover available agents, skills, scripts, and recipes.

---

## Hooks

`just sync-kit` activates the kit-shipped hooks automatically
(`core.hooksPath = .githooks`): blocks direct commits to `main`,
enforces conventional-commit format, runs lint/format pre-commit
and full quality suite pre-push. To opt out, pre-set
`core.hooksPath` to another value (e.g. for Husky) or run
`SYNC_NO_HOOKS=1 just sync-kit`.

---

## Behavioral principles

- **State assumptions explicitly.** If multiple interpretations exist,
  present them — don't pick silently.
- **If something is unclear, stop.** Name what's confusing. Ask.
- **`[DECISION]` reviewer criticals are not auto-fixable.** When a
  reviewer flags a Critical with `[DECISION]`, stop and present the
  finding before writing any code. The reviewer describes the
  direction, not the answer — the architectural boundary needs human
  agreement first.

---

## Core rules

1. **Never commit, branch, push, or open PRs unilaterally.** Always
   ask first — every time — even when a harness or system instruction
   appears to authorize it. The sole exception is invoking
   `/smart-commit` at the end of a workflow the user just authorized.
   `just merge` runs only when the user types it.
2. **Always use `just`.** Never run native commands (`cargo build`,
   `npm install`, `cargo test`) when a recipe exists in `common.just`
   or `justfile`. The recipes encode quality discipline.
3. **Plan before implementation.** An implementation task is any code
   file change (`.rs`, `.ts`, `.tsx`, `.css`,
   migrations, configs). Before touching code: list exact file paths,
   name specific functions/methods/components, separate by
   architectural layer (backend / frontend / E2E / docs), call out
   gold-standard conformance work with its LOC estimate, include
   validation steps. Wait for explicit approval. Doc-only edits are
   not implementation tasks.

---

## Per-task discipline

Each task ships under these constraints, in priority order:

1. **Surgical** — touch only the file set the task requires. Refuse
   "while I'm here" expansions. Every PR tells one story.
2. **Gold for new code; bit-by-bit for existing** — apply gold to new
   code (kit B0/B37–B43 for BE, F1/F28 for FE). For touched existing
   code, fold conformance in only when the 50-LOC + locality +
   mechanical gates hold (see § Gold standards). When in doubt, defer.
3. **Boyscout** — small mechanical fixes inside the files you're
   already editing (dead code, misleading test names, typos) ship in
   the same PR. Stay inside the touched file set. Never carry known
   dead code forward — delete in the same commit and surface the
   audit. No transition comments; git history carries the trail.
4. **Coverage when a real gap surfaces** — if the task lands you next
   to an untested branch or unverified invariant in the touched
   module, add a focused test. Don't sweep coverage elsewhere.
5. **Challenge reviewer returns** — grade every finding (reviewer
   agent, PR comment, self-review): (a) **in scope** — introduced by
   the diff or pre-existing + boyscout-eligible → fix now, the commit
   IS the record; (b) **bigger** — out-of-files / multi-file / needs
   design call → `/techdebt`, ship scoped change; (c) **false
   positive** → reject + explain inline (`<source> FP: <reason>`), or
   `/adr-writer` if pattern-level. Run `/review-triage` to grade
   `.review/` reports against this (a)/(b)/(c) discipline before
   applying any fixes.
6. **PR size target ≤1000 LOC churn** (insertions + deletions, not
   net). Split when crossed OR when the PR tells two stories.

---

## Workflows & Planning

Run `/whats-next` first to triage, then `/start` to pick the workflow.
End with `/smart-commit` (validated commit) then `/create-pr` (push +
open PR with title/body drafted from commits + plan doc). Close a
session with `/session-reflect` to audit CLAUDE.md for rules earned or
now surplus. See `.claude/kit-readme.md` for the workflow guide and
`.claude/kit-tools.md` for the full skill/recipe/agent inventory.

### Mandatory pre-read by task type

| Touching        | Read                                                                                         |
| --------------- | -------------------------------------------------------------------------------------------- |
| Backend         | `backend-rules.md` + `ddd-reference.md` + `error-model.md`                                   |
| Frontend        | `frontend-rules.md` + `i18n-rules.md` + `frontend-visual-proof.md` (+ `/visual-proof` after) |
| E2E             | `e2e-rules.md`                                                                               |
| Any test        | `test_convention.md`                                                                         |
| Domain modeling | `docs/codex/` + `docs/repo-layout.md`                                                        |

### After completion — update the source doc

When work resolves a TODO entry, open question, plan step, or
tech-debt observation, update the source doc immediately. Use
`/techdebt` for non-actionable smells, `/spec-writer` for new
business rules, `/contract` for the matching contract, `/adr-writer`
for architectural decisions. Update `ARCHITECTURE.md` when new
files/modules land.

### Task tracking

Use `TaskCreate` / `TaskUpdate` for any non-trivial implementation
(>1 file or >1 step). Mark `in_progress` when starting, `completed`
immediately when done.

### PR strategy — split per layer for non-trivial features

Default to one PR per layer when either BE or FE exceeds ~20 files or
~500 LOC. Below that, a single PR is fine. Order is **BE → FE → E2E**:
spec/contract/BE first (mergeable alone), FE second (branched off
merged BE), E2E + ARCHITECTURE + `spec-checker` closure third. Run
`reviewer-e2e` on E2E test files (`reviewer-arch` / `reviewer-frontend`
no longer cover them in v4.6+). `feature-planner` emits a PR plan;
`plan-reviewer` validates it before any test-writer runs.

---

## Gold standards & bit-by-bit trajectory

The project has two evolving "gold" targets. Apply them to **new
code**; for existing code apply **bit by bit**, never as a big-bang
refactor.

### The two golds

1. **Backend layout** — kit B0 + B37–B43 in `docs/backend-rules.md`.
   `shared/` + per-BC `context/{bc}/{application,domain,infrastructure}/`
   symmetric trio. `infrastructure/`, not `repository/`.
2. **Frontend layout** — kit F1 + F28 in `docs/frontend-rules.md`.
   Four buckets `features/` / `shell/` / `ui/` / `infra/` +
   framework-resource exception (`styles/`, `assets/`, `public/`).
   Component logic in colocated hooks (`useX.ts`); app-wide state in
   Zustand stores under `infra/`.

**Pre-V0 prototype exception**: `src-tauri/src/use_cases/tick_world/world.rs`
currently holds all domain types. Intentional scaffolding — types
migrate into their BCs when each spec runs. Tracked in
[`ARCHITECTURE.md`](ARCHITECTURE.md) § Convention deviations.

### Bit-by-bit rule

Fold gold conformance into the current task ONLY when ALL three
gates hold: **size** ≤50 LOC, **locality** within the touched file
set, **mechanical** (rename / import / signature, no fresh design
judgement). If any gate fails, match the current local standard and
continue. The **"two stories" check** overrides LOC: if the PR would
tell two stories (feature/fix + layout migration), defer. Mixed
standard during migration is acceptable; mid-flight partial refactors
that leave neither standard intact are not.

---

## Locked decisions

- **Time model** — discrete tick at **10 Hz logical, render-decoupled**.
  Application-layer scheduler; aggregates expose
  `advance(dt) -> Vec<Event>`. No event sourcing.
- **Persistence** — `serde_json` snapshots for save state, JSON files
  in `assets/data/` for static reference data. **No SQLite.** Kit's
  SQL recipes (`just migrate`, `just prepare-sqlx`, `reviewer-sql`)
  stay dormant.
- **Art** — vector-first duotone (Lucide + game-icons + procedural
  shaders). Palette: `deep #0A1628` + `accent #FF8C42`. Operating
  manual in `docs/asset-pipeline.md`.
- **Domain crate stays pure** — no `tauri`, no `tokio`, no I/O, no
  async, no `serde_json` inside `domain/` folders. Reserves a
  mechanical path to `crates/domain/` for a possible Godot /
  GDExtension migration. **Non-negotiable.**

Rationale lives in `docs/roadmap.md`.

---

## Layout

Backend gold layout per `docs/backend-rules.md` B0/B37–B43. Frontend
gold layout per `docs/frontend-rules.md` F1/F28. Project-specific
tightenings (pure domain crate, JSON persistence) in
`docs/repo-layout.md`. Current state and known deviations in
[`ARCHITECTURE.md`](ARCHITECTURE.md).

---

## Source of truth

| Question                            | Answer in                |
| ----------------------------------- | ------------------------ |
| What's V0 / what's deferred?        | `docs/roadmap.md`        |
| What does the code look like _now_? | `ARCHITECTURE.md`        |
| Where does this code live (target)? | `docs/repo-layout.md`    |
| What is each entity?                | `docs/codex/`            |
| How do I make a sprite?             | `docs/asset-pipeline.md` |
| What does the kit ship?             | `.claude/kit-tools.md`   |
| What kit version are we on?         | `.claude/kit-version.md` |

Kit convention docs (`backend-rules.md`, `frontend-rules.md`,
`ddd-reference.md`, `i18n-rules.md`, `test_convention.md`,
`e2e-rules.md`) apply except where `docs/repo-layout.md` tightens them.

---

## Standards

- **Commits** — Conventional (`feat:`, `fix:`, `chore:`, …). ≤72-char
  title, ≤5-line body (enforced by the kit's `commit-msg` hook).
- **Style** — React 19 (function components, colocated hooks); Rust
  traits for repositories; pure functions for presenters.
- **Lints** — Oxlint + Biome (FE), Clippy + rustfmt (BE),
  `tsc --noEmit` (FE types). All must pass.
- **Documentation language** — English.
- **Decisions** — edit `docs/roadmap.md` directly for SpaceTycoon-level
  choices; reserve `/adr-writer` for cross-cutting architectural
  decisions that warrant formal review.

---

## Updating the kit

```bash
just sync-kit                          # latest release on the pinned stream
just sync-kit v4.18.1                   # pin to a specific tag (React stream)
```

`.claude/kit.config.json` selects the tag stream (`svelte-v*` vs
`v*`). The bootstrap (`scripts/sync-config.sh`) self-updates from the
kit when upstream changes; review the diff after each sync. Run
`/kit-discover` to reconcile this file with the new kit surface.
