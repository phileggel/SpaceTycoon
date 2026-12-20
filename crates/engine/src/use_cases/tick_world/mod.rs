//! Tick-world use case — the `World` aggregate, advanced tick by tick, and the
//! player's intents on it.

pub mod orchestrator;
mod world;

pub use orchestrator::load_initial_world;
pub use world::{FleetShip, LineCard, SavedGame, World, WorldSnapshot, SAVE_VERSION};
