# 2026-10-04 — DEBT-040 — the save commands do their file work on the async runtime

**Found by:** reviewer-backend (release sweep, v0.3.0)

**Where:** `src-tauri/src/use_cases/shared/game_persistence.rs` (`save`, `load`, `slot`), `src-tauri/src/shared/infrastructure/persistence.rs`

**Severity:** 🔵

**Observation:** Saving, loading and reading the slot run `std::fs` calls — including a flush to disk — directly inside async commands, under a `std` mutex. Nothing deadlocks (the lock is never held across an await) and the file is a few kilobytes, but a slow disk stalls a runtime worker for as long as the write takes. How long that is was not measured.
