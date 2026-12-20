# Contract — Logistics

> Domain: logistics
> Last updated by: ship-lines (LIN)

## Commands

| Command               | Args                                        | Return          | Errors (wire `code`)                                                                   |
| --------------------- | ------------------------------------------- | --------------- | -------------------------------------------------------------------------------------- |
| `assign_ship_to_line` | `AssignShipToLineArgs { ship_id, line_id }` | `WorldSnapshot` | `ShipNotFound`, `LineNotFound`, `ShipBusy`, `ShipNotAtLineStop`, `MissingCapabilities` |
| `unassign_ship`       | `UnassignShipArgs { ship_id }`              | `WorldSnapshot` | `ShipNotFound`, `ShipNotAssigned`                                                      |

> `get_world_snapshot` and `advance_tick` keep their existing no-arg →
> `WorldSnapshot` signatures (tick*world surface). Their \_behavior* changes
> per LIN-020–024 / LIN-030 (auto-shuttle, per-arrival reward) but their
> interface shape does not, so they are not re-specified here.
> `assign_ship_to_route` is **removed** — superseded by `assign_ship_to_line`
> (LIN-015).

## Shared Types

```rust
// A place ships can be at. Owned by cartography, which has no contract yet;
// declared here because `WorldSnapshot.bodies` carries it and LIN-025 reads
// its place. `position` is `[x, y]` in world units (codex § World units).
struct Body {
    id: BodyId,
    name: String,
    position: [f64; 2],
}

// New logistics reference entity: an ordered, closed cycle of routes (legs).
struct Line {
    id: LineId,
    name: String,
    route_ids: Vec<RouteId>,   // ordered legs; chain end->start, last returns to first
}

// One line as offered to one idle ship: may it be assigned, and why not (LIN-016).
struct LineEligibility {
    line_id: LineId,
    line_name: String,                     // the line's display name (LIN-028)
    eligible: bool,
    blocker: Option<EligibilityBlocker>,   // present iff eligible == false
}

// Why an idle ship cannot take a line (the LIN-012 / LIN-014 reasons). A ship
// that is not idle is offered no line at all, so "ship busy" is only ever a
// rejection of the command (`LogisticsError::ShipBusy`, LIN-013), never a blocker.
enum EligibilityBlocker {
    // the capabilities the line needs and the ship lacks, in the declared order
    // (`Capability`, fleet contract); never empty (LIN-012)
    MissingCapabilities { missing: Vec<Capability> },
    // ship's body is not a stop on the line; named for display (LIN-028)
    ShipNotAtLineStop { ship_body_id: BodyId, ship_body_name: String },
}

// A ship's state by id. Loading / InTransit carry the line the ship runs. The
// view shows `FleetShip.activity`, which resolves it to display names (LIN-027).
enum ShipState {
    IdleAtBody { body_id: BodyId },
    Loading {
        line_id: LineId,
        route_id: RouteId,
        body_id: BodyId,
        dwell_ticks: Tick,   // ticks spent in the turnaround dwell (SHB-051)
    },
    InTransit {
        line_id: LineId,
        route_id: RouteId,
        from_body_id: BodyId,
        to_body_id: BodyId,
        progress_ticks: Tick,
        duration_ticks: Tick,
    },
}

// A ship as the main view shows it: the fleet contract's `ShipView` fields,
// flattened, plus where it is and the lines it may take. `line_options` lists
// every line for an idle ship and is empty for a ship that runs a line (LIN-016).
struct FleetShip {
    ..ShipView,
    position: [f64; 2],                 // where the ship is, in world units (LIN-025)
    activity: ShipActivity,             // what it is doing, by name (LIN-027)
    line_name: Option<String>,          // the line it runs, by name (LIN-044)
    parks_on_arrival: bool,             // unassigned in transit, to park when it arrives (LIN-047)
    cargo_units: Option<u32>,           // units in the hold; null when empty (MKT-042)
    line_options: Vec<LineEligibility>,
}

// What a ship is doing, with the names to show (LIN-027) and, in transit, its
// tick counts (LIN-029). Tagged by `kind` in
// kebab-case (`idle`, `loading`, `in-transit`).
enum ShipActivity {
    Idle { body_name: String },
    Loading { body_name: String, route_name: String },
    InTransit { from_name: String, to_name: String, progress_ticks: Tick, duration_ticks: Tick },
}

// A line as the lines panel shows it: the `Line` fields, flattened, plus the
// names of the ships running it, in fleet order (LIN-019).
struct LineCard {
    ..Line,
    leg_count: u32,            // legs in the cycle (LIN-054)
    requires: Vec<Capability>, // what the line needs: what any of its legs needs (LIN-055, LIN-056)
    ship_names: Vec<String>,
}

// The market for the one resource. Owned by economy, which takes no command
// and so has no contract yet; declared here because `WorldSnapshot.market`
// carries them. `Credits` is whole credits, an `i64`, a JSON number.
struct MarketView {
    resource_name: String,
    rows: Vec<MarketRow>,              // in the order of the world's data (MKT-040)
    last_delivery: Option<Delivery>,   // null until a freighter has unloaded (MKT-041)
}

struct MarketRow {
    body_id: BodyId,   // identifies the row
    body_name: String,
    flow: Flow,
    stock: u32,
    price: Credits,    // unit price at this stock (MKT-020, MKT-021)
    trend: Trend,      // the price's movement over the current tick (MKT-023)
}

// Tagged by `kind` in kebab-case (`produces`, `uses`, `none`).
enum Flow {
    Produces { per_tick: u32 },
    Uses { per_tick: u32 },
    None,
}

// Wire: lowercase (`up`, `down`, `steady`).
enum Trend { Up, Down, Steady }

struct Delivery {
    ship_name: String,
    body_name: String,
    units: u32,
    bought_at: Credits,   // unit price loaded at
    sold_at: Credits,     // unit price sold at
    earned: Credits,
}

// World projection returned by every command, shaped for the main view: each
// ship with the lines it may take, each line with its ships, and the two build
// catalogs (fleet contract).
struct WorldSnapshot {
    tick: Tick,
    credits: Credits,
    in_debt: bool,                         // SHB-036
    bodies: Vec<Body>,
    routes: Vec<Route>,
    ships: Vec<FleetShip>,
    lines: Vec<LineCard>,
    engine_catalog: Vec<EngineSpec>,       // SHB-060 (fleet contract)
    payload_catalog: Vec<PayloadSpec>,     // SHB-060 (fleet contract)
    market: MarketView,                    // MKT-040, MKT-041
}
```

> `MissingCapabilities.missing` is measured against what the **line** needs —
> every capability any of its legs needs (LIN-055) — not a single route. The
> `MissingCapabilities` error of `assign_ship_to_line` carries the same field
> as the blocker. A `Route` (declared in no contract yet, #79) carries
> `requires: Vec<Capability>`, what a ship needs to fly it (LIN-057).

## Events

| Event       | Payload                                                                               |
| ----------- | ------------------------------------------------------------------------------------- |
| _none (V0)_ | Commands return the updated `WorldSnapshot` synchronously; no domain-event bus in V0. |

## Changelog

- 2026-06-06 — Added by `ship-lines` (LIN): `assign_ship_to_line`, `unassign_ship`. Removed `assign_ship_to_route`. `WorldSnapshot` gains `lines` + `line_eligibilities` (drops `route_eligibilities`); `ShipState.Loading` / `InTransit` gain `line_id`. `LineEligibility.blocker` modeled as `Option<EligibilityBlocker>` (matches existing route-eligibility shape; per contract-reviewer).
- 2026-06-27 — Amended by `ship-builder` (SHB): `ShipState.Loading` gains `dwell_ticks` (SHB-051); `WorldSnapshot.ships` becomes `Vec<ShipView>` and the snapshot gains `engine_catalog` + `payload_catalog` (shapes owned by the fleet contract).
- 2026-10-04 — Each ship in `WorldSnapshot.ships` reports `line_id` and `can_unassign` (LIN-044); shapes owned by the fleet contract.
- 2026-10-04 — Assignment is chosen per ship (LIN-016/018/019): `WorldSnapshot.ships` becomes `Vec<FleetShip>` (each ship with its `line_options`) and `lines` becomes `Vec<LineCard>` (each line with its `ship_names`); the snapshot-level `line_eligibilities`, which described the first ship only, is removed, and `EligibilityBlocker` loses `ShipBusy`, which a ship offered no line can no longer report. No command changes: `assign_ship_to_line` already names the ship.
- 2026-10-04 — Each ship reports its `position` in world units (LIN-025), and `Body` gains `position` and is declared here, so the map draws what the backend reports (LIN-062).
- 2026-10-04 — The snapshot carries the names the view shows: `FleetShip.activity` (`ShipActivity`) and `line_name` (LIN-027, LIN-044), `LineEligibility.line_name` and the blocker's `ship_body_name` (LIN-028), `LineCard.leg_count` (LIN-054). The view looks up no name in the snapshot and counts nothing.
- 2026-10-04 — The `ShipNotAtLineStop` error of `assign_ship_to_line` carries `ship_body_name` beside `ship_body_id`, so the refusal is worded without a lookup.
- 2026-10-04 — Added by `market` (MKT): `WorldSnapshot` gains `market` (`MarketView`, `MarketRow`, `Flow`, `Trend`, `Delivery`) and `FleetShip` gains `cargo_units` (MKT-040 to MKT-042). The market takes no command: it advances with the tick and a delivery is reported as snapshot state.
- 2026-10-11 — `TierTooLow` carries `ship_class` and `required_tier` as `Tier`, in the blocker and in the `assign_ship_to_line` error; the wire strings are unchanged (`"ferry"`, `"lunar"`, …).
- 2026-10-11 — `FleetShip` gains `parks_on_arrival` (LIN-047): the view says a ship unassigned in transit is to park, where its unassign control was (LIN-064). No command changes.
- 2026-10-11 — Capabilities replace tiers (TODO-007): the `TierTooLow` blocker and error become `MissingCapabilities { missing }` (LIN-012); `LineCard` gains `requires` (LIN-056); a route carries `requires` in place of `min_tier` (LIN-057). `assign_ship_to_line` keeps its arguments.
- 2026-12-20 — `WorldSnapshot` gains `in_debt` (SHB-036): the view marks a debt without judging the balance (SHB-071). No command changes.
