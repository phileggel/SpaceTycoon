use serde::{Deserialize, Serialize};

/// A celestial location ships can be at or transit between.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, specta::Type)]
pub struct Body {
    pub id: String,
    pub name: String,
    /// Where the body sits, as `[x, y]` in abstract 2D world units. The
    /// renderer scales world units to pixels; bodies are static in V0.
    pub position: [f64; 2],
}
