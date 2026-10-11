use serde::{Deserialize, Serialize};

use super::config::EconomyConfig;
use crate::shared::domain::Capabilities;

/// A catalog engine — fixed reference data loaded from configuration
/// (SHB-014). Doubles as the wire catalog entry the builder lists (SHB-060).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct EngineSpec {
    pub id: String,
    pub brand: String,
    pub model: String,
    pub mark: String,
    pub power: u32,
    /// What the engine lets a ship do (SHB-013, SHB-019).
    pub capabilities: Capabilities,
    pub build_cost: i64,
}

/// An engine fitted to a ship: a catalog reference plus its in-service age
/// (SHB-035). Static attributes are resolved from the catalog; only `age` is
/// per-ship state.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct FittedEngine {
    pub engine_id: String,
    pub age: u32,
}

/// A fitted engine resolved for display (SHB-062): catalog attributes + age.
/// Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct ShipEngine {
    pub id: String,
    pub brand: String,
    pub model: String,
    pub mark: String,
    pub power: u32,
    pub age: u32,
}

impl ShipEngine {
    pub fn resolve(spec: &EngineSpec, age: u32) -> Self {
        Self {
            id: spec.id.clone(),
            brand: spec.brand.clone(),
            model: spec.model.clone(),
            mark: spec.mark.clone(),
            power: spec.power,
            age,
        }
    }
}

/// Per-tick engine maintenance (SHB-030/031): `power × base × (1 + age/A)`,
/// linear and uncapped — it doubles at the aging interval and keeps rising
/// beyond it. Integer credits (floor).
pub fn engine_maintenance(power: u32, age: u32, econ: &EconomyConfig) -> i64 {
    let aging = econ.aging_ticks.engine.max(1) as i64;
    i64::from(power) * econ.engine_maint_base * (aging + i64::from(age)) / aging
}

/// Per-leg fuel (SHB-033): `power × fuel_leg_factor`, charged once on
/// departure regardless of leg length.
pub fn engine_fuel(power: u32, econ: &EconomyConfig) -> i64 {
    i64::from(power) * econ.fuel_leg_factor
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::fleet::domain::config::{AgingTicks, EconomyConfig};

    fn econ() -> EconomyConfig {
        EconomyConfig {
            starting_credits: 0,
            base_fare: 1000,
            fuel_leg_factor: 200,
            engine_maint_base: 20,
            payload_maint_base: 5,
            aging_ticks: AgingTicks {
                engine: 7300,
                payload: 14600,
            },
        }
    }

    #[test]
    fn test_engine_maintenance_new_is_power_times_base() {
        // age 0 → power × base, no aging premium.
        assert_eq!(engine_maintenance(1, 0, &econ()), 20);
        assert_eq!(engine_maintenance(3, 0, &econ()), 60);
    }

    #[test]
    fn test_engine_maintenance_doubles_at_aging_interval() {
        // age == A_engine → 2 × base (SHB-031), continues past (≈3× at 2A).
        assert_eq!(engine_maintenance(1, 7300, &econ()), 40);
        assert_eq!(engine_maintenance(1, 14600, &econ()), 60);
    }

    #[test]
    fn test_engine_fuel_scales_with_power() {
        assert_eq!(engine_fuel(1, &econ()), 200);
        assert_eq!(engine_fuel(3, &econ()), 600);
    }
}
