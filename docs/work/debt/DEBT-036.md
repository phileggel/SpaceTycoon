# 2026-10-04 — DEBT-036 — `world.rs` carries every cross-context rule in one file

**Found by:** reviewer-arch (branch `feat/todo-002-water-ice-loop`)

**Where:** `src-tauri/src/use_cases/tick_world/world.rs`

**Severity:** 🔵

**Observation:** The file holds the world, its tick, its checks, the save conversion, every wire view and their tests: about 2 800 lines, 475 of them added with the market. The seams are there — the market's loading and paying, the wire views (`FleetShip`, `LineCard`, `MarketView`), the save conversion, the test modules — but nothing splits along them. `Delivery` is both a wire type and saved world state, so a change to what the panel shows is also a change to the save format.
