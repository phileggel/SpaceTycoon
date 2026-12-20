use serde::{Deserialize, Serialize};

use super::engine::{FittedEngine, ShipEngine};
use super::payload::{FittedPayload, ShipPayload};
use crate::shared::domain::Capabilities;

/// A vessel assembled from one engine and one payload (SHB-010). The fitted
/// blocks are catalog references carrying their own age; static attributes
/// resolve from the catalog at projection time.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct Ship {
    pub id: String,
    pub name: String,
    pub engine: FittedEngine,
    pub payload: FittedPayload,
    pub state: ShipState,
}

impl Ship {
    /// Assemble a freshly built ship, idle at `body_id`, blocks at age 0
    /// (SHB-010/015/035).
    pub fn assemble(
        id: String,
        name: String,
        engine_id: String,
        payload_id: String,
        body_id: String,
    ) -> Self {
        Self {
            id,
            name,
            engine: FittedEngine { engine_id, age: 0 },
            payload: FittedPayload { payload_id, age: 0 },
            state: ShipState::IdleAtBody { body_id },
        }
    }

    /// The line this ship runs, if any (LIN-044): known while it is loading or
    /// in transit.
    pub fn line_id(&self) -> Option<&str> {
        match &self.state {
            ShipState::IdleAtBody { .. } => None,
            ShipState::Loading { line_id, .. } | ShipState::InTransit { line_id, .. } => {
                Some(line_id)
            }
        }
    }

    /// Scrapping requires an idle, unassigned ship (SHB-041).
    pub fn can_scrap(&self) -> bool {
        matches!(self.state, ShipState::IdleAtBody { .. })
    }

    /// The ticks travelled and the length of the current leg, for a ship in
    /// transit on a leg that takes time.
    fn leg_ticks(&self) -> Option<(u32, u32)> {
        match &self.state {
            ShipState::InTransit {
                progress_ticks,
                duration_ticks,
                ..
            } if *duration_ticks > 0 => {
                Some(((*progress_ticks).min(*duration_ticks), *duration_ticks))
            }
            _ => None,
        }
    }

    /// The share of its current leg the ship has travelled, from 0 to 1
    /// (LIN-025): 0 when it is not in transit.
    pub fn leg_fraction(&self) -> f64 {
        self.leg_ticks().map_or(0.0, |(done, duration)| {
            f64::from(done) / f64::from(duration)
        })
    }

    /// That share in whole percent, rounded down (LIN-026).
    pub fn leg_progress_percent(&self) -> u8 {
        self.leg_ticks().map_or(0, |(done, duration)| {
            u8::try_from(u64::from(done) * 100 / u64::from(duration)).unwrap_or(100)
        })
    }

    /// Whether the ship runs a line: exactly then is an unassign accepted
    /// (LIN-043, LIN-046).
    pub fn runs_a_line(&self) -> bool {
        self.line_id().is_some()
    }
}

/// A ship's activity. `Loading` is the turnaround dwell (SHB-051); `Loading`
/// and `InTransit` carry the line the ship runs.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind")]
pub enum ShipState {
    IdleAtBody {
        body_id: String,
    },
    Loading {
        line_id: String,
        route_id: String,
        body_id: String,
        /// Ticks already spent in the turnaround dwell (SHB-051). Departs once
        /// this reaches the configured `turnaround_ticks`.
        dwell_ticks: u32,
    },
    InTransit {
        line_id: String,
        route_id: String,
        from_body_id: String,
        to_body_id: String,
        progress_ticks: u32,
        duration_ticks: u32,
    },
}

/// A ship resolved for the wire (SHB-062): fitted blocks expanded to their
/// catalog attributes + age, with what the player may do with it. Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct ShipView {
    pub id: String,
    pub name: String,
    pub engine: ShipEngine,
    pub payload: ShipPayload,
    pub state: ShipState,
    /// What the ship can do: the capabilities its engine gives (SHB-018).
    pub capabilities: Capabilities,
    /// The line the ship runs, if any (LIN-044).
    pub line_id: Option<String>,
    /// Whether the ship may be scrapped right now (SHB-041).
    pub can_scrap: bool,
    /// Whether the ship may be unassigned right now (LIN-048).
    pub can_unassign: bool,
    /// The share of its current leg the ship has travelled, in whole percent
    /// (LIN-026).
    pub leg_progress_percent: u8,
}

/// Why a candidate cannot be built right now (SHB-017). Serialized with a
/// kebab-case `kind` tag so the FE narrows on `blocker.kind`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BuildBlocker {
    /// Current credits are below the combined build cost (SHB-012).
    InsufficientCredits { required: i64, available: i64 },
}

impl BuildBlocker {
    /// The one affordability rule (SHB-012): a build is blocked when credits
    /// do not cover its cost. The preview reports it; the build enforces it.
    pub fn for_cost(cost: i64, available: i64) -> Option<Self> {
        (available < cost).then_some(Self::InsufficientCredits {
            required: cost,
            available,
        })
    }
}

/// Derived stats for an un-built candidate (SHB-017), shown by the builder
/// before committing. `speed` is the rendered `power / size` ratio; the money
/// fields are credits.
#[derive(Debug, Clone, Serialize, PartialEq, specta::Type)]
pub struct BuildPreview {
    pub speed: f32,
    pub capacity: u32,
    pub build_cost: i64,
    pub maintenance_per_tick: i64,
    pub fuel_per_leg: i64,
    /// Present iff the candidate cannot be built right now (SHB-017).
    pub blocker: Option<BuildBlocker>,
}

/// Ship speed (SHB-020): engine power ÷ payload size.
pub fn speed(power: u32, size: u32) -> f32 {
    power as f32 / size.max(1) as f32
}

/// Effective transit ticks for a leg (SHB-021): `ceil(base_travel / speed)`
/// = `ceil(base × size / power)`. Speed shortens transit, not turnaround.
/// `size` is the payload mass (`payload_mass`, currently the identity).
/// Computed in `u64` so the intermediate product cannot overflow.
pub fn transit_ticks(base_travel: u32, power: u32, size: u32) -> u32 {
    let power = u64::from(power.max(1));
    (u64::from(base_travel) * u64::from(size)).div_ceil(power) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_speed_is_power_over_size() {
        assert_eq!(speed(1, 1), 1.0);
        assert_eq!(speed(3, 1), 3.0);
        assert_eq!(speed(1, 2), 0.5);
    }

    #[test]
    fn test_transit_ticks_rounds_up() {
        // base 3, baseline (power 1, size 1) → 3 (unchanged from speed 1).
        assert_eq!(transit_ticks(3, 1, 1), 3);
        // power 2, size 1 → ceil(3/2) = 2.
        assert_eq!(transit_ticks(3, 2, 1), 2);
        // power 3, size 1 → ceil(3/3) = 1.
        assert_eq!(transit_ticks(3, 3, 1), 1);
        // power 1, size 2 → ceil(6/1) = 6 (heavier payload, slower).
        assert_eq!(transit_ticks(3, 1, 2), 6);
    }

    #[test]
    fn test_assemble_starts_idle_at_age_zero() {
        let ship = Ship::assemble(
            "ship2".into(),
            "Ship 2".into(),
            "chemical-mk1".into(),
            "passenger-1".into(),
            "earth".into(),
        );
        assert_eq!(ship.engine.age, 0);
        assert_eq!(ship.payload.age, 0);
        assert_eq!(
            ship.state,
            ShipState::IdleAtBody {
                body_id: "earth".into()
            }
        );
    }

    fn ship_in(state: ShipState) -> Ship {
        let mut ship = Ship::assemble(
            "ship1".into(),
            "Ship 1".into(),
            "chemical-mk1".into(),
            "passenger-1".into(),
            "earth".into(),
        );
        ship.state = state;
        ship
    }

    fn loading() -> ShipState {
        ShipState::Loading {
            line_id: "ferry-line".into(),
            route_id: "earth-to-station".into(),
            body_id: "earth".into(),
            dwell_ticks: 0,
        }
    }

    fn in_transit() -> ShipState {
        ShipState::InTransit {
            line_id: "ferry-line".into(),
            route_id: "earth-to-station".into(),
            from_body_id: "earth".into(),
            to_body_id: "earth-station".into(),
            progress_ticks: 1,
            duration_ticks: 3,
        }
    }

    // SHB-041: only an idle, unassigned ship may be scrapped.
    #[test]
    fn test_can_scrap_only_when_idle() {
        let idle = ShipState::IdleAtBody {
            body_id: "earth".into(),
        };
        assert!(ship_in(idle).can_scrap());
        assert!(!ship_in(loading()).can_scrap());
        assert!(!ship_in(in_transit()).can_scrap());
    }

    // LIN-043: unassigning is accepted exactly while a ship runs a line.
    #[test]
    fn test_runs_a_line_while_loading_or_in_transit() {
        let idle = ShipState::IdleAtBody {
            body_id: "earth".into(),
        };
        assert!(!ship_in(idle).runs_a_line());
        assert!(ship_in(loading()).runs_a_line());
        assert!(ship_in(in_transit()).runs_a_line());
    }

    // LIN-026: the share is whole percent, rounded down, 0 unless in transit.
    #[test]
    fn test_leg_progress_percent_follows_the_leg() {
        let idle = ShipState::IdleAtBody {
            body_id: "earth".into(),
        };
        assert_eq!(ship_in(idle).leg_progress_percent(), 0);
        assert_eq!(ship_in(loading()).leg_progress_percent(), 0);
        assert_eq!(ship_in(in_transit()).leg_progress_percent(), 33);

        let leg = |progress_ticks, duration_ticks| ShipState::InTransit {
            line_id: "ferry-line".into(),
            route_id: "earth-to-station".into(),
            from_body_id: "earth".into(),
            to_body_id: "earth-station".into(),
            progress_ticks,
            duration_ticks,
        };
        assert_eq!(ship_in(leg(2, 3)).leg_progress_percent(), 66);
        assert_eq!(ship_in(leg(3, 3)).leg_progress_percent(), 100);
        assert_eq!(ship_in(leg(5, 3)).leg_progress_percent(), 100);
        assert_eq!(ship_in(leg(1, 0)).leg_progress_percent(), 0);
    }

    // LIN-025: the place along the leg uses the exact share, not the rounded one.
    #[test]
    fn test_leg_fraction_is_the_exact_share() {
        let leg = |progress_ticks, duration_ticks| ShipState::InTransit {
            line_id: "ferry-line".into(),
            route_id: "earth-to-station".into(),
            from_body_id: "earth".into(),
            to_body_id: "earth-station".into(),
            progress_ticks,
            duration_ticks,
        };
        assert_eq!(ship_in(leg(1, 4)).leg_fraction(), 0.25);
        assert_eq!(ship_in(leg(1, 400)).leg_fraction(), 0.0025);
        assert_eq!(ship_in(leg(5, 4)).leg_fraction(), 1.0);
        assert_eq!(ship_in(leg(1, 0)).leg_fraction(), 0.0);
        assert_eq!(ship_in(loading()).leg_fraction(), 0.0);
    }

    // The view shows one control or the other: no state allows both.
    #[test]
    fn test_can_scrap_and_can_unassign_never_both_hold() {
        let idle = ShipState::IdleAtBody {
            body_id: "earth".into(),
        };
        for state in [idle, loading(), in_transit()] {
            let ship = ship_in(state);
            assert!(!(ship.can_scrap() && ship.runs_a_line()));
        }
    }

    // LIN-044: the line a ship runs is known while loading and in transit.
    #[test]
    fn test_line_id_is_set_while_loading_and_in_transit() {
        let idle = ShipState::IdleAtBody {
            body_id: "earth".into(),
        };
        assert_eq!(ship_in(idle).line_id(), None);
        assert_eq!(ship_in(loading()).line_id(), Some("ferry-line"));
        assert_eq!(ship_in(in_transit()).line_id(), Some("ferry-line"));
    }
}
