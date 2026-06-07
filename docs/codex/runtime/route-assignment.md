# LineAssignment

A ship's assignment to a **[Line](../glossary.md)** — the running state
that makes it shuttle the line's cyclic itinerary. Defined by the
`logistics` spec [`../spec/ship-lines.md`](../../spec/ship-lines.md) (LIN).

[← Runtime state](README.md) · [← Codex](../README.md)

> Renamed from `RouteAssignment`: the unit a ship is assigned to is a
> **Line** (an ordered, cyclic sequence of routes), not a single route.
> Single-leg route assignment was retired by LIN-015.

## Shape

- **Owner BC**: `logistics`
- **Links**: [`ShipId`](../identifiers/ship-id.md) → [`LineId`](../glossary.md)
- A ship is assigned to at most one Line at a time; its position in the
  cycle is per-ship runtime state carried on the ship's
  [`Loading`/`InTransit`](ship.md) state (each gains the `line_id`).

## Resolved (by LIN)

- **One assignment per ship, or a queue?** One Line per ship at a time
  (LIN-013 rejects assigning a ship already in motion). No order queue.
- **Cancel / reassign during transit?** Unassigning mid-transit finishes
  the current leg, earns the arrival reward, then parks the ship idle
  (LIN-041); unassigning during the embarkation dwell parks it
  immediately (LIN-042). A parked ship is re-assignable at once (LIN-011).
- **Concurrent ships per line?** Unlimited — each tracks its own
  position (LIN-017).

## Deferred

- Haul orders (resource, quantity) — land with the `economy` spec, not here.
- Player-authored Lines (create / edit / delete) — V0 lines are fixed
  reference data (LIN-052).

## Related

- [`Ship`](ship.md) — carries the per-ship cycle position
- [`Route`](../entities/route.md) — a line's legs
- [Glossary § Line / Leg / Stop](../glossary.md#game-vocabulary)
