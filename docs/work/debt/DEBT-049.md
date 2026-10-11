# 2026-10-11 — DEBT-049 — the engine's tasks hold the app that holds them

**Found by:** manual (branch `test/flow-017-game-session`)

**Where:** `src-tauri/src/lib.rs` (`start_engine`)

**Severity:** 🔵

**Observation:** The bridge task keeps a clone of the app handle to emit `world-updated`; the app keeps the engine's state, whose senders keep the scheduler and the looper alive; the looper keeps the channel the bridge waits on. Nothing in that ring ends by itself, so dropping the app stops none of the three tasks. The game never notices — its process ends with its window — but a test that starts the engine cannot see it stop, and a second engine in one process (a new game without a restart, should that ever exist) would leave the first one ticking.
