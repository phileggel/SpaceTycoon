# Body

A static place in the world. V0 has three: Earth, the Earth Space
Station, and the Moon.

[← Entities](README.md) · [← Codex](../README.md)

---

## Where it lives

| Layer              | Path                                                                |
| ------------------ | ------------------------------------------------------------------- |
| JSON               | `assets/data/bodies.json`                                           |
| Loader (DTO + map) | `src-tauri/src/context/cartography/infrastructure/bodies_loader.rs` |
| Domain VO          | `src-tauri/src/context/cartography/domain/body.rs`                  |
| Identifier         | [`BodyId`](../identifiers/body-id.md) — Shared Kernel               |

_Source files land with the cartography spec — paths are reserved._

---

## Fields

| Field           | JSON type   | In domain?  | Description                                                                          | V0 example |
| --------------- | ----------- | ----------- | ------------------------------------------------------------------------------------ | ---------- |
| `id`            | string      | ✓           | [`BodyId`](../identifiers/body-id.md)                                                | `"earth"`  |
| `name`          | string      | ✓           | Display name (not localised in V0)                                                   | `"Earth"`  |
| `kind`          | enum string | ✗ (FE only) | Procedural-shader hint: `"planet"` / `"moon"` / `"asteroid"`                         | `"planet"` |
| `position`      | `[x, y]`    | ✓           | 2D world units — see [conventions § World units](../conventions.md#world-units)      | `[0, 0]`   |
| `visual.radius` | number      | ✗ (FE only) | Render radius in world units                                                         | `32`       |
| `visual.tint`   | enum string | ✗ (FE only) | Palette token — see [conventions § Palette tokens](../conventions.md#palette-tokens) | `"deep"`   |

The `visual.*` subobject is dropped by the domain mapper — only the
frontend (`src/features/space_view/`) reads it via a Tauri command.

---

## V0 values (per `assets/data/v0_world.json`)

Bodies in V0 are minimal: `{ id, name }`. The richer schema below
(positions, visuals, `kind`) is the **target** for when the
cartography spec lands — current bodies omit those fields until then.

| ID                | Display name           | Notes                                |
| ----------------- | ---------------------- | ------------------------------------ |
| `earth`           | Earth                  | Ferry origin                         |
| `earth-station`   | Earth Space Station    | Tier transfer node (ferry ↔ lunar)   |
| `moon`            | Moon                   | Lunar destination                    |

## JSON example (target shape)

```json
[
  {
    "id": "earth",
    "name": "Earth",
    "kind": "planet",
    "position": [0, 0],
    "visual": { "radius": 32, "tint": "deep" }
  },
  {
    "id": "earth-station",
    "name": "Earth Space Station",
    "kind": "station",
    "position": [40, 0],
    "visual": { "radius": 8, "tint": "accent" }
  },
  {
    "id": "moon",
    "name": "Moon",
    "kind": "moon",
    "position": [100, 0],
    "visual": { "radius": 12, "tint": "accent" }
  }
]
```

---

## Used by

- [`Route`](route.md) — references two `BodyId`s (`from`, `to`)
- [`Ship`](../runtime/ship.md) — `state` may reference a `BodyId`
- [`Stockpile`](../runtime/stockpile.md) — keyed by `BodyId`

---

## Related

- [`BodyId`](../identifiers/body-id.md)
- [Conventions: world units](../conventions.md#world-units)
- [Conventions: palette tokens](../conventions.md#palette-tokens)
