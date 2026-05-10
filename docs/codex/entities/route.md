# Route

_TBD — fill when the `cartography` spec covers routes._

[← Entities](README.md) · [← Codex](../README.md)

## Skeleton

- **Owner BC**: `cartography`
- **JSON**: `assets/data/routes.json`
- **Identifier**: [`RouteId`](../identifiers/route-id.md)
- **References**: two [`BodyId`](../identifiers/body-id.md) values (`from`, `to`)

## Open questions

- Are routes a separate JSON file, or derived from pairs of bodies?
- Are routes directed (Earth→Moon ≠ Moon→Earth) or symmetric?
- Where does travel time live — on the route or computed from body distance?
