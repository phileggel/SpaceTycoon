//! Tick-world use case — advance every aggregate one tick, collect
//! events, dispatch on the bus. Driven by
//! shared/infrastructure/scheduler.

pub mod api;
mod orchestrator;
mod world;

pub use api::TickWorldState;
pub use orchestrator::load_initial_world;
pub use world::{
    Body, EligibilityBlocker, Route, RouteEligibility, Ship, ShipState, World, WorldSnapshot,
};
