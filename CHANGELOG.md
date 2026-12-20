# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.5.0] - 2026-12-20

### Added

- the game installs on Linux (deb or AppImage) in place of Windows

## [0.4.0] - 2026-12-12

### Added

- the Moon, a stronger engine and a deep-space ship to reach it
- a ship says what it can do and a line what it needs
- a ship unassigned in transit says it will park on arrival

## [0.3.0] - 2026-10-04

### Added

- freighters trade water ice and earn the price difference
- save the game and load it back
- ships glide at a steady pace instead of pulsing with the clock
- choose which ship runs a line

### Fixed

- a refused command says why in plain words

## [0.2.0] - 2026-06-28

### Added

- bodies, routes, and the
  ship gliding along its leg, eased per-frame between the 1-4 Hz ticks so
  motion stays smooth. Pure geometry is unit-tested; the WebGL shell is
  mocked under jsdom. Adds pixi.js + @pixi/react (the locked 2D renderer).
- dedicated build view with pause-on-open
  Replaces the inline builder: a bottom-right FAB pauses the sim and opens
  a full view where the ship is composed block-by-block (click a rectangle
  → pick) against the live backend preview; Cancel or a successful Build
  returns and resumes the prior speed. Spec: SHB-060/064/065.
- backend tick scheduler + world-updated stream
  The world actor is the single source of truth: player intents and the
  tick are messages on one queue; the looper derives each mutation against
  live state and publishes the resulting world on one ordered stream. The
  tick is a fixed backend clock, decoupled from render — the FE renders
  the published world rather than driving it. Spec: docs/spec/engine.md.

### Fixed

- load world under StrictMode double-mount
  Remove the useMainState re-entrancy guard: under StrictMode's
  mount-cleanup-mount it dropped the second snapshot fetch while the
  first was discarded as stale, sticking the UI on 'Loading world'.
  Add a StrictMode regression test; log the dropped concurrency guard
  (and its proper fix) in techdebt.

## [0.1.0] - 2026-06-28

### Added

- auto-tick with pause/slow/medium/fast speeds
  Replace the manual advance-tick button with a FE-driven world clock: a
  speed control loops advance_tick (pause/slow/medium/fast). A re-entrancy
  guard in useMainState stops auto-ticks racing user actions. The backend
  scheduler stays deferred. Reviewer triage applied.
- ship builder UI — build, preview, fleet + scrap
  Inline panel previews a candidate (engine + payload) via the backend
  quote and builds when affordable; the fleet list shows each ship's
  blocks + age with a confirm-gated scrap. Line assignment targets the
  first ship (multi-ship deferred). Reviewer triage applied.
- ship builder backend — build/scrap + operating economy
  First fleet BC: ships compose engine + payload (catalog refs + age),
  speed = power/size, tier gates lines. Per-tick maintenance/fuel net
  against a size-scaled fare; debt allowed. All tunables in balance.json.
  Reviewer triage applied; FE changes are bindings-only compile-fixes.
- port main feature to react
- port app shell to react
- per-line assign/unassign UI + cycle status
  Reworks the route-assignment UI into per-line assign/unassign with
  ship cycle status and i18n blocker reasons (LIN-016/018). blockerReason
  becomes a pure code→key presenter (F27). Bootstraps the project's first
  Svelte component-test infra (svelteTesting plugin + jest-dom).
- ship lines — Line aggregate + auto-shuttle
  Replaces one-shot per-route assignment with continuous Lines a ship
  shuttles until unassigned. First typed {BC}Error (LogisticsError) +
  TickWorldError composite; std::Mutex → RwLock for world state. Line
  lands in the logistics BC; the ship state machine stays in tick_world
  per bit-by-bit. Includes the spec/contract/plan it derives from.
- award $1000 per completed journey
  First populated economy BC: Credits value object (newtype over i64, #[serde(transparent)] so it ships as a number) plus JOURNEY_REWARD.
  World gains a credits field; advance_tick increments it on every
  InTransit→IdleAtBody transition, alongside the state mutation so
  arrival accounting stays atomic with the transition.
- add Earth Space Station + tier-gated routes (#2)
- add manual tick world
- frontend skeleton (features/, shell/, ui/theme.ts, lib/logger)
  theme.ts holds the locked palette tokens; logger.ts provides the
  F15-mandated facade (console fallback for V0). App.tsx moved to
  shell/app.tsx per repo-layout. Per-feature gateway.ts + index.ts
  stubs for space_view, simulation, routes, ledger.
  Vite build green; full kit pre-commit suite passes.
- backend folder skeleton (shared/, context/, use_cases/)
  13 stub mod.rs files matching the gold layout from
  docs/repo-layout.md. Each module has a doc comment indicating
  intent; no domain types yet (kit B5 reserves naming for explicit
  user validation). Compiles clean under clippy.
- scaffold Tauri 2 + React 19 + Vite workspace
  Bootstrap-only. Wires npm scripts so kit check.py --fast (oxlint,
  biome, clippy, cargo fmt, tsc) passes end-to-end.
  Locked palette tokens land as CSS vars in src/index.css.
  Placeholder 1x1 icon keeps tauri::generate_context compiling.
  Folder skeleton lands in the next commit.

### Fixed

- address frontend/arch review findings
