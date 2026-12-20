# Ship

A runtime aggregate representing a single ship moving between bodies.
V0 has one: `ship1`, an atmospheric shuttle.

[← Runtime state](README.md) · [← Codex](../README.md)

---

## Where it lives

| Layer      | Path                                                                                                                  |
| ---------- | --------------------------------------------------------------------------------------------------------------------- |
| Domain     | `crates/engine/src/use_cases/tick_world/world.rs` (pre-V0 location — see [ARCHITECTURE.md](../../../ARCHITECTURE.md)) |
| Target     | `crates/engine/src/context/fleet/domain/ship.rs`                                                                      |
| Identifier | `ShipId` — see [`identifiers/ship-id.md`](../identifiers/ship-id.md)                                                  |

---

## Fields

| Field          | Type                       | Description                                                                              |
| -------------- | -------------------------- | ---------------------------------------------------------------------------------------- |
| `id`           | `ShipId` (string)          | Stable identifier                                                                        |
| `name`         | string                     | Display name                                                                             |
| `capabilities` | `Capability[]` (derived)   | What the ship can do: those of its engine; see [`Capability`](../entities/capability.md) |
| `state`        | `ShipState` (tagged union) | See state machine below                                                                  |

---

## State machine

A ship is assigned to a **[Line](../glossary.md)** (not a single route);
it then shuttles the line's cycle automatically (LIN, see
[`../../spec/ship-lines.md`](../../spec/ship-lines.md)). `Loading` and
`InTransit` carry the `line_id` so the ship knows which cycle it runs.

```
IdleAtBody { body_id }
    │ assign_ship_to_line  (every capability the line needs, body_id is a line stop)
    ▼
Loading { line_id, route_id, body_id }          ← 1-tick embarkation dwell
    │ advance_tick (× 1)
    ▼
InTransit { line_id, route_id, from_body_id, to_body_id, progress_ticks: 0, duration_ticks }
    │ advance_tick (× duration_ticks)
    ▼
arrive (+JOURNEY_REWARD) ──► Loading { … next leg }   ← auto-continue (assigned, LIN-022/023)
                         └─► IdleAtBody { … }          ← park (unassigned, LIN-041/042)
```

**`Loading`** is a 1-tick embarkation dwell, reused at **every** stop of
the cycle (departure + turnaround). Always exactly 1 tick today.

**`InTransit.duration_ticks`** is **transit-only**. On arrival an
assigned ship immediately re-enters `Loading` on the line's next leg
(one state-step per tick, LIN-024); an unassigned-mid-transit ship parks
`IdleAtBody` instead (LIN-041).

---

## Assignment rejection rules

`assign_ship_to_line` returns a typed [`LogisticsError`](../../error-model.md)
when any of (precedence capabilities → busy → location):

| Condition                                  | `LogisticsError` code           |
| ------------------------------------------ | ------------------------------- |
| Ship lacks a capability the line needs     | `MissingCapabilities`           |
| Ship is already `Loading` / `InTransit`    | `ShipBusy`                      |
| Ship's `body_id` is not a stop on the line | `ShipNotAtLineStop`             |
| Unknown ship / line id                     | `ShipNotFound` / `LineNotFound` |

`unassign_ship` returns `ShipNotAssigned` for an idle ship. All checks
run before any state mutation.

---

## Related

- [`ShipState`](#state-machine) (above)
- [`Capability`](../entities/capability.md)
- [`Route`](../entities/route.md) — `requires`
- [`Body`](../entities/body.md)
- [Glossary § Ship capabilities](../glossary.md#ship-capabilities)
