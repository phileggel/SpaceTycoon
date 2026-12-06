# 2026-10-04 — DEBT-039 — the world's lookups rely on "validated at boot" expects

**Found by:** reviewer-backend (release sweep, v0.3.0)

**Where:** `src-tauri/src/use_cases/tick_world/world.rs` (six `expect("… validated at boot")` in non-test code)

**Severity:** 🔵

**Observation:** Engine, payload and route lookups in the tick and the snapshot `expect` that `validate` accepted the world, which it does on both the start and the load path. The invariant holds today; nothing in the types carries it, so a new way to change a ship or a route that skips `validate` would turn a bad id into a panic that ends the looper.

**User value:** a bad id reaching the tick or the snapshot is an error, not a crash that stops the world.

**Done when:** no `expect("… validated at boot")` is left in the production code of `world.rs`; each lookup that can miss has a test of its error path.
