# Price

_TBD — fill when the `economy` spec lands._

[← Runtime state](README.md) · [← Codex](../README.md)

## Skeleton

- **Owner BC**: `economy`
- **Keyed by**: ([`BodyId`](../identifiers/body-id.md), [`ResourceId`](../identifiers/resource-id.md))
- **Currency**: `Credits` per `Tonnage`

## Open questions

- Equilibrium model — naive (function of stockpile) or with smoothing?
- Update cadence — every tick, or on stockpile-change events?
- Floor / ceiling values?
