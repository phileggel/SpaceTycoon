# 2026-10-04 — DEBT-031 — where bodies sit has no business rule

**Found by:** spec-reviewer, contract-reviewer (branch `refactor/debt-021-positions-from-backend`)

**Where:** `docs/spec/ship-lines.md` (Context, LIN-025), `docs/codex/entities/body.md`, `docs/contracts/logistics-contract.md` (`Body`), `src-tauri/src/context/cartography/domain/body.rs`

**Severity:** 🔵

**Observation:** Every body carries a `position`, ships are placed from it (LIN-025) and the map draws it (LIN-062, a frontend rule with no backend rule behind it), yet no spec states it: there is no cartography spec or contract, so the place of a body is described only in the codex, and `Body` is declared in the logistics contract for want of its own. Nothing says that two bodies may not share a place, or which way the y axis points on the map. `Route` is in the same position and is declared in no contract.
