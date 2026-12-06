# 2026-06-28 — DEBT-015 — startup data-load panics via `expect`

**Found by:** reviewer-backend (branch `feat/v0.2.0` @ engine PR2)

**Where:** src-tauri/src/shared/infrastructure/scheduler.rs (`load_tick_rates`) + src-tauri/src/lib.rs (`load_initial_world`)

**Severity:** 🔵

**Observation:** both parse bundled `assets/data/*.json` (baked via `include_str!`) and `expect` on parse failure, panicking inside `setup()` before the event loop starts. `include_str!` guarantees the bytes exist + are UTF-8 at compile time but not valid JSON structure — that runs at startup. Practical risk is low: inline tests (`scheduler::tests`, `world` seed tests) parse the same files, so a malformed bundle fails CI before merge. Kept consistent with the established `load_initial_world().expect(...)` startup idiom. The clean fix is to thread `Result` out of both loaders and bubble through the `setup()` closure (which already returns `Result`); migrate both together so the startup path is uniform.

**User value:** a malformed bundled data file stops the game with an error instead of a panic.

**Done when:** `load_initial_world` and `load_tick_rates` return a `Result` that `setup()` bubbles; no `expect` is left on either path; each failure has a test.
