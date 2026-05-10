# Stockpile

_TBD — fill when the `economy` spec lands._

[← Runtime state](README.md) · [← Codex](../README.md)

## Skeleton

- **Owner BC**: `economy`
- **Keyed by**: ([`BodyId`](../identifiers/body-id.md), [`ResourceId`](../identifiers/resource-id.md))
- **Quantity**: `Tonnage`

## Open questions

- One aggregate per (body, resource), or one aggregate per body containing all resources?
- Capacity limits per body, or unbounded for V0?
