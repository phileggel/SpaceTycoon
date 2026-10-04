//! Errors of the save and load commands, per `docs/error-model.md`: the save
//! file's own refusals, composed with the engine's internal error. Untagged, so
//! every variant reaches the wire as `{ "code": "..." }`.

use crate::use_cases::tick_world::TickWorldTask;

/// Why a save or a load was refused.
#[derive(Debug, thiserror::Error, serde::Serialize, specta::Type, Clone, PartialEq, Eq)]
#[serde(tag = "code")]
pub enum SaveError {
    /// There is no saved game to load (SAV-024).
    #[error("there is no saved game")]
    NoSavedGame,
    /// The saved game cannot be read, or does not hold a valid world (SAV-022,
    /// SAV-023).
    #[error("the saved game cannot be read")]
    SaveUnreadable,
    /// The saved game was written in a format this build does not know
    /// (SAV-021).
    #[error("the saved game has unknown version {version}")]
    SaveVersionUnknown { version: u32 },
    /// The game could not be written; the previous save, if any, is intact
    /// (SAV-012).
    #[error("the game could not be saved")]
    SaveFailed,
}

/// Composite error returned by the save and load commands.
#[derive(Debug, thiserror::Error, serde::Serialize, specta::Type, Clone, PartialEq, Eq)]
#[serde(untagged)]
pub enum SaveGameError {
    #[error(transparent)]
    Save(#[from] SaveError),
    #[error(transparent)]
    Task(#[from] TickWorldTask),
}
