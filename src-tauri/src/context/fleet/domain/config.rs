use serde::{Deserialize, Serialize};

use super::engine::EngineSpec;
use super::payload::PayloadSpec;

/// Tunable game balance (SHB-050), loaded from `assets/data/balance.json` by
/// infrastructure and injected into the world. Pure data — every constant the
/// economy needs lives here so it can be retuned without a code change.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct BalanceConfig {
    pub time: TimeConfig,
    pub economy: EconomyConfig,
    /// How the resource is priced and stocked (MKT-020, MKT-011).
    pub market: MarketConfig,
    pub engines: Vec<EngineSpec>,
    pub payloads: Vec<PayloadSpec>,
}

/// The numbers of the resource market (MKT). Plain figures; the price rule
/// itself is the economy context's.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct MarketConfig {
    /// The resource's display name.
    pub resource_name: String,
    /// The unit price at the target stock.
    pub base_price: i64,
    pub target_stock: u32,
    pub min_price: i64,
    pub max_price: i64,
    /// The most a body can hold.
    pub max_stock: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct TimeConfig {
    /// Game-hours represented by one logical tick (flavor / future calendar).
    pub tick_hours: u32,
    /// Dwell at each stop before departure (SHB-051) — loading, maintenance,
    /// refuel, scheduling.
    pub turnaround_ticks: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct EconomyConfig {
    pub starting_credits: i64,
    pub base_fare: i64,
    pub fuel_leg_factor: i64,
    pub engine_maint_base: i64,
    pub payload_maint_base: i64,
    pub aging_ticks: AgingTicks,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct AgingTicks {
    /// Ticks after which engine maintenance doubles (SHB-031).
    pub engine: u32,
    /// Ticks after which payload maintenance doubles (SHB-032) — longer than
    /// the engine's.
    pub payload: u32,
}

impl BalanceConfig {
    /// Catalog engine by id (SHB-014).
    pub fn engine(&self, id: &str) -> Option<&EngineSpec> {
        self.engines.iter().find(|engine| engine.id == id)
    }

    /// Catalog payload by id (SHB-014).
    pub fn payload(&self, id: &str) -> Option<&PayloadSpec> {
        self.payloads.iter().find(|payload| payload.id == id)
    }
}
