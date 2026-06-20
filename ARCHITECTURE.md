# Architecture — current state

Snapshot of the **shipped code** as of 2026-06-20. Describes what the
codebase **actually is right now**, not what it will be. For target
layout and gold standard, see [`docs/repo-layout.md`](docs/repo-layout.md)
and [`docs/backend-rules.md`](docs/backend-rules.md). For locked
decisions, see [`docs/roadmap.md`](docs/roadmap.md).

This document is updated whenever a new module / file / data-flow
boundary lands. Doc-only edits (refining wording without changing the
code state) do not require an entry.

---

## Status

**Pre-V0 — manual-tick prototype running the Earth↔Station ship line.**
A user-driven "advance tick" button shuttles a ferry along a **Line**
(a cyclic itinerary of routes) on the Earth↔Station loop. The player
assigns the ship to a Line once; it auto-shuttles
(`Loading → InTransit → arrive(+reward) → Loading …`) until unassigned.
Four Tauri commands wired. No persistence, no real-time scheduler.

What works end-to-end:

- Boot loads `assets/data/v0_world.json` (bodies, routes, **lines**, ship)
- FE calls `get_world_snapshot` — renders bodies, ship cycle status, and
  per-**line** assign buttons (disabled with a reason when ineligible)
- FE calls `assign_ship_to_line` / `unassign_ship` (the `logistics` BC);
  per-route assignment was removed
- FE calls `advance_tick`: in-transit ships advance; on arrival they earn
  the journey reward and auto-continue to the line's next leg (the two
  tick passes preserve one state-step per tick)
- Tier ladder `ferry < lunar < …`: a line's required tier is the highest
  `min_tier` across its legs. The shipped line is ferry-only.

The `logistics` BC is the first populated beyond `cartography`/`economy`:
it owns the `Line` aggregate + the first typed `{BC}Error`
(`LogisticsError`), with a `TickWorldError` use-case composite at the
command boundary. World state moved from `Mutex` to `RwLock`.

What's missing for V0: real-time tick scheduler, save/load, economy
(stockpiles + prices + closed loop), `fleet` BC split, multi-class fleet.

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
│   ├── logistics/                      # ★ Line aggregate + assignment
│   │   ├── domain/line.rs              # Line VO (id, name, route_ids) + validation
│   │   ├── application/error.rs        # LogisticsError (first typed {BC}Error)
│   │   ├── application/eligibility.rs  # EligibilityBlocker + LineEligibility (projection)
│   │   └── mod.rs                      # re-exports Line, LogisticsError, …
│   └── mod.rs
└── use_cases/
    ├── load_game/mod.rs                # empty stub
    ├── save_game/mod.rs                # empty stub
    ├── tick_world/                     # ★ the one populated path
    │   ├── api.rs                      # 4 Tauri commands + TickWorldState (RwLock)
    │   ├── error.rs                    # TickWorldError use-case composite
    │   ├── orchestrator.rs             # thin: delegates to World methods
    │   ├── world.rs                    # World aggregate + Body/Route/Ship/ShipState/Line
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

All four commands return `WorldSnapshot` — the world (tick, credits,
bodies, routes, ships, **lines**) plus precomputed per-**line**
eligibility for the V0 player ship (`ship1`). The FE consumes
eligibility directly; no FE-side rule mirroring. Credits accumulate at
`JOURNEY_REWARD` on each line-arrival.

| Command               | Arguments                            | Returns                                 | Purpose                                                       |
| --------------------- | ------------------------------------ | --------------------------------------- | ------------------------------------------------------------- |
| `get_world_snapshot`  | —                                    | `WorldSnapshot` / `Err(String)`         | Read current state + line eligibilities                       |
| `assign_ship_to_line` | `ship_id: String`, `line_id: String` | `WorldSnapshot` / `Err(TickWorldError)` | Start shuttling a Line. Rejects on tier / busy / not-at-stop. |
| `unassign_ship`       | `ship_id: String`                    | `WorldSnapshot` / `Err(TickWorldError)` | Stop shuttling (finish current leg, then park).               |
| `advance_tick`        | —                                    | `WorldSnapshot` / `Err(String)`         | Step the world one logical tick (auto-shuttle progression).   |

> The two new logistics commands return the typed `TickWorldError`
> composite (`LogisticsError` + a use-case catch-all); `get_world_snapshot`
> / `advance_tick` still return `Result<_, String>` (pre-typed-error debt,
> see `docs/techdebt.md`).

State is held in `TickWorldState { world: RwLock<World> }`, registered
via `tauri::Builder::manage`. Reads take a shared lock, mutations
exclusive. A single global lock over the whole world is a placeholder —
proper concurrency lands with the real-time scheduler (`docs/techdebt.md`).

### Backend dependencies

- `anyhow` for the tick-world boot/read paths; the `logistics` BC uses a
  typed `LogisticsError` (first per-BC error) + `thiserror`
- `serde` + `serde_json` for the world snapshot (returned to FE as JSON)
- `tauri` 2 for the command shell
- `tracing-subscriber` for logging
- No tokio, no sqlx, no async — locked decision

---

## Frontend — `src/`

### Module layout (actual)

```
src/
├── App.tsx                             # ★ entry composer: <Shell><Main /></Shell>
├── bindings.ts                         # generated by Specta — do not edit by hand
├── main.tsx                            # React 19 createRoot(root).render(<App />)
├── index.html (project root)           # standard Vite entry
├── features/
│   ├── shell/
│   │   └── Shell.tsx                   # layout wrapper (one content slot via children prop)
│   ├── main/
│   │   ├── Main.tsx                    # ★ the manual-tick page UI (dumb-ish — reads from useMainState)
│   │   ├── useMainState.ts             # useMainState hook + pure display presenters
│   │   ├── useMainState.test.ts        # ★ hook + presenter suite (22 tests)
│   │   └── Main.integration.test.tsx   # ★ component suite (9 tests, testing-library/react)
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

- **`App.tsx`** (root) — ~10-line entry composer. Imports `Shell`
  and `Main`, renders `<Shell><Main /></Shell>`. Zero state, zero
  domain logic, zero Tauri.
- **`features/shell/Shell.tsx`** — pure layout wrapper. Accepts a
  `children` prop and renders the page chrome (full-bleed `<main>` with
  the deep-navy background). No state. Re-targetable when a real shell
  (nav, status bar) lands.
- **`features/main/Main.tsx`** — the manual-tick page. Calls
  `useMainState()`, runs `refresh()` in a mount `useEffect`, renders
  bodies / ship cycle status / **lines** / progress, wires button
  handlers to `tick()` / `assignToLine(...)` / `unassign(...)`. Reads
  line eligibility via `eligibilityFor(world, line.id)` — no FE-side
  rule mirroring.
- **`features/main/useMainState.ts`** — `useMainState` hook. Owns
  `useState` for `world` / `errorMessage` / `isBusy`; exposes `refresh()`,
  `tick()`, `assignToLine()`, `unassign()` actions over the gateway. Pure
  display presenters (`bodyName`, `routeName`, `lineName`, `shipStatus`,
  `blockerReason` (pure code→key presenter, F27), `blockerParams`,
  `eligibilityFor`) are standalone functions in the same module — they
  do lookups + i18n only. **No tier ladder, no `canAssign`, no rule
  predicates** — all such checks live BE-side and surface via the
  `line_eligibilities` array on every snapshot.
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

- `react` ^19, `react-dom` ^19, `@vitejs/plugin-react` ^4
- `tailwindcss` ^4 via `@tailwindcss/vite`
- `@tauri-apps/api` for the `invoke` bridge
- `vitest` ^2 + `@testing-library/react` ^16 for the FE suite
- `tsc --noEmit` for type checking
- `oxlint` + `@biomejs/biome` for lint/format
- No state library (no Zustand, no nanostores) — local `useState` hooks
  only, added when a real cross-component reactive boundary appears

### Data flow

```
┌─────────────────────┐
│  Main.tsx           │  ← user clicks "Advance Tick"
│  onClick={tick}     │
└─────────┬───────────┘
          │
          ▼
┌─────────────────────┐
│  useMainState.tick()│  ← features/main/useMainState.ts
│  (sets isBusy,      │     useCallback action on the hook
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
│  useMainState.world │  ← useState updated; Main.tsx re-renders
└─────────────────────┘
```

---

## Static data — `assets/data/`

| File            | Loaded by                                                      | Purpose                                                                                               |
| --------------- | -------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `v0_world.json` | `use_cases::tick_world::load_initial_world` via `include_str!` | Earth + Earth Space Station, 2 routes (Earth↔Station ferry, both directions), one ferry ship at Earth |

`include_str!` bakes the seed at compile time. When persistence
lands, the runtime save format diverges from this seed (seed = factory
default; saves = mutated state).

---

## Convention deviations from gold (today)

These are **knowingly off-gold** and tracked here so future sessions
don't try to "fix" them piecemeal. They land properly when the
matching spec runs.

| Deviation                                                                        | Gold target                                                 | Trigger to fix                                                |
| -------------------------------------------------------------------------------- | ----------------------------------------------------------- | ------------------------------------------------------------- |
| Fleet types (`Ship`, `ShipState`) still in `use_cases/tick_world/world.rs`       | `context/fleet/domain/`                                     | First fleet spec via `/spec-writer`                           |
| `anyhow`/`String` errors on `get_world_snapshot` + `advance_tick`                | Typed errors per kit T3 + ddd-reference (done in logistics) | Migrate the tick read commands to `TickWorldError` (techdebt) |
| Display presenters live in `useMainState.ts` (no separate `shared/presenter.ts`) | Pure `shared/presenter.ts` for error/i18n mapping (kit F27) | First cross-page presenter need (e.g. shared error pipeline)  |
| Empty BC stub (`fleet`) — `cartography`, `economy`, `logistics` populated        | Each BC owns its layered subtree                            | First fleet spec                                              |
| Tier strings (`"ferry"` etc.) instead of an enum                                 | Rust `enum Tier { Ferry, Lunar, … }` with `Ord`             | First fleet spec                                              |
| `ship.class` = tier string (one-to-one)                                          | Distinct `ShipClass` (`ferry_mk1`) with `tier` attribute    | When a second class lands (`ferry_mk2`, `lunar_mk1`, …)       |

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
- **Active prototype code** → `src-tauri/src/use_cases/tick_world/`, `src/App.tsx`
