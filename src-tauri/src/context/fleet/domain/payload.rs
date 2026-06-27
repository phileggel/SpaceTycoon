use serde::{Deserialize, Serialize};

use super::config::EconomyConfig;

/// Whether a payload bay carries passengers or freight. Economically identical
/// in V1 (SHB-023); the distinction is reserved for a later pricing model.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PayloadType {
    Passenger,
    Freight,
}

/// A catalog payload — fixed reference data (SHB-014). Doubles as the wire
/// catalog entry the builder lists (SHB-060).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct PayloadSpec {
    pub id: String,
    pub payload_type: PayloadType,
    pub size: u32,
    pub capacity: u32,
    pub build_cost: i64,
}

/// A payload fitted to a ship: a catalog reference plus its in-service age
/// (SHB-035).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct FittedPayload {
    pub payload_id: String,
    pub age: u32,
}

/// A fitted payload resolved for display (SHB-062). Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct ShipPayload {
    pub id: String,
    pub payload_type: PayloadType,
    pub size: u32,
    pub capacity: u32,
    pub age: u32,
}

impl ShipPayload {
    pub fn resolve(spec: &PayloadSpec, age: u32) -> Self {
        Self {
            id: spec.id.clone(),
            payload_type: spec.payload_type,
            size: spec.size,
            capacity: spec.capacity,
            age,
        }
    }
}

/// A payload's mass (SHB-022) — equals its size, the divisor in the speed
/// calculation.
pub fn payload_mass(size: u32) -> u32 {
    size
}

/// Per-tick payload maintenance (SHB-032): `size × base × (1 + age/A)`,
/// linear and uncapped, with a longer aging interval than the engine. Smaller
/// than the engine's at equal standing. No fuel (SHB-034).
pub fn payload_maintenance(size: u32, age: u32, econ: &EconomyConfig) -> i64 {
    let aging = econ.aging_ticks.payload.max(1) as i64;
    i64::from(size) * econ.payload_maint_base * (aging + i64::from(age)) / aging
}

/// Per-arrival revenue (SHB-023): `size × base_fare`, equal for passenger and
/// freight.
pub fn payload_revenue(size: u32, econ: &EconomyConfig) -> i64 {
    i64::from(size) * econ.base_fare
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
    fn test_payload_mass_equals_size() {
        assert_eq!(payload_mass(3), 3);
    }

    #[test]
    fn test_payload_maintenance_new_and_aged() {
        assert_eq!(payload_maintenance(1, 0, &econ()), 5);
        // doubles at its own (longer) aging interval (SHB-032).
        assert_eq!(payload_maintenance(1, 14600, &econ()), 10);
    }

    #[test]
    fn test_payload_revenue_scales_with_size() {
        assert_eq!(payload_revenue(1, &econ()), 1000);
        assert_eq!(payload_revenue(3, &econ()), 3000);
    }
}
