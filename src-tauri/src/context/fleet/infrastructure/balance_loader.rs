//! Loads the tunable game balance (SHB-050) from `assets/data/balance.json`.
//! Infrastructure owns the JSON parse (`serde_json`); the pure `fleet` domain
//! only consumes the resulting `BalanceConfig`.

use anyhow::{Context, Result};

use crate::context::fleet::domain::BalanceConfig;

const BALANCE_JSON: &str = include_str!("../../../../../assets/data/balance.json");

/// Parse the bundled balance config. Baked at compile time via `include_str!`,
/// matching how the world seed is loaded.
pub fn load_balance() -> Result<BalanceConfig> {
    serde_json::from_str(BALANCE_JSON).context("parsing balance config JSON")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::fleet::domain::Tier;

    // The wire form of `Tier` must be its lowercase label (consumed by the FE
    // and the route/config strings). Asserted here in infrastructure because
    // `serde_json` is barred from the pure `domain/` subtree (T1).
    #[test]
    fn test_tier_serializes_to_lowercase_label() {
        assert_eq!(
            serde_json::to_value(Tier::Ferry).unwrap(),
            serde_json::json!("ferry")
        );
        assert_eq!(
            serde_json::to_value(Tier::Lunar).unwrap(),
            serde_json::json!("lunar")
        );
    }

    // Guards `assets/data/balance.json` against malformed reference data and
    // confirms the shipped catalog matches the SHB baseline.
    #[test]
    fn test_balance_loads_and_has_baseline_catalog() {
        let cfg = load_balance().expect("bundled balance config must parse");

        assert_eq!(cfg.time.turnaround_ticks, 4);
        assert_eq!(cfg.economy.base_fare, 1000);
        assert_eq!(cfg.engines.len(), 3);
        assert_eq!(cfg.payloads.len(), 6);

        let baseline = cfg.engine("chemical-mk1").expect("baseline engine present");
        assert_eq!(baseline.power, 1);
        let pod = cfg
            .payload("passenger-1")
            .expect("baseline payload present");
        assert_eq!(pod.size, 1);
        // Baseline build cost matches the 5-year affordability target.
        assert_eq!(baseline.build_cost + pod.build_cost, 570_000);
    }
}
