# Roadmap — Space Tycoon

> **V0 focus.** Minimal Earth ↔ Moon transport loop. Anything beyond V0
> is intentionally out of scope until V0 ships and is judged.

---

## Vision

2D interplanetary transport tycoon — _"Transport Tycoon light, in space"_.
V0 proves one ship moving one resource between two bodies on a closed
economic loop.

**Setting**: near-future. Chemical shuttles handle the gravity well
(surface ↔ low orbit). High-thrust ferries handle deep-space legs
(orbit ↔ Moon ↔ planets …). The **Earth Space Station** is the
transfer node between the two regimes — atmospheric craft can't reach
the Moon, vacuum-only ferries can't land on Earth. Ship **classes**
are tiered: `ferry < lunar < planetar < system < intergalactic`;
progression = unlocking the next tier.

---

## V0 scope

| In                                  | Out (deferred)                    |
| ----------------------------------- | --------------------------------- |
| Earth ↔ Moon, two bodies            | Solar / interstellar              |
| One ship                            | Fleet, ship classes               |
| One resource                        | Multiple resources                |
| One route, manual assign            | Automation, contracts             |
| Closed economic loop (price ↔ flow) | Markets, supply/demand simulation |
| Raw UI (functional, ugly OK)        | Polish, art passes, animations    |
| Save / load                         | Multi-slot UX, cloud sync         |
| Pause / play                        | Variable speed                    |

V0 is "the loop runs and you can save it". Nothing else.

---

## Bounded contexts (V0)

| Context       | Scope                                             |
| ------------- | ------------------------------------------------- |
| `cartography` | Two bodies, one route                             |
| `fleet`       | One ship, basic state machine (idle / in transit) |
| `logistics`   | Manual route assignment                           |
| `economy`     | One resource, two prices, naive equilibrium       |

Slicing is provisional — merge / split / rename as modeling reveals
what these really are.

---

## Stack

- **Backend:** Rust in Tauri 2, DDD architecture.
- **Bridge:** `specta` for typed Rust ↔ TS commands.
- **Frontend:** React 19 + Tailwind v4 + PixiJS (space view + dense UI).
- **Front/back transport:** _Intentional_ Tauri commands (no CRUD), plus
  `app.emit` for tick updates.
- **Domain:** pure — zero Tauri, zero I/O, zero tokio.

---

## Locked decisions

### Time model — discrete tick

Application-layer scheduler advances aggregates each tick. Aggregates
expose `advance(dt) -> Vec<Event>`. Save = aggregate snapshot + tick
counter. **Tick rate locked: 10 Hz logical, render-decoupled** — the
world advances every 100 ms; the render layer interpolates between
snapshots.

### Persistence — JSON, no database

- **In-memory state** lives in a single `World` tree of aggregates held
  by the application layer. No DB at runtime — the tick mutates memory.
- **Save / load:** `serde_json` snapshot of `World` + `version: u32`.
  Atomic write (tempfile + rename) to Tauri's `app_data_dir()`.
  One file per save slot.
- **Static reference data** (resource definitions, etc.): JSON files
  in `assets/data/`, loaded at boot. JSON chosen for Godot/GDExtension
  parity — Godot reads it natively. Same crate (`serde_json`) handles
  save state and reference data.
- **SQLite is not adopted.** The kit's SQL recipes
  (`just migrate`, `just prepare-sqlx`, `just clean-db`,
  `reviewer-sql`) stay dormant. Revisit only if event sourcing or
  partial loads become a real need.

### Asset direction — vector-first duotone

- **UI / resource icons:** Lucide (primary) + game-icons.net (secondary).
  Vendor selected SVGs into `assets/icons/`.
- **Ship sprite:** one game-icons silhouette for the V0 ship.
- **Celestial bodies:** procedural GLSL fragment shader in PixiJS,
  uniforms drive variation. One shader = both Earth and Moon (and any
  body added later).
- **Background:** simple gradient for V0; procedural nebula deferred.
- **No portraits, no station art, no animation in V0.**
- Palette locked: `deep = #0A1628` (navy) + `accent = #FF8C42` (warm
  orange). See `docs/asset-pipeline.md` § Palette.

Operating details: `docs/asset-pipeline.md`.

---

## Godot portability constraint

The `core/domain` crate stays pure: no Tauri, no I/O, no async, no
tokio. This is non-negotiable — it preserves the option to expose the
domain via GDExtension (godot-rust) later if the renderer or shell
changes. Every decision above is compatible with this constraint:

- Tick-based domain → maps trivially to Godot's `_process(delta)`.
- JSON serde → engine-agnostic.
- Procedural shader → portable concept; Godot has its own shader story
  if a swap ever lands.

---

## Pre-V0 deliverables

1. ~~Time-model decision~~ ✅ tick.
2. ~~Asset strategy~~ ✅ vector-first duotone.
3. ~~Persistence strategy~~ ✅ JSON, no DB.
4. ~~Repo layout proposal~~ ✅ `docs/repo-layout.md`.
5. ~~Project `CLAUDE.md`~~ ✅ updated.
6. ~~Palette pick~~ ✅ `#0A1628` / `#FF8C42`.
7. ~~Tick rate pick~~ ✅ 10 Hz, render-decoupled.

**All pre-V0 deliverables resolved.** Next: scaffold the workspace
(`package.json`, `src-tauri/`, `shared/` + `context/` skeleton, theme
tokens) per `docs/repo-layout.md`.

---

## Conventions (intent — refine on real cases)

- **Value objects** for non-anonymous primitives (`Credits`, `Tonnage`,
  `ShipId`, `SystemId`…). Real list emerges from specs.
- **Domain events** on an internal bus, serializable via `specta`.
- **Tauri commands** = business intents (`assign_route`, …), never CRUD.
- **Unit tests** on the domain, **integration tests** on commands.

---

## Workflow

Follows the claude-kit flow: **spec → contract → plan → test-first →
verify** (see `CLAUDE.md` and `.claude/kit-tools.md`).

- Task start: `/start [scope]`
- Cold-session triage: `/whats-next`
- Decisions: edit this file directly.
