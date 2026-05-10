# RouteAssignment

_TBD — fill when the `logistics` spec lands._

[← Runtime state](README.md) · [← Codex](../README.md)

## Skeleton

- **Owner BC**: `logistics`
- **Links**: [`ShipId`](../identifiers/ship-id.md) → [`RouteId`](../identifiers/route-id.md)

## Open questions

- One assignment per ship, or queue of orders?
- How does cancel / reassign during transit work?
- Where do haul orders (resource, quantity) live — here or in `economy`?
