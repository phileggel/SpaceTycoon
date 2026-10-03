use serde::{Deserialize, Serialize};

use super::engine::{FittedEngine, ShipEngine};
use super::payload::{FittedPayload, ShipPayload};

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
}

/// A ship's activity. `Loading` is the turnaround dwell (SHB-051); `InTransit`
/// carries its assigned line so the FE can render position-in-cycle (LIN-016).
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
/// catalog attributes + age. Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct ShipView {
    pub id: String,
    pub name: String,
    pub engine: ShipEngine,
    pub payload: ShipPayload,
    pub state: ShipState,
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
}
