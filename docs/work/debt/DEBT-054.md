# 2026-10-11 — DEBT-054 — where a new ship is delivered is two body ids written in the code

**Found by:** reviewer-arch (branch `feat/todo-004-moon-and-engines`)

**Where:** `src-tauri/src/use_cases/tick_world/world.rs` (`SURFACE_BODY_ID`, `ORBIT_BODY_ID`, `build_ship`, `validate`), `assets/data/v0_world.json`

**Severity:** 🔵

**Observation:** A new ship is delivered at `earth` when its engine gives `atmospheric` and at `earth-station` otherwise (SHB-015), and a world without either body is refused (SHB-053). Both ids are constants in the use case, and the choice tests one capability by name there. With one world that is enough; a second world, or a second surface with its own orbit, would need the delivery bodies as data of the world — which body is delivered to for which capability — read by `build_ship` and checked by `validate` in place of the constants, and the "launches from a surface" question answered by `fleet`.
