# BodyId

Unique identifier for a [`Body`](../entities/body.md). Lives in the
Shared Kernel because three BCs reference it.

[← Identifiers](README.md) · [← Codex](../README.md)

---

## Definition

- **Type**: `String` newtype
- **Format**: lowercase ASCII, `[a-z0-9_]+` — see
  [conventions § Identifier format](../conventions.md#identifier-format)
- **Defined in**: `src-tauri/src/shared/domain/body_id.rs` _(file lands with the cartography spec)_

## V0 values

| ID        | Display name | Position    |
| --------- | ------------ | ----------- |
| `"earth"` | Earth        | `[0, 0]`    |
| `"moon"`  | Moon         | `[100, 0]`  |

See [`entities/body.md`](../entities/body.md) for the full schema.

## Used by

| BC            | Role                                                      |
| ------------- | --------------------------------------------------------- |
| `cartography` | Owns. `Body.id`, `Route.from`, `Route.to`                 |
| `economy`     | Stockpile key, market key                                 |
| `fleet`       | `Ship` destination — `state = InTransit { to: BodyId }`   |

## Related

- [`Body`](../entities/body.md)
- [`Route`](../entities/route.md)
- [Conventions: identifier format](../conventions.md#identifier-format)
- [Conventions: Shared Kernel](../conventions.md#shared-kernel)
