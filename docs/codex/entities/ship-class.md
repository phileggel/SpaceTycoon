# ShipClass

_TBD — fill when the `fleet` spec lands._

[← Entities](README.md) · [← Codex](../README.md)

## Skeleton

- **Owner BC**: `fleet`
- **JSON**: `assets/data/ship_classes.json`
- **Referenced from**: [`Ship`](../runtime/ship.md) (each ship has a `class: ShipClassId`)
- V0: one class only (per [`../../roadmap.md`](../../roadmap.md))

## Open questions

- Cargo capacity, fuel capacity, max speed — flat numbers or curves?
- Does the class own travel-time math, or is that on the route?
