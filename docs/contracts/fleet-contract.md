# Contract — Fleet

> Domain: fleet
> Last updated by: ship-builder (SHB)

## Commands

| Command         | Args                                         | Return          | Errors (wire `code`)                                       |
| --------------- | -------------------------------------------- | --------------- | ---------------------------------------------------------- |
| `build_ship`    | `BuildShipArgs { engine_id, payload_id }`    | `WorldSnapshot` | `EngineNotFound`, `PayloadNotFound`, `InsufficientCredits` |
| `preview_build` | `PreviewBuildArgs { engine_id, payload_id }` | `BuildPreview`  | `EngineNotFound`, `PayloadNotFound`                        |
| `scrap_ship`    | `ScrapShipArgs { ship_id }`                  | `WorldSnapshot` | `ShipNotFound`, `ShipNotIdle`                              |
| `begin_build`   | —                                            | `Cadence`       | `UnknownError`                                             |
| `end_build`     | —                                            | `Cadence`       | `UnknownError`                                             |

> `build_ship` (SHB-010/011/012/013/015) assembles one engine + one payload,
> debits the combined build cost, and delivers the ship idle where its engine
> can be: at Earth when it gives `atmospheric`, at the station otherwise.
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

> `begin_build` (SHB-064) and `end_build` (SHB-065) say that a ship is being
> composed, or no longer is. Each returns the cadence the world now runs at
> (`Cadence`: the speed and its tick period): pause while composing, the
> selected speed afterwards (ENG-032). Both are idempotent (SHB-067);
> `end_build` with no build open changes nothing, and a starting view calls it
> so the world is never left paused for a build nobody sees (SHB-068) — which
> is also how that view learns the speed and its tick period.
> `UnknownError` means the scheduler is gone. The rule they drive is about
> whether the world advances, so they are implemented by the engine use case
> (`tick_world`), not inside the fleet context.

## Shared Types

```rust
// A speed the world can run at. Wire: lowercase (`pause`, `slow`, `medium`,
// `fast`).
enum SimSpeed { Pause, Slow, Medium, Fast }

// The speed the world runs at and the time between two of its ticks, null
// when it emits none (ENG-032). Owned by the engine (ENG-030), which has no
// contract yet; declared here because `begin_build` / `end_build` return it.
struct Cadence {
    speed: SimSpeed,
    tick_period_ms: Option<u32>,
    speeds: Vec<SimSpeed>,   // every selectable speed, in display order (ENG-034)
}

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
    capabilities: Vec<Capability>, // what the ship can do: those of its engine, in the declared order (SHB-018)
    line_id: Option<LineId>, // the line the ship runs, null when idle (LIN-044)
    can_scrap: bool,         // idle and unassigned (SHB-041)
    can_unassign: bool,      // running a line and not to park on arrival (LIN-048)
    leg_progress_percent: u8, // share of the current leg travelled, rounded down; 0 when not in transit (LIN-026)
}

// Fitted engine as the view renders it (SHB-062): catalog display fields +
// in-service age. What it lets the ship do is on the ship (`capabilities`).
struct ShipEngine {
    id: EngineId,
    brand: String,
    model: String,
    mark: String,       // engine generation, e.g. "Mk I"
    power: u32,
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

// What a ship can do (SHB-013). A closed set, in this order; every list of
// capabilities on the wire follows it. A shared-kernel type (`shared/domain`):
// an engine gives them, a route needs them, logistics reports the missing ones.
// Wire: kebab-case (`"atmospheric"`, `"deep-space"`). The interface names them
// from its translations ("Atmospheric", "Deep space").
enum Capability {
    Atmospheric, // flies between a body's surface and its orbit
    DeepSpace,   // flies between bodies, beyond the orbit of one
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
    capabilities: Vec<Capability>, // what it gives a ship; may be empty (SHB-019)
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
    // …existing fields (tick, credits, bodies, routes, ships, lines)…
    engine_catalog: Vec<EngineSpec>,
    payload_catalog: Vec<PayloadSpec>,
}
```

> `build_ship` / `scrap_ship` return the full updated `WorldSnapshot` (the
> player's credits, fleet, and catalogs in one projection), matching every
> other mutating command in the project.

## Events

| Event       | Payload                                                                              |
| ----------- | ------------------------------------------------------------------------------------ |
| _none (V1)_ | No domain-event bus in V1. The resulting world reaches the view on the world stream. |

## Changelog

- 2026-06-27 — Added by `ship-builder` (SHB): `build_ship`, `preview_build`, `scrap_ship`. `WorldSnapshot` gains `engine_catalog` + `payload_catalog`, and each `Ship` gains `engine` (`ShipEngine`) + `payload` (`ShipPayload`) with per-block `age`. New shared types: `ShipEngine`, `ShipPayload`, `PayloadType`, `Tier`, `EngineCatalogEntry`, `PayloadCatalogEntry`, `BuildPreview`.
- 2026-06-27 — Reconciled with implementation: catalog wire types are `EngineSpec` / `PayloadSpec` (not `EngineCatalogEntry` / `PayloadCatalogEntry`); `scrap_ship` busy error is `ShipNotIdle` (distinct code from `LogisticsError::ShipBusy`).
- 2026-10-04 — `BuildPreview` gains `blocker` (`BuildBlocker`): the preview carries the affordability verdict (SHB-017), so the frontend no longer compares cost and credits.
- 2026-10-04 — Each ship gains `line_id`, `can_scrap` and `can_unassign`: the snapshot says what the player may do with a ship (SHB-041, LIN-044), so the frontend no longer reads it off the ship's state. The shared type is named `ShipView`, as on the wire (it was written `Ship`).
- 2026-10-04 — Added `begin_build` and `end_build` (SHB-064 to SHB-068): the backend pauses the world while a ship is composed and restores the selected speed, instead of the frontend remembering it.
- 2026-10-04 — `ShipView` gains `leg_progress_percent` (LIN-026): the progress bar shows the backend's figure (LIN-061).
- 2026-10-04 — `begin_build` and `end_build` answer a `Cadence` — the speed with its tick period (ENG-032) — so the map paces ship markers on the backend's figure (ENG-027).
- 2026-10-04 — `Cadence` gains `speeds` (ENG-034): the speed control lists what the backend sends.
- 2026-10-11 — `Tier` is a shared-kernel type: `Route.min_tier` and the logistics `TierTooLow` carry it too. No command and no wire string changes.
- 2026-10-11 — `can_unassign` is false for a ship that is to park on arrival (LIN-048); `unassign_ship` still accepts it (LIN-046).
- 2026-10-11 — Capabilities replace tiers (TODO-007): `Tier` is gone; `Capability` is declared here; `EngineSpec` gains `capabilities` and loses `tier`, `ShipEngine` loses `tier`, `ShipView` gains `capabilities` (SHB-013, SHB-018, SHB-019). No command changes.
- 2026-10-11 — `build_ship` delivers a ship whose engine does not give `atmospheric` at the station (SHB-015). No argument, return value or error changes.
