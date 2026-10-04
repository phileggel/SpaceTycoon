//! Use cases — cross-context orchestrators. Each use case has its own Tauri
//! `api.rs` and its orchestrator (B18-B26); an orchestrator that serves
//! several use cases lives in `shared/`.

pub mod load_game;
pub mod save_game;
pub mod shared;
pub mod tick_world;
