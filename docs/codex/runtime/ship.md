# Ship

_TBD — fill when the `fleet` spec lands._

[← Runtime state](README.md) · [← Codex](../README.md)

## Skeleton

- **Owner BC**: `fleet`
- **Identifier**: [`ShipId`](../identifiers/ship-id.md)
- **Class reference**: [`ShipClass`](../entities/ship-class.md)
- **State machine** (initial sketch):
  - `Idle { at: BodyId }`
  - `InTransit { from: BodyId, to: BodyId, departed_at_tick: Tick }`

## Open questions

- Fuel — modelled in V0 or deferred?
- Cargo manifest shape — `Vec<(ResourceId, Tonnage)>` or `HashMap`?
- Does loading/unloading happen in `Idle` or via separate states?
