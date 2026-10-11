# 2026-06-27 — DEBT-012 — orchestrator/composite typed-error seams

**Found by:** reviewer-arch, reviewer-backend (branch `feat/v0.1.0` @ SHB)

**Where:** src-tauri/src/use_cases/tick_world/orchestrator.rs

**Severity:** 🔵

**Observation:** The `orchestrator` functions return BC-specific errors (`LogisticsError` / `FleetError`) rather than the `TickWorldError` composite; the conversion happens via `?` + `#[from]` at the api.rs boundary. Consistent, but means the aggregator leaks BC error types. The shared `ShipNotFound` wire code is DEBT-038.
