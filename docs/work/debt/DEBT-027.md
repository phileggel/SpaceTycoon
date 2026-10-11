# 2026-10-04 — DEBT-027 — nothing shows that a ship in transit has been asked to unassign

**Found by:** spec-reviewer (branch `refactor/debt-019-ship-actions`)

**Where:** `src/features/main/Main.tsx` (unassign control), `src-tauri/src/use_cases/tick_world/world.rs` (`unassign_pending`), `docs/spec/ship-lines.md` (LIN-041, LIN-044)

**Severity:** 🔵

**Observation:** A ship unassigned while in transit finishes its leg and parks on arrival (LIN-041). Until then it still runs its line, so the Unassign control stays on screen exactly as before the click and the player cannot tell the request was taken. The pending park is known to the backend (`unassign_pending`) but is not in the snapshot. Whether to show "parking on arrival", or hide the control, is the owner's call.

**Decision (owner, 2026-10-11):** until the ship parks, the Unassign control is replaced by "Parking on arrival"; the backend puts the pending park in the snapshot.
