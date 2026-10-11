//! Fleet bounded context — ships, their engine + payload composition, the
//! capabilities its engine gives, and the build/scrap surface (SHB). Owns the `Ship`
//! aggregate and the `BalanceConfig` catalog; the per-tick operating economy
//! is applied by the `tick_world` use case via this BC's pure formulas.

pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::FleetError;
pub use domain::{
    engine_fuel, engine_maintenance, payload_maintenance, payload_mass, payload_revenue, speed,
    transit_ticks, AgingTicks, BalanceConfig, BuildBlocker, BuildPreview, EconomyConfig,
    EngineSpec, FittedEngine, FittedPayload, PayloadSpec, PayloadType, Ship, ShipEngine,
    ShipPayload, ShipState, ShipView, TimeConfig,
};
pub use infrastructure::load_balance;
