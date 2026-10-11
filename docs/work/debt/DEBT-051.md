# 2026-10-11 — DEBT-051 — the codex describes a world the data does not hold

**Found by:** manual (branch `feat/todo-007-capabilities`)

**Where:** `docs/codex/entities/route.md`, `docs/codex/entities/body.md`, `docs/codex/runtime/ship.md`, `docs/codex/entities/README.md`

**Severity:** 🔵

**Observation:** The codex pages were written before the game existed and were only touched where a change forced it. The route page lists four routes and durations of 5 and 15 ticks where `assets/data/v0_world.json` holds two routes of 3; the body page places the Moon at `[100, 0]`, "not in V0 data"; the ship page gives a ship three fields and a one-tick loading dwell where a ship has an engine, a payload and a configured turnaround; the entity index names data files (`bodies.json`, `routes.json`, `resources.json`) that do not exist. TODO-007 replaced the tier wording and left the rest. Bringing each page in step with the data and the specs — or reducing the codex to what the specs do not already say — is a pass of its own.
