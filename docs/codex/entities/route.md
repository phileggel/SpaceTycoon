# Route

A directed traversal from one body to another. Ships that meet the
route's tier requirement may use it. V0 has 4 routes (Earth ↔ station,
station ↔ Moon — both directions each).

[← Entities](README.md) · [← Codex](../README.md)

---

## Where it lives

| Layer      | Path                                                                                                              |
| ---------- | ----------------------------------------------------------------------------------------------------------------- |
| JSON       | `assets/data/v0_world.json` § `routes[]`                                                                          |
| Domain     | `src-tauri/src/use_cases/tick_world/world.rs` (pre-V0 location — see [ARCHITECTURE.md](../../../ARCHITECTURE.md)) |
| Target     | `src-tauri/src/context/cartography/domain/route.rs`                                                               |
| Identifier | `RouteId` — see [`identifiers/route-id.md`](../identifiers/route-id.md)                                           |

---

## Fields

| Field            | JSON type | Description                                                                                                                       | V0 example           |
| ---------------- | --------- | --------------------------------------------------------------------------------------------------------------------------------- | -------------------- |
| `id`             | string    | Stable identifier                                                                                                                 | `"earth-to-station"` |
| `name`           | string    | Display name                                                                                                                      | `"Earth -> Station"` |
| `from_body_id`   | string    | Origin [`BodyId`](../identifiers/body-id.md)                                                                                      | `"earth"`            |
| `to_body_id`     | string    | Destination [`BodyId`](../identifiers/body-id.md)                                                                                 | `"earth-station"`    |
| `duration_ticks` | number    | Transit-only time (excludes 1-tick loading at origin)                                                                             | `5`                  |
| `min_tier`       | string    | Minimum ship-class tier required to use this route (see [glossary § Ship capability tiers](../glossary.md#ship-capability-tiers)) | `"ferry"`            |

---

## V0 route set

| ID                 | From → To       | Duration | min_tier |
| ------------------ | --------------- | -------- | -------- |
| `earth-to-station` | Earth → Station | 5        | ferry    |
| `station-to-earth` | Station → Earth | 5        | ferry    |
| `station-to-moon`  | Station → Moon  | 15       | lunar    |
| `moon-to-station`  | Moon → Station  | 15       | lunar    |

No direct Earth ↔ Moon route by design — atmospheric chemical craft
can't economically reach Moon orbit, and high-thrust ferries can't
land on Earth's surface. The station is the obligatory transfer node.

---

## Related

- [`Body`](body.md)
- [`Ship`](../runtime/ship.md)
- [`ShipClass`](ship-class.md)
- [Glossary § Ship capability tiers](../glossary.md#ship-capability-tiers)
