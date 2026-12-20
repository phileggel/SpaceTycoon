# Stockpile

How much of the resource a body holds. Rules: [`docs/spec/market.md`](../../spec/market.md)
(MKT-010, MKT-011).

[← Runtime state](README.md) · [← Codex](../README.md)

## Where it lives

- **Owner BC**: `economy` — `Market` in `crates/engine/src/context/economy/domain/market.rs`
- **Keyed by**: [`BodyId`](../identifiers/body-id.md); V0 has one resource, so the resource is not part of the key
- **Quantity**: whole units (`u32`)
- **Data**: the `markets` list of `assets/data/v0_world.json` (starting stock and flow per tick)

One market per body holds the stock and the flow together. The stock is kept
between zero and `max_stock` (`assets/data/balance.json`).
