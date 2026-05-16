use serde::{Deserialize, Serialize};

/// A celestial location ships can be at or transit between.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct Body {
    pub id: String,
    pub name: String,
}
