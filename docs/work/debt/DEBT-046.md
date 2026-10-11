# 2026-10-11 — DEBT-046 — a saved game can mark a ship still to park that was never unassigned

**Found by:** reviewer-backend, spec-reviewer (branch `feat/debt-027-parking-on-arrival`)

**Where:** `src-tauri/src/use_cases/tick_world/world.rs` (`from_save`, `unassign_pending`), `docs/spec/save-game.md` (SAV-023 and its closed open question), `docs/spec/ship-lines.md` (LIN-041, LIN-047)

**Severity:** 🔵

**Observation:** A load checks that every ship marked still to park exists; it does not check that the ship is in transit — SAV-023's list is closed on purpose. A saved game edited by hand can therefore mark an idle or loading ship. Nothing shows while it is not in transit (LIN-047), but the mark stays: once that ship is under way it reports that it is to park on arrival and parks at the end of the leg, although no unassign was ever accepted. Play never produces such a mark: it is set only for a ship in transit and removed on arrival and on scrap. Rejecting the save, or dropping the mark on load or on assignment, each amends SAV-023 or LIN-041 — a rule change, so the owner's call.
