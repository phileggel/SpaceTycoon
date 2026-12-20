# Price

The unit price of the resource at a body. Rules: [`docs/spec/market.md`](../../spec/market.md)
(MKT-020 to MKT-022).

[← Runtime state](README.md) · [← Codex](../README.md)

## Where it lives

- **Owner BC**: `economy` — `PriceRule` in `crates/engine/src/context/economy/domain/market.rs`
- **Keyed by**: [`BodyId`](../identifiers/body-id.md); V0 has one resource
- **Currency**: `Credits` per unit

The price is not stored: it is a function of the body's stock — the base price
times the target stock, divided by the stock, between a floor and a ceiling —
so it changes whenever the stock does. The four figures are in
`assets/data/balance.json`.
