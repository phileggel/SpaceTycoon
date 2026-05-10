# Runtime state

Mutable aggregates. Advanced by the tick loop, persisted via
`serde_json` snapshots, never loaded from `assets/data/`.

[← Back to codex](../README.md)

## Aggregates

| Aggregate                                       | Owner BC      | Status |
| ----------------------------------------------- | ------------- | ------ |
| [`Ship`](ship.md)                               | `fleet`       | _TBD_  |
| [`Stockpile`](stockpile.md)                     | `economy`     | _TBD_  |
| [`Price`](price.md)                             | `economy`     | _TBD_  |
| [`RouteAssignment`](route-assignment.md)        | `logistics`   | _TBD_  |

## Persistence

Save = aggregate snapshot + tick counter. The snapshot uses
`serde_json` and lives at the infrastructure boundary; domain
aggregates do not derive `Serialize` / `Deserialize` themselves —
infrastructure DTOs mirror the aggregate shape and convert.

The tick model and 10 Hz cadence are fixed in
[`../../roadmap.md`](../../roadmap.md) § Locked decisions.

## Cross-aggregate references

Aggregates reference each other by ID only — never by direct object
reference (kit B4). E.g. `Ship.state = InTransit { to: BodyId, … }`,
not `InTransit { to: &Body, … }`.
