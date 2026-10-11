use serde::{Deserialize, Serialize};

/// Capability tiers, ordered low → high. A ship of tier N may fly any route
/// whose required tier is N or lower (SHB-013, consumed by LIN-012). V1
/// populates only `Ferry`; the higher rungs await later route/engine content.
///
/// Serializes lowercase (`"ferry"`), which is what the seed, the balance file
/// and a saved game hold.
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

/// The lowercase label, as serialized.
impl std::fmt::Display for Tier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Ferry => "ferry",
            Self::Lunar => "lunar",
            Self::Planetar => "planetar",
            Self::System => "system",
            Self::Intergalactic => "intergalactic",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tier_ordering_low_to_high() {
        assert!(Tier::Ferry < Tier::Lunar);
        assert!(Tier::Lunar < Tier::Planetar);
        assert!(Tier::Planetar < Tier::System);
        assert!(Tier::System < Tier::Intergalactic);
    }

    #[test]
    fn test_tier_displays_its_lowercase_label() {
        for (tier, label) in [
            (Tier::Ferry, "ferry"),
            (Tier::Lunar, "lunar"),
            (Tier::Planetar, "planetar"),
            (Tier::System, "system"),
            (Tier::Intergalactic, "intergalactic"),
        ] {
            assert_eq!(tier.to_string(), label);
        }
    }
    // Note: the lowercase *serialize* form (`Tier::Ferry` → `"ferry"`) is
    // asserted in `fleet/infrastructure/balance_loader` tests — `serde_json`
    // is barred from the pure `domain/` subtree (T1).
}
