//! Per-line eligibility projection for an idle ship — the precomputed
//! disabled-state reasons the FE renders (LIN-016/018). Mirrors the
//! rejection reasons of `assign_ship_to_line` for an idle ship, so a disabled
//! button's reason always matches the error a click would have produced.

use crate::shared::domain::Tier;

/// Why a ship cannot be assigned to a line. `None`-as-eligible is
/// expressed by `LineEligibility.blocker == None` (no sentinel variant).
/// Serialized with a `kind` tag in kebab-case so the FE narrows on
/// `blocker.kind` (`tier-too-low`, `ship-not-at-line-stop`).
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EligibilityBlocker {
    /// Ship's class tier is below the line's required tier (LIN-012).
    TierTooLow {
        ship_class: Tier,
        required_tier: Tier,
    },
    /// Ship's current body is not one of the line's stops (LIN-014).
    ShipNotAtLineStop {
        ship_body_id: String,
        /// The body's display name, so the reason can be shown as sent.
        ship_body_name: String,
    },
}

/// One line as offered to one idle ship: may it be assigned, and why not (LIN-016).
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq, specta::Type)]
pub struct LineEligibility {
    pub line_id: String,
    /// The line's display name, so the option can be shown as sent.
    pub line_name: String,
    pub eligible: bool,
    /// Present iff `eligible` is `false`.
    pub blocker: Option<EligibilityBlocker>,
}
