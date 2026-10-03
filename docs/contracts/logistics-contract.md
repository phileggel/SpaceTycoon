# Contract — Logistics

> Domain: logistics
> Last updated by: ship-lines (LIN)

## Commands

| Command               | Args                                        | Return          | Errors (wire `code`)                                                          |
| --------------------- | ------------------------------------------- | --------------- | ----------------------------------------------------------------------------- |
| `assign_ship_to_line` | `AssignShipToLineArgs { ship_id, line_id }` | `WorldSnapshot` | `ShipNotFound`, `LineNotFound`, `ShipBusy`, `ShipNotAtLineStop`, `TierTooLow` |
| `unassign_ship`       | `UnassignShipArgs { ship_id }`              | `WorldSnapshot` | `ShipNotFound`, `ShipNotAssigned`                                             |

> `get_world_snapshot` and `advance_tick` keep their existing no-arg →
> `WorldSnapshot` signatures (tick*world surface). Their \_behavior* changes
> per LIN-020–024 / LIN-030 (auto-shuttle, per-arrival reward) but their
> interface shape does not, so they are not re-specified here.
> `assign_ship_to_route` is **removed** — superseded by `assign_ship_to_line`
> (LIN-015).

## Shared Types

```rust
// New logistics reference entity: an ordered, closed cycle of routes (legs).
struct Line {
    id: LineId,
    name: String,
    route_ids: Vec<RouteId>,   // ordered legs; chain end->start, last returns to first
}

// Per-line eligibility for the player ship (mirrors today's route eligibility).
struct LineEligibility {
    line_id: LineId,
    eligible: bool,
    blocker: Option<EligibilityBlocker>,   // present iff eligible == false
}

// Why a line cannot be assigned (the LIN-012 / LIN-013 / LIN-014 reasons).
enum EligibilityBlocker {
    TierTooLow { ship_class: String, required_tier: String },
    ShipBusy,                                    // ship not idle
    ShipNotAtLineStop { ship_body_id: BodyId },  // ship's body is not a stop on the line
}

// Ship activity exposed in the snapshot. Loading / InTransit now carry the
// assigned line so the FE can render position-in-cycle (LIN-016).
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

// World projection returned by every command. Adds `lines` + `line_eligibilities`;
// `route_eligibilities` is removed with per-route assignment. SHB makes `ships`
// a resolved `ShipView` (engine/payload/age) and adds the two build catalogs —
// see the fleet contract for those shapes.
struct WorldSnapshot {
    tick: Tick,
    credits: Credits,
    bodies: Vec<Body>,
    routes: Vec<Route>,
    ships: Vec<ShipView>,                  // SHB: resolved engine + payload + age, plus `line_id`,
                                           // `can_scrap`, `can_unassign` (fleet contract)
    lines: Vec<Line>,
    line_eligibilities: Vec<LineEligibility>,
    engine_catalog: Vec<EngineSpec>,       // SHB-060 (fleet contract)
    payload_catalog: Vec<PayloadSpec>,     // SHB-060 (fleet contract)
}
```

> `TierTooLow.required_tier` is the line's **derived** required tier — the
> highest `min_tier` across its legs (LIN-012 / LIN-051) — not a single
> route's `min_tier`.

## Events

| Event       | Payload                                                                               |
| ----------- | ------------------------------------------------------------------------------------- |
| _none (V0)_ | Commands return the updated `WorldSnapshot` synchronously; no domain-event bus in V0. |

## Changelog

- 2026-06-06 — Added by `ship-lines` (LIN): `assign_ship_to_line`, `unassign_ship`. Removed `assign_ship_to_route`. `WorldSnapshot` gains `lines` + `line_eligibilities` (drops `route_eligibilities`); `ShipState.Loading` / `InTransit` gain `line_id`. `LineEligibility.blocker` modeled as `Option<EligibilityBlocker>` (matches existing route-eligibility shape; per contract-reviewer).
- 2026-06-27 — Amended by `ship-builder` (SHB): `ShipState.Loading` gains `dwell_ticks` (SHB-051); `WorldSnapshot.ships` becomes `Vec<ShipView>` and the snapshot gains `engine_catalog` + `payload_catalog` (shapes owned by the fleet contract).
- 2026-10-04 — Each ship in `WorldSnapshot.ships` reports `line_id` and `can_unassign` (LIN-044); shapes owned by the fleet contract.
