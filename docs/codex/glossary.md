# Glossary

Domain vocabulary used across the codex. One or two sentences each.
Add a term whenever a spec, contract, or doc introduces a word that
needs a single agreed meaning.

[← Back to codex](README.md)

---

## Ship capabilities

A ship has **capabilities** — what it can do — and a route says the ones it
**needs**. A ship can fly a route only if it has them all. They are not a
ladder: each is had or not.

| Capability    | Operating envelope                 | Setting flavor                       |
| ------------- | ---------------------------------- | ------------------------------------ |
| `atmospheric` | A body's surface ↔ its orbit       | Chemical rockets, atmosphere-capable |
| `deep-space`  | Between bodies, beyond their orbit | High-thrust vacuum-only craft        |

An atmospheric shuttle cannot reach the Moon, and a deep-space ship cannot land
on Earth: the station is where the two meet. See
[`entities/capability.md`](entities/capability.md).

--------------- | ----------------------------------------------- | ------------------------------------------- |
| `ferry` | Atmospheric ↔ low-Earth orbit | Chemical rockets, atmosphere-capable |
| `lunar` | Earth orbit ↔ Moon orbit | High-thrust vacuum-only craft |
| `planetar` | Inner / outer solar-system transfers | Long-range interplanetary, weeks of transit |
| `system` | Inter-stellar (within a galactic neighbourhood) | Late-game speculative tech |
| `intergalactic` | Inter-galaxy | Endgame |

Lower tiers cannot use higher-tier routes — that's the V0 progression
hook (you need a `lunar` ferry to reach the Moon from the station).

---

## Game vocabulary

- **Tick** — one logical step of the world clock; locked at 10 Hz
  (V0 prototype: user-driven). See
  [conventions § Time units](conventions.md#time-units).
- **Body** — a static place in the world. V0: Earth, Earth Space
  Station, Moon. See [`entities/body.md`](entities/body.md).
- **Route** — a directed `from_body → to_body` traversal with a
  `duration_ticks` and the capabilities it `requires`.
  See [`entities/route.md`](entities/route.md).
- **Line** — a fixed, cyclic itinerary of stops joined by routes; the
  unit a ship is assigned to. A ship on a Line shuttles its loop
  automatically until unassigned. Owned by `logistics`. See spec
  [`../spec/ship-lines.md`](../spec/ship-lines.md) (LIN).
- **Leg** — one **route** in its role as a single segment of a Line: a
  stop→stop hop. A Line is an ordered list of legs (standard transport
  term). The V0 Earth↔Station Line has two legs.
- **Stop** — a **body** in its role as a waypoint on a Line.
- **Ship** — a runtime aggregate that moves along routes. Has a
  set of capabilities that says which routes it can use. See
  [`runtime/ship.md`](runtime/ship.md).
- **Loading** — 1-tick dwell at the origin body after assignment,
  before transit begins. Represents passenger / cargo embarkation.
- **Transit** — the moving phase between origin and destination.
  Duration is the route's `duration_ticks`.
- **Stockpile** — quantity of a resource held at a body. (Deferred.)
  See [`runtime/stockpile.md`](runtime/stockpile.md).
- **Tycoon loop** — the closed price ↔ flow cycle V0 must exhibit;
  defined in [`../v0-scope.md`](../v0-scope.md).
