//! Loads the tunable game balance (SHB-050) from `assets/data/balance.json`.
//! Infrastructure owns the JSON parse (`serde_json`); the pure `fleet` domain
//! only consumes the resulting `BalanceConfig`.

use anyhow::{Context, Result};

use crate::context::fleet::domain::BalanceConfig;

const BALANCE_JSON: &str = include_str!("../../../../../../assets/data/balance.json");

/// Parse the bundled balance config. Baked at compile time via `include_str!`,
/// matching how the world seed is loaded.
pub fn load_balance() -> Result<BalanceConfig> {
    serde_json::from_str(BALANCE_JSON).context("parsing balance config JSON")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::domain::Capability;

    // The wire form of a capability is its kebab-case identifier (read by the
    // interface, written in the seed and the balance file). Asserted here in
    // infrastructure because `serde_json` is barred from the pure `domain/`
    // subtree (T1).
    #[test]
    fn test_capability_serializes_to_its_kebab_case_identifier() {
        assert_eq!(
            serde_json::to_value(Capability::Atmospheric).unwrap(),
            serde_json::json!("atmospheric")
        );
        assert_eq!(
            serde_json::to_value(Capability::DeepSpace).unwrap(),
            serde_json::json!("deep-space")
        );
    }

    // LIN-058: a catalog engine that gives a capability outside the set does
    // not load.
    #[test]
    fn test_an_engine_with_an_unknown_capability_does_not_load() {
        let unknown = BALANCE_JSON.replacen(r#""atmospheric""#, r#""warp""#, 1);
        assert_ne!(unknown, BALANCE_JSON);
        assert!(serde_json::from_str::<BalanceConfig>(&unknown).is_err());
    }

    // Guards `assets/data/balance.json` against malformed reference data and
    // confirms the shipped catalog matches the SHB baseline.
    #[test]
    fn test_balance_loads_and_has_baseline_catalog() {
        let cfg = load_balance().expect("bundled balance config must parse");

        assert_eq!(cfg.time.turnaround_ticks, 4);
        assert_eq!(cfg.economy.base_fare, 1000);
        assert_eq!(cfg.engines.len(), 5);
        assert_eq!(cfg.payloads.len(), 6);

        let baseline = cfg.engine("chemical-mk1").expect("baseline engine present");
        assert_eq!(baseline.power, 1);
        // A mark is a stronger generation with the same capabilities.
        let helios = cfg.engine("plasma-mk1").expect("Plasma Mk I");
        let helios_2 = cfg.engine("plasma-mk2").expect("Plasma Mk II");
        assert_eq!((helios_2.mark.as_str(), helios_2.power), ("Mk II", 4));
        assert!(helios_2.power > helios.power);
        assert_eq!(helios_2.capabilities, helios.capabilities);
        assert_eq!(helios_2.build_cost, 1_100_000);
        // The one engine that is not atmospheric.
        let tide = cfg.engine("tide-mk1").expect("the deep-space engine");
        assert_eq!(tide.capabilities, [Capability::DeepSpace].into());
        assert_eq!((tide.power, tide.build_cost), (2, 900_000));
        let pod = cfg
            .payload("passenger-1")
            .expect("baseline payload present");
        assert_eq!(pod.size, 1);
        // Baseline build cost matches the 5-year affordability target.
        assert_eq!(baseline.build_cost + pod.build_cost, 570_000);
    }
}
