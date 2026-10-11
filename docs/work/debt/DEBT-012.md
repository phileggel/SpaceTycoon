# 2026-06-27 — DEBT-012 — orchestrator/composite typed-error seams

**Found by:** reviewer-arch, reviewer-backend (branch `feat/v0.1.0` @ SHB)

**Where:** src-tauri/src/use_cases/tick_world/orchestrator.rs + context/fleet/application/error.rs

**Severity:** 🔵

**Observation:** Two small seams in the use-case error model. (1) The `orchestrator` functions return BC-specific errors (`LogisticsError` / `FleetError`) rather than the `TickWorldError` composite; the conversion happens via `?` + `#[from]` at the api.rs boundary. Consistent, but means the aggregator leaks BC error types. (2) `FleetError::ShipNotFound` shares its wire `code` + shape (`{ code, ship_id }`) with `LogisticsError::ShipNotFound` — a deliberate, FE-transparent overlap (identical concept → identical message), kept because renaming has no user-facing benefit; revisit only if the two ever need to diverge.
