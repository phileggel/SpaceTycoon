use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// What a ship can do (SHB-013). The set is closed, and ordered as declared:
/// every report of capabilities follows this order.
///
/// Serializes kebab-case (`"deep-space"`), which is what the seed, the balance
/// file and a saved game hold. A capability outside the set does not
/// deserialize (LIN-058).
#[derive(
    Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord, specta::Type,
)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    /// Flies between a body's surface and its orbit.
    Atmospheric,
    /// Flies between bodies, beyond the orbit of one.
    DeepSpace,
}

/// A set of capabilities — what an engine gives, a ship has, a route or a
/// line needs. Any of them, or none; kept in the declared order.
pub type Capabilities = BTreeSet<Capability>;

/// The capabilities of `needed` that `had` lacks, in the declared order.
pub fn missing(needed: &Capabilities, had: &Capabilities) -> Capabilities {
    needed.difference(had).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(capabilities: &[Capability]) -> Capabilities {
        capabilities.iter().copied().collect()
    }

    #[test]
    fn test_capabilities_keep_the_declared_order() {
        let both = set(&[Capability::DeepSpace, Capability::Atmospheric]);
        assert_eq!(
            both.into_iter().collect::<Vec<_>>(),
            vec![Capability::Atmospheric, Capability::DeepSpace]
        );
    }

    // LIN-012: what a ship lacks is what is needed and not had.
    #[test]
    fn test_missing_is_what_is_needed_and_not_had() {
        let both = set(&[Capability::Atmospheric, Capability::DeepSpace]);
        let atmospheric = set(&[Capability::Atmospheric]);
        assert_eq!(missing(&both, &atmospheric), set(&[Capability::DeepSpace]));
        assert!(missing(&atmospheric, &both).is_empty());
        assert!(missing(&set(&[]), &set(&[])).is_empty());
        assert_eq!(missing(&both, &set(&[])), both);
    }
}
