# 2026-06-07 — DEBT-003 — capability tier is a stringly-typed rank with a duplicated ladder

**Found by:** reviewer-backend, reviewer-arch (branch `feat/ship-lines` @ `0ca24be`; partially resolved on `feat/v0.1.0` (SHB))

**Where:** context/logistics (`LogisticsError::TierTooLow`, `EligibilityBlocker::TierTooLow`) + context/logistics/domain/line.rs (`required_tier`'s local `TIERS`)

**Severity:** 🟡

**Observation:** SHB introduced `fleet::Tier` (`#[derive(Ord)] enum Tier { Ferry, … }`) and `world.rs` now ranks via it, removing that duplication. **Remaining**: `LogisticsError`/`EligibilityBlocker` still carry tier as `String`, and `line.rs::required_tier` still returns a `&str` from a local `TIERS` slice — bridged to `Tier` in the `tick_world` aggregator. The owner has decided that `Tier` belongs in `shared/domain/` (shared kernel), so logistics can reference it without a cross-context import (B13); it still sits in `fleet`.
