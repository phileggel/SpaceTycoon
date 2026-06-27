# Implementation Plan — Ship Builder (SHB)

> Spec: `docs/spec/ship-builder.md` · Contract: `docs/contracts/fleet-contract.md` (domain: `fleet`)
> Strategy: **2 PRs** (Backend → Frontend + closure). E2E **deferred** (no `e2e/` infra).
> No ADRs. No SQL migrations (config is JSON per the no-SQLite locked decision).

This feature is the **first to populate the `fleet` bounded context** and triggers
the deferred fleet-types migration + `Tier` enum (ARCHITECTURE.md § Convention
deviations). It also **amends `logistics` (LIN)** in lockstep and **externalizes all
tunables** into `assets/data/balance.json`.

---

## 1. Workflow TaskList

### Setup

- [ ] 📖 Read spec: `docs/spec/ship-builder.md`
- [ ] 📖 Read contract: `docs/contracts/fleet-contract.md`
- [ ] 📖 Read companion (amended): `docs/spec/ship-lines.md`, `docs/contracts/logistics-contract.md`
- [ ] 📖 Read conventions: `ARCHITECTURE.md`, `docs/repo-layout.md`, `docs/backend-rules.md`, `docs/ddd-reference.md`, `docs/error-model.md`, `docs/frontend-rules.md`, `docs/i18n-rules.md`, `docs/test_convention.md`
- [ ] (no constraining ADRs — `docs/adr/` absent)

### Backend phase

- [ ] 🗄️ Config data: author `assets/data/balance.json`; retune `assets/data/v0_world.json` (route `duration_ticks` 5→3; baseline ship gains `engine_id`/`payload_id`). _(No `just migrate` — JSON, not SQLite.)_
- [ ] ✍️ Backend test stubs (`test-writer-backend` — all stubs, red confirmed) — anchored on the 3 `fleet` commands + the `advance_tick` economy fold-in
- [ ] 🏗️ Backend Implementation (minimal — make failing tests pass only; no defensive code, no anticipation of future rules)
- [ ] 🔍 Backend Review (`reviewer-backend` + `reviewer-arch` in parallel → `/review-triage` → apply Follow-ups). `reviewer-infra` if `lib.rs`/`balance.json` wiring is touched.
- [ ] 🔗 Type Synchronization (`just generate-types` → `src/bindings.ts`)
- [ ] 🔧 `npx tsc --noEmit` → fix only TS errors from new bindings (no UI work yet)
- [ ] 🧹 `just format`
- [ ] 📚 Amend companion docs: `docs/spec/ship-lines.md` (LIN-020/021/022/024/030/041) + `docs/contracts/logistics-contract.md` (`Tier`) + `ARCHITECTURE.md` (fleet BC now populated; remove resolved deviations)
- [ ] 💾 Commit(s): backend layer via `/smart-commit`
- [ ] 🔀 `/create-pr` — **PR1 (backend)**. After merge, branch the FE phase off updated `main`.

### Frontend phase

- [ ] ✍️ Frontend test stubs (`test-writer-frontend` — red confirmed; `modified_functions` list attached below)
- [ ] 💻 Frontend Implementation (minimal — make failing tests pass only; no defensive code, no anticipation of future rules)
- [ ] 📸 Visual proof (`/visual-proof` — builder panel + fleet display states; stage screenshots)
- [ ] 🔍 Frontend Review (`reviewer-frontend` → `/review-triage` → apply Follow-ups)
- [ ] 🧹 `just format`
- [ ] 💾 Commit: frontend layer via `/smart-commit`

### Closure

- [ ] 🚩 **E2E deferred** — no `e2e/` dir; bootstrapping Tauri WebDriver via `/setup-e2e` is heavy infra out of scope for this feature. Record the deferral in `docs/techdebt.md`. _(Do not bootstrap here.)_
- [ ] 📚 Documentation: `ARCHITECTURE.md` (fleet/balance/new commands — if not already in PR1), `docs/roadmap.md` if a locked-decision detail shifted
- [ ] ✅ Spec check (`spec-checker`) [HARD GATE — halt on any uncovered SHB rule or command]
- [ ] 🧹 `just format`
- [ ] 💾 Commit: closure via `/smart-commit`
- [ ] 🔀 `/create-pr` — **PR2 (frontend + closure)**

---

## 2. Detailed Implementation Plan

### Migrations

None — persistence is `serde_json` + JSON in `assets/data/` (locked: no SQLite). The
config file `assets/data/balance.json` is the data-setup equivalent; no `just migrate` /
`just prepare-sqlx`.

### Backend — `src-tauri/src/`

**Config externalization (SHB-050) — `shared/`**

- `assets/data/balance.json` _(new)_ — groups: `time { tick_hours, turnaround_ticks }`,
  `economy { starting_credits, base_fare, fuel_leg_factor, engine_maint_base, payload_maint_base, aging_ticks { engine, payload } }`,
  `engines[] { id, brand, model, mark, power, tier, build_cost }`,
  `payloads[] { id, payload_type, size, capacity, mass, build_cost }`.
- `shared/domain/balance.rs` _(new)_ — `BalanceConfig` + `TimeConfig`/`EconomyConfig`/`EngineSpec`/`PayloadSpec` (serde **derive** only — pure, no `serde_json`/IO).
- `shared/infrastructure/balance_loader.rs` _(new)_ — `load_balance()` via `include_str!` + `serde_json::from_str` (infra owns the JSON parse), injected into the domain.
- `context/economy/domain/credits.rs` _(modify)_ — add `spend`/`subtract` (i64, **may go negative**, no clamp — SHB-036); **remove** `JOURNEY_REWARD` const (→ `economy.base_fare` in config, SHB-023/050).

**Fleet BC migration + new types (SHB-010–025/035/041) — `context/fleet/`**

- `context/fleet/domain/tier.rs` _(new)_ — `enum Tier { Ferry, Lunar, Planetar, System, Intergalactic }` (`Ord`, low→high) + str↔enum for seed parsing. Replaces tier strings (SHB-013).
- `context/fleet/domain/ship_state.rs` _(new — **move** from `world.rs`)_ — `ShipState` (unchanged shape).
- `context/fleet/domain/engine.rs` _(new)_ — fitted engine `{ engine_id, age }`; pure derivations: `speed` divisor input (power), `maintenance(age, cfg)` (SHB-030/031 linear-uncapped), `fuel(cfg)` (SHB-033 power×factor).
- `context/fleet/domain/payload.rs` _(new)_ — `enum PayloadType { Passenger, Freight }`; fitted payload `{ payload_id, age }`; `mass = size` (SHB-022), `maintenance(age, cfg)` (SHB-032), `revenue(cfg)` = size×base_fare (SHB-023). No fuel (SHB-034).
- `context/fleet/domain/ship.rs` _(new — **move + extend** from `world.rs`)_ — `Ship` gains `engine` + `payload`; `Ship::build(engine_spec, payload_spec)` factory placing idle (SHB-010/015), `tier()` = engine tier (SHB-013), `speed()` = power/size (SHB-020).
- `context/fleet/domain/mod.rs` _(new)_ — re-exports.
- `context/fleet/application/error.rs` _(new)_ — `FleetError` (`thiserror`): `EngineNotFound`, `PayloadNotFound`, `InsufficientCredits`, `ShipNotFound`, `ShipBusy` (SHB-012/041 + lookups).
- `context/fleet/application/mod.rs` _(new)_ — re-exports; `pub mod domain; pub mod application;` wired in `context/fleet/mod.rs`.

**Cartography (SHB-052)** — `assets/data/v0_world.json` route `duration_ticks` 5→3 (treated as base travel; speed divides it per SHB-021). No `Route` struct change.

**World integration — `use_cases/tick_world/world.rs` _(major modify)_**

- Import `Ship`/`ShipState` from `context/fleet` (post-move); thread `BalanceConfig` through boot + tick.
- Transit (SHB-020/021): on departure `transit_ticks = ceil(route.duration_ticks / speed)`.
- Turnaround (SHB-051): dwell = `cfg.time.turnaround_ticks` (was 1) — reconcile the multi-tick dwell with LIN-022/024 continuation (one state-step per tick still holds).
- Per-tick economy (SHB-030/032/035): each tick, debit engine+payload maintenance, `age += 1` for both blocks; fuel (SHB-033) debited on leg departure; reward (SHB-023) = size×base_fare on arrival.
- `World::build_ship(engine_id, payload_id, cfg)` (SHB-010/011/012/013/015) — catalog lookup (→ `EngineNotFound`/`PayloadNotFound`), credits ≥ cost (→ `InsufficientCredits`), debit, spawn idle at Earth.
- `World::preview_build(engine_id, payload_id, cfg)` → `BuildPreview` (SHB-017, no mutation).
- `World::scrap_ship(ship_id)` (SHB-040/041) — require idle (→ `ShipBusy`) / exists (→ `ShipNotFound`), remove.
- `WorldSnapshot` projection — ships resolve fitted refs → `ShipEngine`/`ShipPayload` (display fields + age); add `engine_catalog`/`payload_catalog` from config.
- Baseline ship (SHB-016) — seed references `chemical-mk1` + `passenger-1`, age 0, granted at load (no debit).

**Command boundary — `use_cases/tick_world/`**

- `api.rs` _(modify)_ — add `#[tauri::command] #[specta::specta]` `build_ship`, `preview_build`, `scrap_ship` → `Result<WorldSnapshot|BuildPreview, TickWorldError>`.
- `orchestrator.rs` _(modify)_ — delegate to the new `World` methods + snapshot.
- `error.rs` _(modify)_ — `TickWorldError` composite gains a `FleetError` arm.
- `shared/infrastructure/specta_builder.rs` + `lib.rs` _(modify)_ — register the 3 commands.

**Backend tests** (`test-writer-backend`): inline unit — `Tier` ordering, `speed` (power/size), maintenance aging (SHB-031/032 curve incl. beyond-interval), fuel (SHB-033), revenue (SHB-023), build validation (credits/lookup), scrap idle-gate (SHB-041), credits-go-negative (SHB-036). Integration — `build_ship`/`preview_build`/`scrap_ship` + an `advance_tick` economy round-trip. Red baseline before implementation.

### Frontend — `src/`

- `infra/gateway/world.ts` _(modify)_ — add `buildShip(engineId, payloadId)`, `previewBuild(engineId, payloadId)`, `scrapShip(shipId)` over `@/bindings` (unwrap `Result`, throw on error).
- `features/shipyard/BuilderPanel.tsx` _(new)_ — catalog pickers (engine + payload), live preview from `previewBuild`, Build button disabled-with-reason when unaffordable (SHB-060/061).
- `features/shipyard/useShipyard.ts` _(new)_ — selection state, preview fetch, build action; catalog read from snapshot.
- `features/shipyard/useShipyard.test.ts` + `BuilderPanel.integration.test.tsx` _(new)_.
- `features/main/Main.tsx` _(modify)_ — ship display shows engine (brand/model/mark) + payload (type/size) + age (SHB-062); scrap control on idle ship (SHB-063); "Build ship" entry point.
- `features/main/useMainState.ts` _(modify)_ — add `scrapShip` action + engine/payload/age presenters.
- `features/main/useMainState.test.ts` + `Main.integration.test.tsx` _(modify)_.
- `infra/i18n/locales/en.json` _(modify)_ — `shipyard.*`, `main.ship.engine/payload/age/scrap/build`, fleet error keys (use the `t()` adapter).
- `src/bindings.ts` — regenerated by `just generate-types` (between phases).

### Rules Coverage

| Rule    | Layer      | Task                                      | Notes                                                      |
| ------- | ---------- | ----------------------------------------- | ---------------------------------------------------------- |
| SHB-010 | backend+fe | `World::build_ship`; builder Build action | command `build_ship`                                       |
| SHB-011 | backend    | `build_ship` debit via `Credits::spend`   |                                                            |
| SHB-012 | backend    | `build_ship` → `InsufficientCredits`      |                                                            |
| SHB-013 | backend    | `Ship::tier()` = engine tier; `Tier` enum | resolves tier-string deviation                             |
| SHB-014 | backend    | catalog from `balance.json` (read-only)   |                                                            |
| SHB-015 | backend    | `build_ship` spawns idle at Earth         |                                                            |
| SHB-016 | backend    | seed baseline ship, age 0, no debit       | `v0_world.json`                                            |
| SHB-017 | backend    | `World::preview_build` → `BuildPreview`   | command `preview_build`                                    |
| SHB-020 | backend    | `Ship::speed` = power/size                |                                                            |
| SHB-021 | backend    | transit = ceil(base/speed)                | **amends LIN-021**                                         |
| SHB-022 | backend    | `payload.mass = size`                     |                                                            |
| SHB-023 | backend    | arrival reward = size×base_fare           | **amends LIN-030**                                         |
| SHB-024 | backend    | `capacity` from config (display)          |                                                            |
| SHB-025 | backend    | no refit (scrap+rebuild only)             | enforced by absence of a swap command                      |
| SHB-030 | backend    | engine maintenance/tick in `advance_tick` |                                                            |
| SHB-031 | backend    | engine maint linear-uncapped aging        |                                                            |
| SHB-032 | backend    | payload maint, gentler, uncapped          |                                                            |
| SHB-033 | backend    | fuel on leg departure = power×factor      |                                                            |
| SHB-034 | backend    | payload no fuel                           |                                                            |
| SHB-035 | backend    | block `age += 1` per tick                 |                                                            |
| SHB-036 | backend    | `Credits::spend` may go negative          |                                                            |
| SHB-040 | backend+fe | `World::scrap_ship`; scrap control        | command `scrap_ship`; `[unit-test-needed]` (FE scrap path) |
| SHB-041 | backend    | scrap idle-gate → `ShipBusy`              |                                                            |
| SHB-050 | backend    | `BalanceConfig` + loader                  | externalizes JOURNEY_REWARD                                |
| SHB-051 | backend    | turnaround = `cfg.turnaround_ticks`       | **amends LIN-020/022/024**                                 |
| SHB-052 | backend    | route base-travel from config seed        |                                                            |
| SHB-060 | frontend   | `BuilderPanel` + `useShipyard` preview    |                                                            |
| SHB-061 | frontend   | Build disabled-with-reason                |                                                            |
| SHB-062 | frontend   | `Main.tsx` ship blocks+age                | `[unit-test-needed]`                                       |
| SHB-063 | frontend   | `Main.tsx` scrap on idle                  | `[unit-test-needed]`                                       |

**`modified_functions`** (for `test-writer-frontend`, from `[unit-test-needed]` rules):
`[useMainState.ts:<engine/payload/age presenters>, useMainState.ts:scrapShip]`.

---

## 3. PR Plan

- **Strategy**: **2 PRs**
- **Estimate**: BE ~22 files / ~700 LOC; FE ~9 files / ~320 LOC; E2E deferred (no infra).

**PR1 — `feat(fleet): ship builder backend + economy`**

- **Scope**: backend (fleet migration + domain, `Tier`, `BalanceConfig` + loader, `Credits::spend`, `world.rs` economy fold-in, 3 commands, `balance.json` + `v0_world.json`), `just generate-types`, companion doc amendments (`ship-lines.md`, `logistics-contract.md`, `ARCHITECTURE.md`). Terminates at the Backend-phase `/create-pr`.
- **Dependency**: none — mergeable alone. Spec + contract already committed on `feat/v0.1.0`.
- **Branch suffix**: `feat/v0.1.0` (continues current branch) or `feat/ship-builder-be`.

**PR2 — `feat(shipyard): ship builder UI`**

- **Scope**: frontend (gateway, `shipyard` builder view, `main` fleet display + scrap, i18n) + closure (`spec-checker`, E2E-deferral note, final ARCHITECTURE touch-ups). Terminates at the closure `/create-pr`.
- **Dependency**: rebases off `main` **after PR1 merges** (needs the regenerated `bindings.ts`).
- **Branch suffix**: `feat/ship-builder-fe`.

> Branch/PR/merge mechanics are the user's call (core rule: no unilateral branch/PR);
> these suffixes are suggestions. The actual `/create-pr` runs only when the user authorizes it.
