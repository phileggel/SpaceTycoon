# Conventions

Cross-cutting rules every entity and identifier in the codex obeys.

[← Back to codex](README.md)

---

## Identifier format

Identifiers (`BodyId`, `ShipId`, `RouteId`, `ResourceId`) are
**lowercase ASCII strings** matching `[a-z0-9_]+`. Hyphens are not
used so identifiers round-trip cleanly through Rust module paths.

Examples: `"earth"`, `"moon"`, `"ore"`, `"freighter_mk1"`.

---

## World units

`position` and other spatial fields use **abstract 2D world units**
(unitless `f64` pair `[x, y]`). Earth sits at the origin; Moon at
`[100, 0]`. The backend places each ship on a body or between two
(LIN-025); the renderer frames these places and scales them to pixels.
Travel time comes from each route's configured base time (SHB-052), not
from the distance between two positions.

V0 has no orbital mechanics — bodies are static.

---

## Palette tokens

Visual fields use palette tokens, never hex codes. Locked palette:

| Token      | Hex       | Use                       |
| ---------- | --------- | ------------------------- |
| `"deep"`   | `#0A1628` | Background, planets       |
| `"accent"` | `#FF8C42` | Highlight, moon, UI focus |

Source of truth for the hex values: `src/ui/theme.ts`. Adding a token
means adding it in three places: `theme.ts`, this table, and any
JSON schema that accepts the new token.

---

## Time units

| Type      | Unit                               | Source                                               |
| --------- | ---------------------------------- | ---------------------------------------------------- |
| `Tick`    | One logical step at 10 Hz (100 ms) | Locked in [`ARCHITECTURE.md`](../../ARCHITECTURE.md) |
| Real time | not used in domain                 | renderer-only                                        |

The domain only knows ticks. Anything wall-clock lives in the
infrastructure or frontend layers.

---

## Currency and mass

| Type      | Backing     | Notes                              |
| --------- | ----------- | ---------------------------------- |
| `Credits` | `i64` micro | 1 credit = 1_000_000 micro-credits |
| `Tonnage` | `u64` kg    | Cargo and fuel both use this       |

Both are domain newtypes (no serde). Conversion to/from JSON happens
at the infrastructure boundary.

---

## Shared Kernel

The Shared Kernel is the small set of types every BC agrees on. In
this project it holds **only identifiers** — see
[`identifiers/`](identifiers/README.md).

Why not full entities? Each BC owns its own view of a concept. Two BCs
agreeing on a `BodyId` (a string) is cheap; agreeing on a full
`Body` struct couples them tightly. The id is the join key; the
struct is private to its owner.

See `../backend-rules.md` (B42, B43) and `../ddd-reference.md` §
Shared Kernel for the framing.
