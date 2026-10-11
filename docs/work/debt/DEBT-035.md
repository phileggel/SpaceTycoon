# 2026-10-04 — DEBT-035 — credits and counters use unchecked arithmetic

**Found by:** reviewer-backend, reviewer-security (branch `feat/todo-001-save-load`)

**Where:** `src-tauri/src/context/economy/` (`Credits::add`, `spend`), `src-tauri/src/use_cases/tick_world/world.rs` (`tick += 1`, block `age`, `dwell_ticks`, `progress_ticks`)

**Severity:** 🔵

**Observation:** The world's sums and counters add without a check. A game reaches none of their limits by play, but a saved game edited by hand can now set any of them to its maximum: the next addition then wraps in a release build and panics in a debug build, which ends the looper. A load checks ids, the ship-number counter and each hold's size (SAV-023, MKT-013); it does not bound credits, the tick, the ages (`engine_maintenance` multiplies by the age) or a hold's unit price (`Cargo::earning_at` subtracts it).
