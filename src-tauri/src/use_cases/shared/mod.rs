//! What several use cases share — owned by none of them, so no use case has to
//! import from another (B18). Support code, not a use case.

/// The save slot and the orchestrator behind `save_game` and `load_game`.
pub mod game_persistence;
/// The errors of saving and loading.
pub mod save_error;

pub use game_persistence::{GamePersistence, SaveSlot, SaveSlotState};
pub use save_error::{SaveError, SaveGameError};
