//! Tick-world use case — a single actor owns `World` and serves every command
//! (snapshot, tick, assign/unassign, build/preview/scrap) from an mpsc queue,
//! draining it strictly FIFO. The Tauri commands in `api` are thin senders over
//! that queue.

mod actor;
pub mod api;
pub mod error;
mod orchestrator;
mod speed;
mod world;

#[cfg(test)]
pub(crate) use actor::spawn_on_test_runtime;
pub use actor::{spawn, WorldCommand};
pub use api::TickWorldState;
pub use error::TickWorldError;
pub use error::TickWorldTask;
pub use orchestrator::load_initial_world;
pub use speed::{change_speed, Cadence, SimSpeed, SpeedControl, TickRates};
pub use world::{FleetShip, LineCard, SavedGame, World, WorldSnapshot, SAVE_VERSION};
