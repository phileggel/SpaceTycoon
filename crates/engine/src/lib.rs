//! The engine: the rules of the game and its world, with their tests. It depends on
//! neither Tauri nor tokio (`tests/dependencies.rs`), so any interface can run it.

pub mod context;
pub mod shared;
pub mod use_cases;
