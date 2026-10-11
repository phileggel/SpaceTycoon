# 2026-10-11 — DEBT-048 — the first freighter takes half an hour of play at the fastest speed

**Found by:** manual (first run of the scripted game session, branch `test/flow-017-game-session`)

**Where:** `assets/data/balance.json` (`starting_credits`, `base_fare`, engine and payload `build_cost`, `market`), `assets/data/v0_world.json`

**Severity:** 🔵

**Observation:** The game starts with no credits and one passenger ship. Put on the only line at once and never touched again, that ship has earned the 570 000 credits of the cheapest freighter (Chemical Mk I + freight 1) at tick 7 210: thirty minutes at Fast, two hours at Slow, with nothing for the player to do or decide meanwhile. By then nobody has traded, so water ice sits at its lowest price on Earth (20) and its highest at the station (400), and the first delivery earns 3 800 for ten units. Whether that wait and that first price gap are what the game should feel like is a balance question, so the owner's call.
