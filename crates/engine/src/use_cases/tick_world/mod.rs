//! Tick-world use case — the `World` aggregate, advanced tick by tick, the
//! player's intents on it and the speeds it runs at.

pub mod orchestrator;
mod speed;
mod world;

pub use orchestrator::load_initial_world;
pub use speed::{load_tick_rates, Cadence, SimSpeed, SpeedControl, TickRates};
pub use world::{FleetShip, LineCard, SavedGame, World, WorldSnapshot, SAVE_VERSION};
