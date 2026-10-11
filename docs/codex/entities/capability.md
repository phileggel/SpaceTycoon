# Capability

What a ship can do. A [`Ship`](../runtime/ship.md) has the capabilities its
blocks give it — today, its engine; a [`Route`](route.md) says the capabilities
it needs; a ship may take a line only if it has every capability the line's
legs need (SHB-013, LIN-012, LIN-055).

[← Entities](README.md) · [← Codex](../README.md)

---

## The set

Closed, and ordered as listed: every list of capabilities follows this order.

| Capability    | Shown as    | Meaning                                        |
| ------------- | ----------- | ---------------------------------------------- |
| `atmospheric` | Atmospheric | Flies between a body's surface and its orbit.  |
| `deep-space`  | Deep space  | Flies between bodies, beyond the orbit of one. |

A ship may have any of them, or none; a route may need any, or none. They are
not a ladder: a deep-space ship does not thereby reach a surface, nor an
atmospheric one the Moon. Further capabilities — interstellar among them — are
added to the set when the game reaches them.

---

## Where they live

| What                 | Field          | Data                        |
| -------------------- | -------------- | --------------------------- |
| What an engine gives | `capabilities` | `assets/data/balance.json`  |
| What a route needs   | `requires`     | `assets/data/v0_world.json` |
| What a ship has      | `capabilities` | derived from its engine     |
| What a line needs    | `requires`     | derived from its legs       |

The type is `Capability`, in the backend's shared kernel (`shared/domain/`).

---

## Related

- [`Ship`](../runtime/ship.md)
- [`Route`](route.md) — `requires`
- [Glossary § Ship capabilities](../glossary.md#ship-capabilities)
