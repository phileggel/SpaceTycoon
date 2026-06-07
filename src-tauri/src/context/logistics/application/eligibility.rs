//! Per-line eligibility projection for a ship — the precomputed
//! disabled-state reasons the FE renders (LIN-016/018). Mirrors the
//! rejection reasons of `assign_ship_to_line` so a disabled button's
//! reason always matches the error a click would have produced.

/// Why a ship cannot be assigned to a line. `None`-as-eligible is
/// expressed by `LineEligibility.blocker == None` (no sentinel variant).
/// Serialized with a `kind` tag in kebab-case so the FE narrows on
/// `blocker.kind` (`tier-too-low`, `ship-busy`, `ship-not-at-line-stop`).
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EligibilityBlocker {
    /// Ship's class tier is below the line's required tier (LIN-012).
    TierTooLow {
        ship_class: String,
        required_tier: String,
    },
    /// Ship is loading or in transit (LIN-013).
    ShipBusy,
    /// Ship's current body is not one of the line's stops (LIN-014).
    ShipNotAtLineStop { ship_body_id: String },
}

/// Eligibility of a single line for the player's ship (LIN-016).
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq, specta::Type)]
pub struct LineEligibility {
    pub line_id: String,
    pub eligible: bool,
    /// Present iff `eligible` is `false`.
    pub blocker: Option<EligibilityBlocker>,
}
