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

    /// Deduct `amount`. The balance may go below zero — operating costs can
    /// leave the player in debt and there is no bankruptcy state in V1
    /// (SHB-036). Build affordability is gated separately (SHB-012).
    pub const fn spend(self, amount: Credits) -> Credits {
        Credits(self.0 - amount.0)
    }
}
