# SpaceTycoon

2D interplanetary transport tycoon. Tauri 2 + Svelte 5 + PixiJS + Rust,
scaffolded with [claude-kit](https://github.com/phileggel/claude-kit) —
Svelte branch, pinned via `.claude/kit.config.json`.

> **This is a game project, not a CRUD app.** Several kit defaults are
> tightened — read `docs/roadmap.md` and `docs/repo-layout.md` before
> writing code.

---

## Status

**Pre-V0** — no application code yet. Open deliverables live in
`docs/roadmap.md` § _Pre-V0 deliverables_. When V0 ships, this section
becomes a one-line summary of the running loop.

---

## Locked decisions

Surfaced here for orientation; rationale lives in `docs/roadmap.md`.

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

---

## Layout

Backend follows the **gold layout** (claude-kit issues
[#16](https://github.com/phileggel/claude-kit/issues/16),
[#17](https://github.com/phileggel/claude-kit/issues/17),
[#18](https://github.com/phileggel/claude-kit/issues/18),
[#19](https://github.com/phileggel/claude-kit/issues/19); landed
upstream as `docs/backend-rules.md` B0 in v4.4): `shared/` + per-BC
`domain/` / `application/` / `infrastructure/` folders.

`docs/repo-layout.md` remains the canonical spec for project-specific
tightening (e.g. pure domain crate). Frontend follows
`docs/frontend-rules.md` F1, plus the top-level `src/` buckets
(`features/`, `shell/`, `ui/`, `infra/`) — see `docs/repo-layout.md`
for the project-specific layout.

---

## Source of truth

| Question                     | Answer in                |
| ---------------------------- | ------------------------ |
| What's V0 / what's deferred? | `docs/roadmap.md`        |
| Where does this code live?   | `docs/repo-layout.md`    |
| What is each entity?         | `docs/codex/`            |
| How do I make a sprite?      | `docs/asset-pipeline.md` |
| What does the kit ship?      | `.claude/kit-tools.md`   |
| What kit version are we on?  | `.claude/kit-version.md` |

Kit-shipped convention docs (`docs/backend-rules.md`,
`docs/frontend-rules.md`, `docs/ddd-reference.md`, `docs/i18n-rules.md`,
`docs/test_convention.md`, `docs/e2e-rules.md`) still apply except where
explicitly tightened by `docs/repo-layout.md`.

---

## Workflow

Follows the kit flow: **spec → contract → plan → test-first → verify**.

- Task start: `/start [scope]`
- Cold-session triage: `/whats-next`
- Decisions: edit `docs/roadmap.md` directly (no separate ADR / decisions
  log).

Documentation language is **English**.

---

## Updating the kit

```bash
just sync-kit                          # latest release on the pinned stream
just sync-kit svelte-v0.1.1+4.5.2      # pin to a specific tag (Svelte stream)
```

`.claude/kit.config.json` selects the tag stream (`svelte-v*` vs `v*`).
The bootstrap (`scripts/sync-config.sh`) self-updates from the kit when
upstream changes; review the diff after each sync.
