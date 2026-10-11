# 2026-10-04 — DEBT-038 — two errors share the wire code `ShipNotFound`

**Found by:** reviewer-backend (release sweep, v0.3.0)

**Where:** `src-tauri/src/context/fleet/application/error.rs`, `src-tauri/src/context/logistics/application/error.rs`, `src/bindings.ts`

**Severity:** 🔵

**Observation:** `FleetError::ShipNotFound` and `LogisticsError::ShipNotFound` serialize to the same code with the same shape, and both sit in the untagged `TickWorldError`. The overlap was kept on purpose when it appeared — one concept, one message, and a rename brings the player nothing. The interface reads only the code, so nothing misbehaves; `ShipNotIdle` was renamed away from `ShipBusy` for exactly this reason and this pair was left.
