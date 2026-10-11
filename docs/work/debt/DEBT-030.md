# 2026-10-04 — DEBT-030 — the contracts say commands return the world; they return nothing

**Found by:** contract-reviewer (branch `refactor/debt-020-build-pause`)

**Where:** `docs/contracts/fleet-contract.md` (Commands table, note under Shared Types), `docs/contracts/logistics-contract.md` (Commands table), `src-tauri/src/use_cases/tick_world/api.rs`

**Severity:** 🟡

**Observation:** Both contracts list `WorldSnapshot` as the return value of `build_ship`, `scrap_ship`, `assign_ship_to_line` and `unassign_ship`, and the fleet contract says this matches "every other mutating command in the project". Since the world moved onto the `world-updated` stream, those commands return `()` and the snapshot arrives on the stream (`ARCHITECTURE.md` § Tauri command surface says so). The contracts were not updated with that change. They also write each command's arguments as a struct (`BuildShipArgs`, `AssignShipToLineArgs`, …) where the wire takes plain positional arguments, and still name an `advance_tick` command that no longer exists.
