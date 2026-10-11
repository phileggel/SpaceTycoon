# 2026-06-27 — DEBT-013 — fleet `BalanceConfig` holds non-fleet config

**Found by:** reviewer-arch (branch `feat/v0.1.0` @ SHB)

**Where:** src-tauri/src/context/fleet/domain/config.rs (`TimeConfig`, `EconomyConfig.starting_credits`)

**Severity:** 🔵

**Observation:** `BalanceConfig` lives in `fleet/domain` (defensible — its `EngineSpec`/`PayloadSpec` reference `Tier`, so `shared/domain` ownership would invert the dependency). But two sub-fields read cross-cutting: `TimeConfig` (`tick_hours`, `turnaround_ticks` — scheduler concerns) and `EconomyConfig.starting_credits` (an economy seed). When a dedicated tick/economy config type is formalized, these could migrate to `shared/domain/`, leaving `BalanceConfig` holding only the catalogs.
