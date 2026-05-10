# Identifiers

Shared Kernel IDs — the small set of newtypes every bounded context
agrees on. Each ID lives in `src-tauri/src/shared/domain/`; full
entities live inside the BC that owns them.

[← Back to codex](../README.md)

## Identifiers

| ID                                  | Owner BC      | Cross-BC consumers              | Status |
| ----------------------------------- | ------------- | ------------------------------- | ------ |
| [`BodyId`](body-id.md)              | `cartography` | `economy`, `fleet`              | ✓      |
| [`ShipId`](ship-id.md)              | `fleet`       | `logistics`                     | _TBD_  |
| [`RouteId`](route-id.md)            | `cartography` | `logistics`                     | _TBD_  |
| [`ResourceId`](resource-id.md)      | `economy`     | `fleet` (cargo manifest)        | _TBD_  |

## Why these are Shared Kernel

Every cross-BC reference uses an ID, never a struct. Two BCs sharing
a `String` (the ID) is cheap; sharing a `Body` struct couples them
tightly. The id is the join key.

See [conventions § Shared Kernel](../conventions.md#shared-kernel) for
the framing and [`../../ddd-reference.md`](../../ddd-reference.md) §
Shared Kernel for the kit's canonical definition.

## Format

All IDs are `String` newtypes matching `[a-z0-9_]+`. See
[conventions § Identifier format](../conventions.md#identifier-format).
