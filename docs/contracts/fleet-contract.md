# Contract — Fleet

> Domain: fleet
> Last updated by: ship-builder (SHB)

## Commands

| Command         | Args                                         | Return          | Errors (wire `code`)                                       |
| --------------- | -------------------------------------------- | --------------- | ---------------------------------------------------------- |
| `build_ship`    | `BuildShipArgs { engine_id, payload_id }`    | `WorldSnapshot` | `EngineNotFound`, `PayloadNotFound`, `InsufficientCredits` |
| `preview_build` | `PreviewBuildArgs { engine_id, payload_id }` | `BuildPreview`  | `EngineNotFound`, `PayloadNotFound`                        |
| `scrap_ship`    | `ScrapShipArgs { ship_id }`                  | `WorldSnapshot` | `ShipNotFound`, `ShipNotIdle`                              |

> `build_ship` (SHB-010/011/012/013/015) assembles one engine + one payload,
> debits the combined build cost, and spawns the ship idle at Earth.
> `preview_build` (SHB-017) is a pure read — it derives the candidate's stats
> and costs without creating a ship or charging credits, so it carries no
> credit error: an unaffordable candidate is a successful preview whose
> `blocker` says so (SHB-017). `scrap_ship` (SHB-040/041) removes an idle
> ship; `ShipNotIdle` rejects a ship that is loading or in transit (a
> scrappable ship must be idle and therefore unassigned). The code is distinct from `LogisticsError::ShipBusy`
> so the composite `TickWorldError` keeps unique discriminants (error-model.md).
> `ShipNotFound` is shared by name with `LogisticsError::ShipNotFound`: identical
> concept, identical wire shape (`{ code, ship_id }`), so the FE maps both to one
> message — a deliberate, FE-transparent overlap.
>
> `get_world_snapshot` and `advance_tick` keep their existing no-arg →
> `WorldSnapshot` signatures. Their _behavior_ changes — per-tick maintenance,
> fuel, ageing, and the size-scaled reward fold into the tick pass
> (SHB-023/030–035) — but their interface shape does not, so they are not
> re-specified here.

## Shared Types

```rust
// Ship now carries its fitted engine + payload (resolved for display) and
// each block's in-service age. Extends the pre-V0 Ship; `state` is unchanged
// (defined in the logistics contract). It also says what the player may do
// with it, so the view offers each control on the backend's verdict. This is
// the wire shape; the logistics contract and the bindings name it `ShipView`.
struct ShipView {
    id: ShipId,
    name: String,
    engine: ShipEngine,
    payload: ShipPayload,
    state: ShipState,
    line_id: Option<LineId>, // the line the ship runs, null when idle (LIN-044)
    can_scrap: bool,         // idle and unassigned (SHB-041)
    can_unassign: bool,      // running a line (LIN-044)
}

// Fitted engine as the view renders it (SHB-062): catalog display fields +
// in-service age. `tier` is the route tier the engine qualifies the ship for
// (SHB-013) — the fleet `Tier` value object that supersedes today's tier strings.
struct ShipEngine {
    id: EngineId,
    brand: String,
    model: String,
    mark: String,       // engine generation, e.g. "Mk I"
    power: u32,
    tier: Tier,
    age: Tick,
}

// Fitted payload as the view renders it (SHB-062).
struct ShipPayload {
    id: PayloadId,
    payload_type: PayloadType,
    size: u32,
    capacity: u32,
    age: Tick,
}

enum PayloadType {
    Passenger,
    Freight,
}

// Route tier an engine qualifies a ship for (SHB-013), ordered low → high.
// The fleet `Tier` value object that supersedes the tier strings logistics
// uses today (see note below). V1 populates only `Ferry`.
enum Tier {
    Ferry,
    Lunar,
    Planetar,
    System,
    Intergalactic,
}

// Catalog entries the builder lists (SHB-060). Fixed reference data (SHB-014),
// carried additively on every `WorldSnapshot`. (Wire names `EngineSpec` /
// `PayloadSpec` — the catalog spec doubles as the wire entry.)
struct EngineSpec {
    id: EngineId,
    brand: String,
    model: String,
    mark: String,
    power: u32,
    tier: Tier,
    build_cost: Credits,
}

struct PayloadSpec {
    id: PayloadId,
    payload_type: PayloadType,
    size: u32,
    capacity: u32,
    build_cost: Credits,
}

// Why a previewed candidate cannot be built right now (SHB-017). Tagged by
// `kind` in kebab-case (`insufficient-credits`), like `EligibilityBlocker`.
enum BuildBlocker {
    InsufficientCredits { required: Credits, available: Credits },
}

// `preview_build` result (SHB-017): the derived stats the builder previews
// for an un-built candidate. `speed` is the power/size ratio the view renders
// (e.g. 1.0, 0.5); `maintenance_per_tick` is the new-block (age 0) figure.
struct BuildPreview {
    speed: f32,
    capacity: u32,
    build_cost: Credits,
    maintenance_per_tick: Credits,
    fuel_per_leg: Credits,
    blocker: Option<BuildBlocker>, // null iff the candidate can be built (SHB-017)
}

// Additive extension to the existing `WorldSnapshot` (owned by the logistics
// contract): each ship gains `engine` + `payload`, and the snapshot gains the
// two static catalogs the builder lists.
struct WorldSnapshot {
    // …existing fields (tick, credits, bodies, routes, ships, lines,
    //   line_eligibilities)…
    engine_catalog: Vec<EngineSpec>,
    payload_catalog: Vec<PayloadSpec>,
}
```

> `build_ship` / `scrap_ship` return the full updated `WorldSnapshot` (the
> player's credits, fleet, and catalogs in one projection), matching every
> other mutating command in the project.
>
> **Cross-contract reconciliation**: introducing `Tier` as an enum supersedes
> the tier `String`s in the logistics contract
> (`EligibilityBlocker::TierTooLow { ship_class, required_tier }`). Since
> SHB-013 has the engine's tier feed LIN-012 eligibility, the logistics
> contract must adopt `Tier` in lockstep when this lands — tracked with the
> LIN amendment work noted in the SHB spec.

## Events

| Event       | Payload                                                                               |
| ----------- | ------------------------------------------------------------------------------------- |
| _none (V1)_ | Commands return the updated `WorldSnapshot` synchronously; no domain-event bus in V1. |

## Changelog

- 2026-06-27 — Added by `ship-builder` (SHB): `build_ship`, `preview_build`, `scrap_ship`. `WorldSnapshot` gains `engine_catalog` + `payload_catalog`, and each `Ship` gains `engine` (`ShipEngine`) + `payload` (`ShipPayload`) with per-block `age`. New shared types: `ShipEngine`, `ShipPayload`, `PayloadType`, `Tier`, `EngineCatalogEntry`, `PayloadCatalogEntry`, `BuildPreview`.
- 2026-06-27 — Reconciled with implementation: catalog wire types are `EngineSpec` / `PayloadSpec` (not `EngineCatalogEntry` / `PayloadCatalogEntry`); `scrap_ship` busy error is `ShipNotIdle` (distinct code from `LogisticsError::ShipBusy`).
- 2026-10-04 — `BuildPreview` gains `blocker` (`BuildBlocker`): the preview carries the affordability verdict (SHB-017), so the frontend no longer compares cost and credits.
- 2026-10-04 — Each ship gains `line_id`, `can_scrap` and `can_unassign`: the snapshot says what the player may do with a ship (SHB-041, LIN-044), so the frontend no longer reads it off the ship's state. The shared type is named `ShipView`, as on the wire (it was written `Ship`).
