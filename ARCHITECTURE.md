# Architecture — current state

Snapshot of the **shipped code** as of 2026-06-28. Describes what the
codebase **actually is right now**, not what it will be. For target
layout and gold standard, see [`docs/repo-layout.md`](docs/repo-layout.md)
and [`docs/backend-rules.md`](docs/backend-rules.md). Locked
decisions are at the end of this file; what V0 still lacks is in
[`docs/v0-scope.md`](docs/v0-scope.md).

This document is updated whenever a new module / file / data-flow
boundary lands. Doc-only edits (refining wording without changing the
code state) do not require an entry.

---

## Status

**Pre-V0 — auto-ticking prototype running the Earth↔Station ship line.**
A speed control (pause / slow / medium / fast) sets the cadence of a
**backend scheduler** that drives the world clock; each applied tick (and
each mutation) publishes the resulting world to the FE over a
`world-updated` event. A ferry shuttles along a **Line** (a cyclic
itinerary of routes) on the Earth↔Station loop: the player assigns the
ship once and it auto-shuttles
(`Loading → InTransit → arrive(+reward) → Loading …`) until unassigned.
The player can also **build** ships (engine + payload) and **scrap** them.
Twelve Tauri commands wired. One save slot, written by hand. The engine model is specified
in `docs/spec/engine.md` (ENG).

What works end-to-end:

- Boot loads `assets/data/v0_world.json` (bodies, routes, **lines**, ship)
- FE calls `get_world_snapshot` — a **PixiJS map** (`features/space_view`)
  draws bodies, routes, and the ship gliding along its leg (at a steady
  pace between ticks); below it, each ship's cycle status and, on an idle ship, one
  assign button per **line** (disabled with a reason when ineligible)
- FE calls `assign_ship_to_line` / `unassign_ship` (the `logistics` BC);
  per-route assignment was removed
- The backend scheduler ticks at the selected speed; in-transit ships
  advance; on arrival they earn a size-scaled fare (net of per-tick
  maintenance + per-leg fuel) and auto-continue to the line's next leg
  (the tick passes preserve one state-step per tick). The resulting world
  is pushed to the FE via the `world-updated` event
- Capabilities: a ship has those its engine gives, a route says those it
  `requires`, a line needs those of all its legs. The world ships two lines: the
  Earth–Station shuttle needs `atmospheric`, the Station–Moon run `deep-space`;
  a ship whose engine does not give `atmospheric` is delivered at the station,
  and a world without Earth or the station does not start.

The `fleet` BC (Ship aggregate, build/scrap, `FleetError`, and the
balance-driven operating economy) and `logistics` (the `Line` aggregate +
`LogisticsError`) are both populated, with a `TickWorldError` use-case
composite at the command boundary. The `Capability` enum they and
`cartography` share sits in the shared kernel (`shared/domain/`). World state
is owned by a single actor task fed by a FIFO command queue (no lock).

The ship builder ships end-to-end: the `shipyard` feature's inline
`BuilderPanel` previews a candidate (engine + payload) and builds it; the
fleet list shows each ship's blocks + age with a confirm-gated scrap.

The game is saved by hand to a single slot and loaded back, paused
(`docs/spec/save-game.md`).

One resource, water ice, trades at the three bodies: each holds a stock
and a price inverse to it, and a freighter earns the price difference of
what it delivers (`docs/spec/market.md`).

V0's scope is built. After V0: multi-engine progression (Mk II+). The deferred engine pieces (intent
log, worker offload) are tracked in `docs/spec/engine.md`.

---

## Backend — `crates/` and `src-tauri/`

Four crates, one workspace rooted in `src-tauri/` (one lockfile, one build folder):

- **`crates/engine/`** (`spacetycoon-engine`) — the rules and the world, with their
  tests. No Tauri and no tokio, directly or not: `tests/dependencies.rs` reads the
  dependency tree and fails on either.
- **`crates/runtime/`** (`spacetycoon-runtime`) — the running game: the world's actor, its
  clock and its saves, on tokio, behind one interface, `Engine`. No Tauri, by the same
  check.
- **`crates/godot-bridge/`** (`spacetycoon-godot`) — the next shell's side in Rust:
  one node, `Game`, that GDScript calls by the commands' own names and that emits
  `world_updated`. `session.rs` plays the game and speaks JSON, tested by cargo; `node.rs`
  turns it into Godot's types, tested inside Godot.
- **`src-tauri/`** (`spacetycoon`) — the current shell: the Tauri commands and the event,
  over `Engine`.

### Module layout (actual)

```
crates/engine/src/
├── lib.rs
├── shared/domain/capability.rs         # Shared Kernel: Capability and its sets (fleet, cartography, logistics)
├── context/
│   ├── cartography/                    # ★ first populated BC
│   │   ├── domain/
│   │   │   ├── body.rs                 # Body aggregate (id, name)
│   │   │   ├── route.rs                # Route aggregate (from/to/duration/requires)
│   │   │   └── mod.rs
│   │   └── mod.rs                      # re-exports Body, Route
│   ├── economy/
│   │   ├── domain/
│   │   │   ├── credits.rs              # Credits VO (add + spend; may go negative)
│   │   │   ├── market.rs               # Market (stock + flow), PriceRule, Cargo, Trend
│   │   │   └── mod.rs
│   │   └── mod.rs                      # re-exports Credits, Market, PriceRule, Cargo, Trend
│   ├── fleet/                          # ★ Ship aggregate + build/scrap + balance
│   │   ├── domain/                     # engine, payload, ship, config (pure)
│   │   ├── application/error.rs        # FleetError (build/scrap typed errors)
│   │   ├── infrastructure/            # balance_loader (serde_json → BalanceConfig)
│   │   └── mod.rs                      # re-exports Ship, ShipView, BalanceConfig, …
│   ├── logistics/                      # ★ Line aggregate + assignment
│   │   ├── domain/line.rs              # Line VO (id, name, route_ids) + validation
│   │   ├── application/error.rs        # LogisticsError (first typed {BC}Error)
│   │   ├── application/eligibility.rs  # EligibilityBlocker + LineEligibility (projection)
│   │   └── mod.rs                      # re-exports Line, LogisticsError, …
│   └── mod.rs
└── use_cases/tick_world/
    ├── orchestrator.rs                 # thin: delegates to World methods
    ├── speed.rs                        # SimSpeed (player tick-speed intent), SpeedControl, tick rates, Cadence answer
    ├── world.rs                        # World aggregate (cross-BC) + per-tick economy
    └── mod.rs

crates/runtime/src/
├── lib.rs                              # Engine: start, play, save, load, stop — all a shell calls
├── handle.rs                           # WorldHandle: the player's intents as queue and speed-channel sends
├── actor.rs                            # World-owning actor (looper): WorldCommand queue (FIFO) + world-publish
├── scheduler.rs                        # the ticker — interval enqueues AdvanceTick at SimSpeed cadence
├── saves.rs                            # GamePersistence: save, load and what the slot holds
├── save_file.rs                        # file primitives: atomic replace, size-capped read
├── save_error.rs                       # SaveError + SaveGameError composite
└── error.rs                            # TickWorldError use-case composite

src-tauri/src/
├── lib.rs                              # Tauri Builder wiring, start_engine
├── main.rs                             # entry point
├── shared/
│   ├── application/mod.rs              # empty (placeholder)
│   ├── infrastructure/specta_builder.rs # ONLY place commands/types are registered (B3)
│   └── mod.rs
└── use_cases/                          # thin Tauri commands over Engine
    ├── save_game/api.rs                # save_game, get_save_slot
    ├── load_game/api.rs                # load_game
    ├── tick_world/api.rs               # 9 commands: the world, the intents, the speed
    └── mod.rs
```

### Where domain types currently live

Paths are from `crates/engine/src/`. Cartography and fleet are both migrated. `Ship` + `ShipState` now live in
`context/fleet/domain/` (with the `Engine`/`Payload` catalog specs and the
pure economy formulas). `World` stays in `use_cases/` as the
cross-BC aggregator that imports `fleet` + `cartography` + `logistics` and
bridges fleet's `i64` money to economy's `Credits`.

| Type        | Location                                 | BC            | Notes                                       |
| ----------- | ---------------------------------------- | ------------- | ------------------------------------------- |
| `Body`      | ✅ `context/cartography/domain/body.rs`  | `cartography` | (migrated)                                  |
| `Route`     | ✅ `context/cartography/domain/route.rs` | `cartography` | (migrated)                                  |
| `Ship`      | ✅ `context/fleet/domain/ship.rs`        | `fleet`       | (migrated by SHB)                           |
| `ShipState` | ✅ `context/fleet/domain/ship.rs`        | `fleet`       | (migrated by SHB; `Loading` gains dwell)    |
| `World`     | `use_cases/tick_world/world.rs`          | use case      | stays in `use_cases/` (cross-BC aggregator) |

Tunable balance (engine/payload catalogs, fares, maintenance/fuel/aging
rates, tick timing) loads at boot from `assets/data/balance.json` via
`fleet/infrastructure/balance_loader.rs` into a `BalanceConfig`, injected
into the otherwise-pure domain (serde derive only — no `serde_json` in
`domain/`).

### Tauri command surface

Registered in `lib.rs` via `tauri_specta::Builder` returned by
`shared/infrastructure/specta_builder.rs::create_specta_builder()` —
single source of truth for the typed BE↔FE bridge (B3). The
builder is consumed by the live Tauri runtime
(`builder.invoke_handler()`) and by the standalone dev binary at
`src-tauri/dev/generate_bindings.rs` (invoked via `just generate-types`,
producing `src/bindings.ts`). Debug builds auto-export bindings on
startup so `just dev` keeps types fresh.

`lib.rs::start_engine` is the one wiring of the backend — the engine, managed
as state, and the `world-updated` bridge. `run` calls it, and so
does `src-tauri/tests/game_session.rs`, which plays one whole session through
these commands — the real scheduler on a fast-forwarded clock, the real save
file — and reads every answer as its wire JSON: start, assign, pick a
speed, earn, build, deliver, save, load, unassign, scrap.

`e2e/session.test.ts` (`wdio.conf.ts`, `just e2e`) is the same idea one level up:
the built game is launched and driven through its real window by WebDriver, with
its data folder pointed at a temporary one.

`get_world_snapshot` returns the full `WorldSnapshot` — the world (tick,
credits, bodies, routes, **ships** with resolved engine/payload/age,
**lines**, engine/payload catalogs, the **market**), each idle ship with
the lines it may take — for the initial load. Mutating
commands instead acknowledge with `()`; the resulting world is published
to the FE via the **`world-updated`** event (the single source of world
updates after boot — ENG-014). The FE consumes eligibility directly; no
FE-side rule mirroring. Each tick nets per-ship maintenance + fuel against
the arrival reward — a passenger ship's fare, a freighter's price
difference (SHB, MKT).

| Command               | Arguments                                 | Returns                                 | Purpose                                                                        |
| --------------------- | ----------------------------------------- | --------------------------------------- | ------------------------------------------------------------------------------ |
| `get_world_snapshot`  | —                                         | `WorldSnapshot` / `Err(TickWorldError)` | Read current state + line eligibilities (initial load)                         |
| `assign_ship_to_line` | `ship_id: String`, `line_id: String`      | `()` / `Err(TickWorldError)`            | Start shuttling a Line. Rejects on capabilities / busy / not-at-stop.          |
| `unassign_ship`       | `ship_id: String`                         | `()` / `Err(TickWorldError)`            | Stop shuttling (finish current leg, then park).                                |
| `build_ship`          | `engine_id: String`, `payload_id: String` | `()` / `Err(TickWorldError)`            | Assemble engine + payload, debit cost, deliver idle (SHB-015).                 |
| `preview_build`       | `engine_id: String`, `payload_id: String` | `BuildPreview` / `Err(TickWorldError)`  | Quote a candidate's derived stats + costs (no ship created).                   |
| `scrap_ship`          | `ship_id: String`                         | `()` / `Err(TickWorldError)`            | Remove an idle ship (no refund).                                               |
| `set_sim_speed`       | `speed: SimSpeed`                         | `Cadence` / `Err(TickWorldError)`       | Select the speed; answers the speed the world now runs at and its tick period. |
| `begin_build`         | —                                         | `Cadence` / `Err(TickWorldError)`       | A ship is being composed: the world pauses.                                    |
| `end_build`           | —                                         | `Cadence` / `Err(TickWorldError)`       | The build was left: the selected speed is back.                                |
| `save_game`           | —                                         | `SaveSlot` / `Err(SaveGameError)`       | Write the game to its slot; answers what the slot holds.                       |
| `get_save_slot`       | —                                         | `SaveSlot`                              | What the save slot holds.                                                      |
| `load_game`           | —                                         | `Cadence` / `Err(SaveGameError)`        | Replace the running game with the saved one, paused.                           |

> Events: **`world-updated`** carries the resulting `WorldSnapshot` after
> every applied tick / mutation (emitted from `lib.rs`).
>
> The engine, fleet and logistics commands return the typed
> `TickWorldError` composite (`LogisticsError` + `FleetError` + a use-case
> catch-all); the save and load commands return `SaveGameError`
> (`SaveError` + the same catch-all).

State is held in one `Engine` (`crates/runtime/`), registered via
`tauri::Builder::manage`; it holds senders, never the world. A single actor task —
the looper (`actor.rs`) — owns `World` and serves every command from the queue FIFO
(no lock, no global mutable state, no poison path), publishing the resulting world on
a `watch` channel. The ticker (`scheduler.rs`) enqueues `AdvanceTick` at the selected
cadence; a bridge task in `lib.rs` forwards published worlds to the `world-updated`
event. `Engine::stop` ends the looper and the ticker, and with them the bridge.
The Tauri commands are thin calls that await the looper's reply (mutations
ack `()`; the world arrives on the event stream).

### Backend dependencies

- `anyhow` for the tick-world boot/read paths; the `logistics` BC uses a
  typed `LogisticsError` (first per-BC error) + `thiserror`
- `serde` + `serde_json` for the world snapshot (returned to FE as JSON)
- `tauri` 2 for the command shell
- `tracing-subscriber` for logging
- `tokio` (`sync`, `time`, `macros`, `rt`) for the world actor's command queue +
  reply channels and the tick scheduler's interval/`select!`; async lives
  in `crates/runtime/` and the shell only — the engine crate stays
  sync. No sqlx — locked decision

---

## Godot — `godot/`

The game the move to Godot (#152) builds, over the same engine. Not shipped yet.

```
godot/
├── project.godot                       # a missing type is an error (warnings set to 2)
├── spacetycoon.gdextension             # loads the bridge from src-tauri/target/
├── main.tscn, main.gd                  # the first screen: money, time, the speed control
├── answer.gd                           # reads an answer: its value or its refusal
├── fonts/Inter.ttf                     # the one font, no fallback on the system's (OFL)
├── icons/                              # drawings, never symbols in a text
└── tests/                              # run.gd runs test_*.gd without a window
```

`just dev-godot` opens it, `just test-godot` loads every script and runs the tests;
`just check` loads the scripts. `just package-godot` exports it for Linux
(`export_presets.cfg`, the tests left out) into `build/godot/`, the bridge's release build
beside it; CI's `Godot (linux)` job runs the tests, makes that package and starts it until
the first screen says it shows the world, and keeps it for 14 days. `scripts/godot.py` fetches Godot 4.8 into `tools/`,
checked against its checksum; Linux on x86_64 only, as the `.gdextension` lists. What crosses the bridge: `docs/contracts/engine-contract.md`.

---

## Frontend — `src/`

### Module layout (actual)

```
src/
├── App.tsx                             # ★ entry composer: <Shell><Main /></Shell>
├── bindings.ts                         # generated by Specta — do not edit by hand
├── main.tsx                            # React 19 createRoot(root).render(<App />)
├── index.html (project root)           # standard Vite entry
├── preview.html (project root)         # the visual-proof page; no build includes it
├── __preview__/                        # the real App over a mocked backend (docs/frontend-visual-proof.md)
│   ├── main.tsx                        # one state per page (?state=<name>); lists them without one
│   └── fixtures.ts                     # STATES: one fixture per state, typed from bindings.ts
├── features/
│   ├── shell/
│   │   └── Shell.tsx                   # layout wrapper (one content slot via children prop)
│   ├── main/
│   │   ├── Main.tsx                    # ★ the game page UI (bar + map + side panel; reads useMainState)
│   │   ├── side_panel/                 # SidePanel (tabs) + FleetPanel, MarketPanel, LinesPanel
│   │   ├── useMainState.ts             # useMainState hook (subscribes to world-updated) + pure presenters
│   │   ├── useMainState.test.ts        # ★ hook + presenter suite
│   │   └── Main.integration.test.tsx   # ★ component suite (testing-library/react)
│   ├── shipyard/                       # ★ full-view ship builder (SHB-060/064/065)
│   │   ├── index.ts                    # feature public surface (exports BuildView)
│   │   ├── BuildView.tsx               # paused full-view builder: ship blocks + preview + Build/Cancel
│   │   ├── BlockSlot.tsx               # one ship block (engine/payload): rectangle + click-to-pick
│   │   ├── useShipyard.ts              # selection + preview-fetch + build action
│   │   └── *.test.ts(x)               # hook + component suites
│   └── space_view/                     # ★ PixiJS map
│       ├── index.ts                    # feature public surface (exports SpaceCanvas)
│       ├── SpaceCanvas.tsx             # @pixi/react canvas: bodies + routes + gliding ship markers
│       ├── glide.ts                    # a marker's move between two reported places (testable)
│       └── layout.ts                   # the camera: world units → canvas space (testable)
├── infra/
│   ├── gateway/
│   │   └── world.ts                    # typed Tauri wrappers (façade over @/bindings)
│   ├── i18n/
│   │   ├── index.ts                    # t(key, params) helper
│   │   └── locales/en.json             # flat key map (domain.component.element)
│   └── logger.ts                       # console facade
├── ui/
│   ├── format/credits.ts               # shared money formatter (cross-feature, F26)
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
- **`features/main/Main.tsx`** — the main page. Calls `useMainState()`,
  runs `refresh()` in a mount `useEffect`, and renders what the snapshot
  carries: the bar (credits, tick, speeds, save and load), the map, and the side
  panel. The three fill the window; the page never scrolls (LIN-066).
- **`features/main/side_panel/`** — `SidePanel.tsx` (the tabs, the foot that
  stays in sight) and one component per tab: `FleetPanel.tsx`,
  `MarketPanel.tsx`, `LinesPanel.tsx`. They render what they are given. What the
  player chose, on the map or in a tab, is held by `Main.tsx` (LIN-072).
- **`features/main/useMainState.ts`** — `useMainState` hook. Holds the
  latest `world`, the latest speed answer, the latest `failure` and `isBusy`;
  exposes the intents over the gateway. Its pure presenters (`shipStatus`,
  `blockerReason`, `blockerParams`, the block labels) map what the backend
  sent to an i18n key and its parameters — no lookup, no rule.
- **`infra/gateway/world.ts`** — thin façade over `@/bindings`. Imports
  the `commands` object and types, unwraps `Result<T, TickWorldError>` into a
  `Promise<T>` that throws the typed refusal (`CommandRefused`), preserves
  a stable surface for the viewmodel. Source of truth for types is now BE
  annotations.
- **`infra/gateway/refusal.ts`** — `CommandRefused` and the pure presenter
  that maps a typed refusal to an i18n key and its parameters (F27); hooks
  keep that `Failure`, components translate it.
- **`bindings.ts`** (root) — Specta-generated TypeScript output (committed).
  Regenerated via `just generate-types`; debug builds also auto-export
  on startup. Edit BE types and re-run to refresh.
- **`infra/i18n/`** — V0 single-locale static lookup. `t(key, params)`
  reads flat keys from `locales/en.json`. Shape stays stable when a
  real runtime (locale switch, Tauri plugin) lands later.
- **`infra/logger.ts`** — `logger.info` etc. with `console.*` sink
  (replaces direct `console.log` per F15).
- **`ui/theme.ts`** — exports `palette`, one hex constant per role; mirrors the `@theme` tokens in `styles/index.css` for
  any code that can't read CSS vars (the PixiJS map).

### FE dependencies

- `react` ^19, `react-dom` ^19, `@vitejs/plugin-react` ^4
- `tailwindcss` ^4 via `@tailwindcss/vite`
- `pixi.js` ^8 + `@pixi/react` ^8 — the game canvas (`features/space_view`),
  the locked 2D renderer; the only place WebGL is touched
- `@tauri-apps/api` for the `invoke` bridge
- `vitest` ^2 + `@testing-library/react` ^16 for the FE suite
- `tsc --noEmit` for type checking
- `oxlint` + `@biomejs/biome` for lint/format
- No state library (no Zustand, no nanostores) — local `useState` hooks
  only, added when a real cross-component reactive boundary appears

### Data flow

Two ingress paths converge on one looper; the resulting world flows back
on a single event stream (intents in, world out — ENG-011/014):

```
 intent (click)                          tick (cadence)
 Main.tsx → useMainState                 scheduler.rs (interval)
   → gateway/world.ts (command)            sends WorldCommand::AdvanceTick
   → api.rs → handle.rs (mpsc, await ack)         │
          │                                        │
          ▼ (mpsc queue) ◄────────────────────────┘
   ┌───────────────────────────────────────────┐
   │  actor.rs — the looper                     │  owns World, drains FIFO,
   │  orchestrator.rs → world.rs (mutate)       │  derives the mutation, then
   │  publishes WorldSnapshot on watch channel  │  publishes the result
   └─────────────────────┬─────────────────────┘
                         │ (watch)
                         ▼
   lib.rs bridge → emit "world-updated" (WorldSnapshot)
                         │ (Tauri event, serde_json over IPC)
                         ▼
   gateway onWorldUpdated → useMainState.world → Main.tsx re-renders
```

Mutating commands return only an ack (`Ok(())` / typed error); the world
itself is never carried on the reply — it is published once, on the stream.

---

## Static data — `assets/data/`

| File            | Loaded by                                                      | Purpose                                                                                                      |
| --------------- | -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| `v0_world.json` | `use_cases::tick_world::load_initial_world` via `include_str!` | Earth + Earth Space Station, 2 routes (Earth↔Station ferry, both directions), one ferry ship at Earth        |
| `balance.json`  | `fleet::infrastructure::load_balance` via `include_str!`       | Tunable balance (SHB-050): engine/payload catalogs + costs, fares, maintenance/fuel/aging rates, tick timing |

`include_str!` bakes the seed at compile time. When persistence
lands, the runtime save format diverges from this seed (seed = factory
default; saves = mutated state).

---

## Convention deviations from gold (today)

These are **knowingly off-gold** and tracked here so future sessions
don't try to "fix" them piecemeal. They land properly when the
matching spec runs.

| Deviation                                                                                                          | Gold target                                                                    | Trigger to fix                                            |
| ------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------ | --------------------------------------------------------- |
| The gateway throws the typed refusal (`CommandRefused`); the refusal presenter lives in `infra/gateway/refusal.ts` | F27: the gateway returns `Result`, the presenter sits in `shared/presenter.ts` | A second gateway, or a refusal a view must branch on      |
| `TimeConfig`, `EconomyConfig` and `MarketConfig` (the economy's own price figures) live in fleet's `BalanceConfig` | Scheduler/economy config in `shared/domain/`                                   | The second resource, which reshapes `MarketConfig` anyway |

The fleet bounded context and the `Ship`/`ShipState` migration landed with
the Ship Builder spec (SHB) — the prototype scaffolding
they replaced is gone. The remaining items are intentional and tracked
here so future sessions don't "fix" them piecemeal; they land with the
matching spec, not ahead of it.

---

## Locked decisions

Project-level choices that are costly to reverse, with why. A new one is recorded here.

### Time model — discrete tick

An application-layer scheduler advances aggregates each tick; aggregates expose
`advance(dt) -> Vec<Event>`. A save is an aggregate snapshot plus the tick counter. The
tick rate is locked at **10 Hz logical, render-decoupled**: the world advances every
100 ms and the render layer interpolates toward the latest snapshot. No event sourcing.

### Persistence — JSON, no database

- **In-memory state** lives in a single `World` tree of aggregates held by the
  application layer. No database at runtime — the tick mutates memory.
- **Save / load** — a `serde_json` snapshot of `World` plus `version: u32`, written
  atomically (tempfile + rename) to Tauri's `app_data_dir()`, one file per save slot.
  Everything a game needs to go on is in `World`, so the snapshot is the whole save.
- **Static reference data** — JSON files in `assets/data/`, loaded at boot. JSON was
  chosen for Godot / GDExtension parity (Godot reads it natively); the same crate
  handles save state and reference data.
- **SQLite is not adopted.** Revisit only if event sourcing or partial loads become a
  real need.

### The domain stays pure — Godot portability

`domain/` folders carry no Tauri, no I/O, no async, no tokio and no `serde_json`. This is
non-negotiable: with the world, it is a crate any shell can run (`crates/engine/`), through
`crates/runtime/` or not, Godot by GDExtension (godot-rust) included. The other decisions
are compatible with it: a tick-based domain maps to Godot's `_process(delta)`, JSON
serde is engine-agnostic, and a procedural shader is a portable concept.

### All game logic lives in Rust, and only there

The interface renders what the backend sends and forwards the player's intents. It
decides nothing, derives no game figure, mirrors no rule and holds no game state
(`docs/frontend-rules.md` F29). This is what keeps the game portable: a second shell —
Godot, a headless test, a replay — gets the whole game from the Rust core and has
nothing to re-implement. It also keeps every rule testable in one place. When a screen
needs something the snapshot does not carry, the snapshot grows. The places where the
interface still decides today are open `task` issues; `scripts/arch-check.py`
freezes them in `arch-allowlist.json` and fails when a new one appears.

### Front/back transport — intents, not CRUD

Tauri commands are player intents (`assign_ship_to_line`, `build_ship`), never CRUD;
`specta` types the Rust ↔ TypeScript bridge; the backend pushes each resulting world
with `app.emit`. Domain events travel on an internal bus. Unit tests cover the domain,
integration tests cover the commands.

### Art — vector-first duotone

Lucide and game-icons for icons, one procedural shader for every celestial body, the
one role per colour: orange `#FF8C42` on navy `#0A1628` for the main action and the
selection, and a colour each for gains, losses and the states of a ship. The what and the how are in
[`docs/asset-pipeline.md`](docs/asset-pipeline.md).

---

## What lives where (one-liner index)

- **V0 scope and what is left of it** → `docs/v0-scope.md`, the `feature` issues
- **Locked decisions** → § Locked decisions above
- **How work moves** → `docs/workflow.md`, and one ticket → `docs/loop.md`
- **Code layout target** → `docs/repo-layout.md`
- **Per-entity reference (target shape, fields, owner BC)** → `docs/codex/`
- **Current code state** (this file) → `ARCHITECTURE.md`
- **Conventions** → `docs/backend-rules.md`, `docs/frontend-rules.md`, etc.
- **Active prototype code** → `crates/engine/`, `crates/runtime/`, `src/App.tsx`
