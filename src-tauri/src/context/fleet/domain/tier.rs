use serde::{Deserialize, Serialize};

/// Capability tiers, ordered low → high. A ship of tier N may fly any route
/// whose required tier rank ≤ N (SHB-013, consumed by LIN-012). V1 populates
/// only `Ferry`; the higher rungs await later route/engine content.
///
/// Serializes lowercase (`"ferry"`) to match the seed/config strings and the
/// existing logistics tier vocabulary.
#[derive(
    Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord, specta::Type,
)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Ferry,
    Lunar,
    Planetar,
    System,
    Intergalactic,
}

impl Tier {
    /// Rank in the low→high ladder (`Ferry` = 0). Mirrors the legacy
    /// `tier_rank` string lookup so cross-comparison with route `min_tier`
    /// strings stays consistent.
    pub fn rank(self) -> u8 {
        self as u8
    }

    /// Parse a tier string (route `min_tier`, seed/config field). Returns
    /// `None` for an unknown tier — the world validator turns that into a
    /// load-time diagnostic.
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "ferry" => Some(Self::Ferry),
            "lunar" => Some(Self::Lunar),
            "planetar" => Some(Self::Planetar),
            "system" => Some(Self::System),
            "intergalactic" => Some(Self::Intergalactic),
            _ => None,
        }
    }

    /// Lowercase label, matching the serialized form.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ferry => "ferry",
            Self::Lunar => "lunar",
            Self::Planetar => "planetar",
            Self::System => "system",
            Self::Intergalactic => "intergalactic",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tier_ordering_low_to_high() {
        assert!(Tier::Ferry < Tier::Lunar);
        assert!(Tier::Lunar < Tier::Intergalactic);
        assert_eq!(Tier::Ferry.rank(), 0);
        assert_eq!(Tier::Intergalactic.rank(), 4);
    }

    #[test]
    fn test_tier_from_label_roundtrips() {
        for tier in [
            Tier::Ferry,
            Tier::Lunar,
            Tier::Planetar,
            Tier::System,
            Tier::Intergalactic,
        ] {
            assert_eq!(Tier::from_label(tier.label()), Some(tier));
        }
        assert_eq!(Tier::from_label("warp"), None);
    }
    // Note: the lowercase *serialize* form (`Tier::Ferry` → `"ferry"`) is
    // asserted in `fleet/infrastructure/balance_loader` tests — `serde_json`
    // is barred from the pure `domain/` subtree (T1).
}
