use crate::shared::domain::Capabilities;
use serde::{Deserialize, Serialize};

/// A directed traversal between two bodies, with a transit duration and the
/// capabilities a ship needs to fly it. A capability outside the set does not
/// deserialize (LIN-058).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct Route {
    pub id: String,
    pub name: String,
    pub from_body_id: String,
    pub to_body_id: String,
    pub duration_ticks: u32,
    /// The capabilities a ship needs to fly this route (LIN-057).
    pub requires: Capabilities,
}
