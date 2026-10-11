# 2026-10-04 — DEBT-029 — the scheduler imports the engine's types from a use case

**Found by:** reviewer-arch (branch `refactor/debt-020-build-pause`)

**Where:** `src-tauri/src/shared/infrastructure/scheduler.rs` (`use crate::use_cases::tick_world::{SpeedControl, TickRates, WorldCommand}`), `src-tauri/src/use_cases/tick_world/speed.rs`

**Severity:** 🔵

**Observation:** `shared/` is meant to know nothing above it (B1), yet the scheduler in `shared/infrastructure` imports its speed and command types from `use_cases/tick_world`. The import predates the build pause; that work added `SpeedControl`, a value that carries a game rule, to it. `speed.rs` also keeps the pure value types (`SimSpeed`, `SpeedControl`, `TickRates`, `Cadence`) in the same file as `change_speed`, which depends on tokio's `watch` channel, so the pure part cannot be lifted out as it stands. `TickRates` is read from `balance.json` by `load_tick_rates`, which stays in the scheduler, apart from the type it fills. `use_cases/shared/game_persistence.rs` and the `save_game` / `load_game` commands import the world and its handle from `use_cases/tick_world` for the same reason: the engine's types live in a use case, so everything that drives the engine imports one.
