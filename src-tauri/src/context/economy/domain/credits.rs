use serde::{Deserialize, Serialize};

/// Monetary value the player accumulates. V0 newtype over `i64` —
/// negative values are not produced today (no spending surface) but
/// the underlying type leaves room for future deductions before a
/// `Wallet` aggregate or non-negative invariant is introduced.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(transparent)]
pub struct Credits(i64);

impl Credits {
    pub const fn new(amount: i64) -> Self {
        Self(amount)
    }

    pub const fn zero() -> Self {
        Self(0)
    }

    pub const fn value(&self) -> i64 {
        self.0
    }

    pub const fn add(self, other: Credits) -> Credits {
        Credits(self.0 + other.0)
    }
}

/// Flat reward granted on every completed journey (InTransit →
/// IdleAtBody transition). V0 has one fixed amount; tier- or
/// distance-weighted rewards will replace this constant when the
/// pricing model arrives.
pub const JOURNEY_REWARD: Credits = Credits::new(1000);
