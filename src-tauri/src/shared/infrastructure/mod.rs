//! Shared infrastructure — event bus, logger, persistence primitives,
//! scheduler, specta builder. Submodules added as each piece lands.

pub mod persistence;
pub mod scheduler;
mod specta_builder;

pub use specta_builder::create_specta_builder;
