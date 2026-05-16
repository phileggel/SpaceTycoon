# ShipClass

A ship's capability tier. Each [`Ship`](../runtime/ship.md) declares
its class; routes declare a `min_tier` requirement; a ship can use a
route iff its class tier rank ≥ the route's `min_tier` rank.

[← Entities](README.md) · [← Codex](../README.md)

---

## V0 implementation

V0 conflates class and tier — `ship.class` is one of the tier strings
directly (`"ferry"`, `"lunar"`, …). When ship classes diversify
(e.g. `ferry_mk1` vs `ferry_mk2` with different cargo capacities),
class becomes a separate ID and the **tier** becomes an attribute
looked up via `ShipClass` data:

```json
{ "id": "ferry_mk1", "tier": "ferry", "cargo_capacity": 10 }
```

For V0, the class string IS the tier. No separate `ShipClass` entity
yet — that lands when the `fleet` BC spec runs.

---

## Tier ladder

See [glossary § Ship capability tiers](../glossary.md#ship-capability-tiers)
for the full ladder (`ferry < lunar < planetar < system <
intergalactic`).

---

## V0 fleet

| ID      | Class   | Initial state           |
| ------- | ------- | ----------------------- |
| `ship1` | `ferry` | IdleAtBody at `"earth"` |

`ship1` is a ferry-class shuttle. It can use `earth-to-station` and
`station-to-earth` routes but is rejected from `station-to-moon` and
`moon-to-station` until a `lunar`-class vessel is added.

---

## Related

- [`Ship`](../runtime/ship.md)
- [`Route`](route.md) — `min_tier` gate
- [Glossary § Ship capability tiers](../glossary.md#ship-capability-tiers)
