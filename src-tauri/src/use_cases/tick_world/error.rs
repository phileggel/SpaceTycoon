//! Use-case error for the `tick_world` command surface, per
//! `docs/error-model.md`: a composite that wraps every BC error the use case
//! touches (`LogisticsError`) plus tick_world-specific guards/catch-alls in a
//! `TickWorldTask` sub-enum. The composite is `#[serde(untagged)]` so the
//! wrappers vanish on the wire — every variant emits `{ "code": "..." }`.

use crate::context::fleet::FleetError;
use crate::context::logistics::LogisticsError;

/// tick_world-specific failure codes (catch-alls / cross-cutting guards).
/// Tagged so each variant serializes to `{ "code": "..." }`.
#[derive(Debug, thiserror::Error, serde::Serialize, specta::Type, Clone)]
#[serde(tag = "code")]
pub enum TickWorldTask {
    /// The world-state mutex was poisoned by a prior panic — unrecoverable
    /// internal state. Surfaced to the FE as an opaque internal error.
    #[error("an unexpected internal error occurred")]
    UnknownError,
}

/// Composite error returned by the mutating tick_world commands. Untagged so
/// the inner `code` discriminator is what reaches the FE.
#[derive(Debug, thiserror::Error, serde::Serialize, specta::Type, Clone)]
#[serde(untagged)]
pub enum TickWorldError {
    #[error(transparent)]
    Logistics(#[from] LogisticsError),
    #[error(transparent)]
    Fleet(#[from] FleetError),
    #[error(transparent)]
    Task(#[from] TickWorldTask),
}
