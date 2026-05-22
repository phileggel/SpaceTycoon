# Architecture — current state

Snapshot of the **shipped code** as of 2026-05-16. Describes what the
codebase **actually is right now**, not what it will be. For target
layout and gold standard, see [`docs/repo-layout.md`](docs/repo-layout.md)
and [`docs/backend-rules.md`](docs/backend-rules.md). For locked
decisions, see [`docs/roadmap.md`](docs/roadmap.md).

This document is updated whenever a new module / file / data-flow
boundary lands. Doc-only edits (refining wording without changing the
code state) do not require an entry.

---

## Status

**Pre-V0 — manual-tick prototype running with tier-gated routes.** A
user-driven "advance tick" button advances a static world (Earth +
Earth Space Station + Moon, 4 routes, 1 ferry-class ship) through
`Idle → Loading → InTransit → Idle`. Three Tauri commands wired.
Assignment is rejected when the ship's class tier rank < route's
`min_tier` rank. No persistence, no real-time scheduler, no
bounded-context split yet.

What works end-to-end:

- Boot loads `assets/data/v0_world.json` into in-memory state
- FE calls `get_world_snapshot` on mount, renders bodies + ship +
  per-route assign buttons (disabled with reason when ineligible)
- FE calls `assign_ship_to_route` — enters `Loading` at origin
- FE calls `advance_tick`:
  - Ships in `InTransit` advance one tick; arrive at destination when
    `progress_ticks == duration_ticks`
  - Ships in `Loading` transition to `InTransit { progress: 0 }`
  - The two passes run in this order so a freshly-promoted ship does
    NOT also get its progress incremented in the same tick
- Tier ladder: `ferry < lunar < planetar < system < intergalactic`.
  V0 only `ferry` and `lunar` routes ship; the higher tiers are
  reserved in the validator for future content.

What's missing for V0: real-time tick scheduler, save/load, economy
(stockpiles + prices + closed loop), proper BC split per gold layout,
multi-class ship fleet (currently only ferry).

---

## Backend — `src-tauri/src/`

### Module layout (actual)

```
src-tauri/src/
├── lib.rs                              # Tauri Builder wiring + state seed
├── main.rs                             # entry point
├── shared/
│   ├── application/mod.rs              # empty (placeholder)
│   ├── domain/mod.rs                   # empty (Shared Kernel reserved)
│   ├── infrastructure/mod.rs           # empty
│   └── mod.rs
├── context/
│   ├── cartography/                    # ★ first populated BC
│   │   ├── domain/
│   │   │   ├── body.rs                 # Body aggregate (id, name)
│   │   │   ├── route.rs                # Route aggregate (from/to/duration/min_tier)
│   │   │   └── mod.rs
│   │   └── mod.rs                      # re-exports Body, Route
│   ├── economy/
│   │   ├── domain/
│   │   │   ├── credits.rs              # Credits VO + JOURNEY_REWARD const
│   │   │   └── mod.rs
│   │   └── mod.rs                      # re-exports Credits, JOURNEY_REWARD
│   ├── fleet/mod.rs                    # empty BC stub (Ship, ShipState still in use_cases/)
│   ├── logistics/mod.rs                # empty BC stub
│   └── mod.rs
└── use_cases/
    ├── load_game/mod.rs                # empty stub
    ├── save_game/mod.rs                # empty stub
    ├── tick_world/                     # ★ the one populated path
    │   ├── api.rs                      # 3 Tauri commands + TickWorldState
    │   ├── orchestrator.rs             # thin: delegates to World methods
    │   ├── world.rs                    # World aggregate + Body/Route/Ship/ShipState
    │   └── mod.rs
    └── mod.rs
```

### Where domain types currently live

Cartography is migrated (Body + Route in `context/cartography/domain/`).
Fleet types still live in `tick_world/world.rs` as pre-V0 scaffolding;
`World` stays in `use_cases/` as the cross-BC aggregator. The remaining
deviation is the **fleet types**, not the whole world.

| Type        | Current location                         | Target BC     | Target file                                 |
| ----------- | ---------------------------------------- | ------------- | ------------------------------------------- |
| `Body`      | ✅ `context/cartography/domain/body.rs`  | `cartography` | (migrated)                                  |
| `Route`     | ✅ `context/cartography/domain/route.rs` | `cartography` | (migrated)                                  |
| `Ship`      | `use_cases/tick_world/world.rs`          | `fleet`       | `context/fleet/domain/ship.rs`              |
| `ShipState` | `use_cases/tick_world/world.rs`          | `fleet`       | `context/fleet/domain/ship_state.rs`        |
| `World`     | `use_cases/tick_world/world.rs`          | use case      | stays in `use_cases/` (cross-BC aggregator) |

The cartography migration was mechanical (move types, no rules touched).
The fleet migration is deferred to its own PR — likely paired with the
first fleet spec, which is when `ShipClass`/`Tier` value-object work
should land.

### Tauri command surface

Registered in `lib.rs` via `tauri_specta::Builder` returned by
`shared/infrastructure/specta_builder.rs::create_specta_builder()` —
single source of truth for the typed BE↔FE bridge (kit B3). The
builder is consumed by the live Tauri runtime
(`builder.invoke_handler()`) and by the standalone dev binary at
`src-tauri/dev/generate_bindings.rs` (invoked via `just generate-types`,
producing `src/bindings.ts`). Debug builds auto-export bindings on
startup so `just dev` keeps types fresh.

All three commands return `WorldSnapshot` — the world (tick, credits,
bodies, routes, ships) plus precomputed per-route eligibility for the
V0 player ship (`ship1`). The FE consumes eligibility directly; no
FE-side rule mirroring. Credits accumulate at `JOURNEY_REWARD` per
completed journey (InTransit → IdleAtBody transition).

| Command                | Arguments                             | Returns                         | Purpose                                                                                  |
| ---------------------- | ------------------------------------- | ------------------------------- | ---------------------------------------------------------------------------------------- |
| `get_world_snapshot`   | —                                     | `WorldSnapshot`                 | Read current state + eligibilities                                                       |
| `assign_ship_to_route` | `ship_id: String`, `route_id: String` | `WorldSnapshot` / `Err(String)` | Enter `Loading` at origin. Rejects on origin mismatch, tier mismatch, or non-Idle state. |
| `advance_tick`         | —                                     | `WorldSnapshot`                 | Step the world one logical tick (advances InTransit, then promotes Loading)              |

State is held in `TickWorldState { world: Mutex<World> }`, registered
via `tauri::Builder::manage`. Mutex is a placeholder — proper
concurrency primitives land when the real-time scheduler does.

### Backend dependencies

- `anyhow` for error returns (gold says typed errors per BC — current
  prototype uses `anyhow` until the first BC spec defines its
  `*DomainError`)
- `serde` + `serde_json` for the world snapshot (returned to FE as JSON)
- `tauri` 2 for the command shell
- `tracing-subscriber` for logging
- No tokio, no sqlx, no async — locked decision

---

## Frontend — `src/`

### Module layout (actual)

```
src/
├── App.svelte                          # ★ entry composer: <Shell><Main /></Shell>
├── bindings.ts                         # generated by Specta — do not edit by hand
├── main.ts                             # Svelte 5 mount(App, …)
├── app.html → index.html               # standard Vite entry
├── features/
│   ├── shell/
│   │   └── Shell.svelte                # layout wrapper (one content slot via $props children)
│   ├── main/
│   │   ├── Main.svelte                 # ★ the manual-tick page UI (dumb-ish — reads from MainState)
│   │   ├── main.svelte.ts              # class MainState — reactive viewmodel + display helpers
│   │   └── main.svelte.test.ts         # ★ first FE suite (18 tests covering display helpers + actions)
│   ├── ledger/                         # empty stubs
│   ├── routes/                         # empty stubs
│   └── space_view/                     # empty stubs (PixiJS canvas will land here)
├── infra/
│   ├── gateway/
│   │   └── world.ts                    # typed Tauri wrappers (façade over @/bindings)
│   ├── i18n/
│   │   ├── index.ts                    # t(key, params) helper
│   │   └── locales/en.json             # flat key map (domain.component.element)
│   └── logger.ts                       # console facade
├── ui/
│   └── theme.ts                        # palette mirror (hex consts)
└── styles/
    └── index.css                       # Tailwind v4 entry + @theme tokens
```

### Active code paths

- **`App.svelte`** (root) — ~10-line entry composer. Imports `Shell`
  and `Main`, renders `<Shell><Main /></Shell>`. Zero state, zero
  domain logic, zero Tauri.
- **`features/shell/Shell.svelte`** — pure layout wrapper. Accepts
  `{ children }` via `$props()` and renders the page chrome (full-bleed
  `<main>` with the deep-navy background). No state. Re-targetable when
  a real shell (nav, status bar) lands.
- **`features/main/Main.svelte`** — the manual-tick page. Instantiates
  `MainState` in its script block, calls `state.refresh()` on mount,
  renders bodies / ship / routes / progress, wires button handlers to
  `state.tick()` / `state.assign(...)`. Reads route eligibility from
  `state.eligibilityFor(route.id)` — no FE-side rule mirroring.
- **`features/main/main.svelte.ts`** — `class MainState`. Owns `$state`
  for `world` / `errorMessage` / `isBusy`; exposes `refresh()`, `tick()`,
  `assign()` actions over the gateway; display helpers (`bodyName`,
  `routeName`, `shipStatus`, `blockerReason`, `eligibilityFor`) that
  do lookups + i18n only. **No tier ladder, no `canAssign`, no rule
  predicates** — all such checks live BE-side and surface via the
  `route_eligibilities` array on every snapshot.
- **`infra/gateway/world.ts`** — thin façade over `@/bindings`. Imports
  the `commands` object and types, unwraps `Result<T, string>` into a
  `Promise<T>` that throws on error, preserves a stable surface for the
  viewmodel. Source of truth for types is now BE annotations.
- **`bindings.ts`** (root) — Specta-generated TypeScript output (committed).
  Regenerated via `just generate-types`; debug builds also auto-export
  on startup. Edit BE types and re-run to refresh.
- **`infra/i18n/`** — V0 single-locale static lookup. `t(key, params)`
  reads flat keys from `locales/en.json`. Shape stays stable when a
  real runtime (locale switch, Tauri plugin) lands later.
- **`infra/logger.ts`** — `logger.info` etc. with `console.*` sink
  (replaces direct `console.log` per F15).
- **`ui/theme.ts`** — exports `palette.deep` / `palette.accent` hex
  constants; mirrors the `@theme` tokens in `styles/index.css` for
  any code that can't read CSS vars (future PixiJS shaders).

### FE dependencies

- `svelte` ^5, `@sveltejs/vite-plugin-svelte` ^5
- `tailwindcss` ^4 via `@tailwindcss/vite`
- `@tauri-apps/api` for the `invoke` bridge
- `vitest` ^2 (no tests yet; `--passWithNoTests` flag in `package.json`)
- `svelte-check` ^4 for type checking
- `oxlint` + `@biomejs/biome` for lint/format
- No state library (no Zustand, no nanostores) — Svelte 5 runes only,
  added when a real cross-component reactive boundary appears

### Data flow

```
┌─────────────────────┐
│  Main.svelte        │  ← user clicks "Advance Tick"
│  onclick={state.tick}│
└─────────┬───────────┘
          │
          ▼
┌─────────────────────┐
│  MainState.tick()   │  ← features/main/main.svelte.ts
│  (sets isBusy,      │     class method on the viewmodel
│   awaits cmd)       │
└─────────┬───────────┘
          │
          ▼
┌─────────────────────┐
│  gateway/world.ts   │  ← infra/gateway/world.ts
│  advanceTick()      │     calls commands.advanceTick(), unwraps Result
└─────────┬───────────┘
          │
          ▼ (Tauri IPC via Specta)
┌─────────────────────┐
│  api.rs             │  ← #[tauri::command] #[specta::specta] advance_tick
│  (locks mutex)      │     reads TickWorldState
└─────────┬───────────┘
          │
          ▼
┌─────────────────────┐
│  orchestrator.rs    │  ← advance_tick + snapshot(world) for ship1
│  -> WorldSnapshot   │
└─────────┬───────────┘
          │
          ▼
┌─────────────────────┐
│  world.rs           │  ← World::advance_tick + snapshot_for_ship
│  (mutates state)    │     returns WorldSnapshot incl. eligibilities
└─────────┬───────────┘
          │
          ▼ (serde_json over IPC)
┌─────────────────────┐
│  MainState.world    │  ← reactive $state updated; Main.svelte re-renders
└─────────────────────┘
```

---

## Static data — `assets/data/`

| File            | Loaded by                                                      | Purpose                                                                                                         |
| --------------- | -------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| `v0_world.json` | `use_cases::tick_world::load_initial_world` via `include_str!` | Earth + Earth Space Station + Moon, 4 routes (Earth↔Station ferry, Station↔Moon lunar), one ferry ship at Earth |

`include_str!` bakes the seed at compile time. When persistence
lands, the runtime save format diverges from this seed (seed = factory
default; saves = mutated state).

---

## Convention deviations from gold (today)

These are **knowingly off-gold** and tracked here so future sessions
don't try to "fix" them piecemeal. They land properly when the
matching spec runs.

| Deviation                                                                       | Gold target                                              | Trigger to fix                                               |
| ------------------------------------------------------------------------------- | -------------------------------------------------------- | ------------------------------------------------------------ |
| Fleet types (`Ship`, `ShipState`) still in `use_cases/tick_world/world.rs`      | `context/fleet/domain/`                                  | First fleet spec via `/spec-writer`                          |
| `anyhow` errors, not per-BC `*DomainError`                                      | Typed errors per kit T3 + ddd-reference                  | First BC spec                                                |
| Display helpers live on `MainState` (no separate `presenter.ts`)                | Pure `presenter.ts` for error/i18n mapping (kit F27)     | First cross-page presenter need (e.g. shared error pipeline) |
| FE test coverage limited to `MainState` (18 tests, no component)                | Vitest + testing-library/svelte component coverage       | First Main.svelte feature with non-trivial DOM behavior      |
| Empty BC stubs (`fleet`, `logistics`) — `cartography` and `economy` populated   | Each BC owns its layered subtree                         | First spec for each remaining BC                             |
| Tier strings (`"ferry"` etc.) instead of an enum                                | Rust `enum Tier { Ferry, Lunar, … }` with `Ord`          | First fleet spec                                             |
| `ship.class` = tier string (one-to-one)                                         | Distinct `ShipClass` (`ferry_mk1`) with `tier` attribute | When a second class lands (`ferry_mk2`, `lunar_mk1`, …)      |

Each item is intentional **scaffolding**, not technical debt — the
prototype proved the loop runs end-to-end and unblocked design
conversations. The migration happens **with** the spec workflow, not
ahead of it.

---

## What lives where (one-liner index)

- **Game rules / locked decisions** → `docs/roadmap.md`
- **Code layout target** → `docs/repo-layout.md`
- **Per-entity reference (target shape, fields, owner BC)** → `docs/codex/`
- **Current code state** (this file) → `ARCHITECTURE.md`
- **Kit-shipped conventions** → `docs/backend-rules.md`, `docs/frontend-rules.md`, etc.
- **Active prototype code** → `src-tauri/src/use_cases/tick_world/`, `src/shell/App.svelte`
