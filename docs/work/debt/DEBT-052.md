# 2026-10-11 — DEBT-052 — the Moon run does not pay, and an ageing fleet loses money

**Found by:** manual (the scripted game session, branch `feat/todo-004-moon-and-engines`)

**Where:** `assets/data/balance.json` (`market`, `economy.aging_ticks`, engine and payload costs), `assets/data/v0_world.json` (`markets`), `docs/spec/market.md` (MKT-030), `docs/spec/ship-builder.md` (SHB-031)

**Severity:** 🟡

**Observation:** Played by the script — the starting ship on the shuttle, then one small freighter (Chemical Mk I + freight 1) — the session affords that freighter at tick 7 210 and a deep-space freighter (Tide + freight 1) at tick 11 095: forty-six minutes at Fast. That ship then flies the Moon run for 43 000 ticks without one delivery: the station uses 3 ice a tick and one small freighter brings about 1.4, so the station's stock stays at nothing and its price at the ceiling, the same as the Moon's, and a freighter loads only where the destination is dearer (MKT-030). The Moon run pays only once the station is supplied faster than it and the Moon drain it — several freighters, or larger holds — which nothing on screen says. Over the same stretch the credits go from 1 070 000 to −3 455 886: by the formulas, maintenance rises with a block's age without limit (SHB-031), so a ship kept for a few game-decades costs more each tick than it earns, and the only remedy — scrap and rebuild — is not suggested anywhere. Both are questions of economic rules and figures, which the owner has set aside to define (TODO-008); see also DEBT-048.
