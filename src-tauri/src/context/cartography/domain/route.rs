use serde::{Deserialize, Serialize};

/// A directed traversal between two bodies, with a transit duration
/// and a minimum capability tier the ship's class must meet or
/// exceed. Tier validation lives in the world validator (kit B5
/// rules will move this into a dedicated value object later).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct Route {
    pub id: String,
    pub name: String,
    pub from_body_id: String,
    pub to_body_id: String,
    pub duration_ticks: u32,
    pub min_tier: String,
}
