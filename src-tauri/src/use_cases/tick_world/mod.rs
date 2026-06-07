//! Tick-world use case — advance every aggregate one tick, collect
//! events, dispatch on the bus. Driven by
//! shared/infrastructure/scheduler.

pub mod api;
pub mod error;
mod orchestrator;
mod world;

pub use api::TickWorldState;
pub use error::TickWorldError;
pub use orchestrator::load_initial_world;
pub use world::{Ship, ShipState, World, WorldSnapshot};
