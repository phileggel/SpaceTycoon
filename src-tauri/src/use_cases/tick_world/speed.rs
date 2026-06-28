//! Player-chosen simulation speed. The enum is the player's *intent* about how
//! fast the world should advance; mapping a speed to a concrete tick rate (Hz)
//! is the scheduler's job (ENG-030). `Pause` emits no ticks.

use serde::{Deserialize, Serialize};

/// The four sim speeds the player can select. Decoupled from the render clock:
/// this controls only how often the scheduler enqueues a `Tick` (ENG-021/030).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum SimSpeed {
    Pause,
    Slow,
    Medium,
    Fast,
}
