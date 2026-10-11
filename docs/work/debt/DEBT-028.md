# 2026-10-04 — DEBT-028 — the engine's commands have no contract

**Found by:** manual (branch `refactor/debt-020-build-pause`)

**Where:** `docs/contracts/` (no `engine-contract.md`), `src-tauri/src/use_cases/tick_world/api.rs` (`get_world_snapshot`, `set_sim_speed`), `docs/spec/engine.md`

**Severity:** 🟡

**Observation:** `set_sim_speed` and `get_world_snapshot` belong to the engine spec (ENG), which has no contract: their arguments, return values and errors are described only in `ARCHITECTURE.md` and in the code. `set_sim_speed` returns a `Cadence` — the speed the world runs at and its tick period (ENG-032) — and that return value has no contract to be recorded in, although the interface's speed control and the map's glide depend on it. `begin_build` and `end_build` change engine state too; they are recorded in the fleet contract because their rules are ship-builder rules, and `SimSpeed` and `Cadence` are declared there for the same reason — all would sit more naturally in an engine contract.
