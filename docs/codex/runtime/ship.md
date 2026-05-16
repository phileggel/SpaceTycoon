# Ship

A runtime aggregate representing a single ship moving between bodies.
V0 has one: `ship1`, a ferry-class shuttle.

[← Runtime state](README.md) · [← Codex](../README.md)

---

## Where it lives

| Layer      | Path                                                                                                              |
| ---------- | ----------------------------------------------------------------------------------------------------------------- |
| Domain     | `src-tauri/src/use_cases/tick_world/world.rs` (pre-V0 location — see [ARCHITECTURE.md](../../../ARCHITECTURE.md)) |
| Target     | `src-tauri/src/context/fleet/domain/ship.rs`                                                                      |
| Identifier | `ShipId` — see [`identifiers/ship-id.md`](../identifiers/ship-id.md)                                              |

---

## Fields

| Field   | Type                       | Description                                                   |
| ------- | -------------------------- | ------------------------------------------------------------- |
| `id`    | `ShipId` (string)          | Stable identifier                                             |
| `name`  | string                     | Display name                                                  |
| `class` | string (tier)              | Capability tier; see [`ShipClass`](../entities/ship-class.md) |
| `state` | `ShipState` (tagged union) | See state machine below                                       |

---

## State machine

```
IdleAtBody { body_id }
    │ assign_ship_to_route (tier ≥ route.min_tier, body_id == route.from)
    ▼
Loading { route_id, body_id }
    │ advance_tick (× 1)
    ▼
InTransit { route_id, from_body_id, to_body_id, progress_ticks: 0, duration_ticks }
    │ advance_tick (× duration_ticks, progress increments each tick)
    ▼
IdleAtBody { body_id: to_body_id }
```

**`Loading`** is a 1-tick dwell at the origin representing
passenger / cargo embarkation. It is **always exactly 1 tick** —
duration is not configurable today. When a future iteration needs
ship-class-dependent loading times, the dwell becomes
`duration_ticks` on `Loading` (and class data carries the default).

**`InTransit.duration_ticks`** is **transit-only**; the total
journey time (assignment → arrival) is `1 + route.duration_ticks`.

No `Unloading` state in V0 — arrival is instantaneous. May be added
when cargo / passenger systems need a felt offload time.

---

## Assignment rejection rules

`assign_ship_to_route` returns an error when any of:

| Condition                                          | Error message contains              |
| -------------------------------------------------- | ----------------------------------- |
| Ship's `body_id` ≠ route's `from_body_id`          | `"but route ... starts at"`         |
| Ship's `class` tier rank < route's `min_tier` rank | `"cannot use route requiring tier"` |
| Ship is already `Loading`                          | `"already loading"`                 |
| Ship is already `InTransit`                        | `"already in transit"`              |

All checks run before any state mutation.

---

## Related

- [`ShipState`](#state-machine) (above)
- [`ShipClass`](../entities/ship-class.md)
- [`Route`](../entities/route.md) — `min_tier` gate
- [`Body`](../entities/body.md)
- [Glossary § Ship capability tiers](../glossary.md#ship-capability-tiers)
