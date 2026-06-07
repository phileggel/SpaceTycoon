# Implementation Plan — Ship Lines (LIN)

> Spec: `docs/spec/ship-lines.md` · Contract: `docs/contracts/logistics-contract.md`
> Backend root: `src-tauri/src` · Frontend root: `src` · No database (JSON persistence) · No ADRs.

Maps the 24 LIN rules onto DDD layers. **Line is new code → gold** (`context/logistics/`);
the ship state machine + `World` aggregate stay in `use_cases/tick_world/world.rs`
(pre-V0 scaffolding, modified in place per CLAUDE.md bit-by-bit — fleet migration is out of scope).

---

## 1. Workflow TaskList

**Setup**

- [ ] 📖 Read spec `docs/spec/ship-lines.md` + contract `docs/contracts/logistics-contract.md`
- [ ] 📖 Read conventions: `ARCHITECTURE.md`, `docs/backend-rules.md`, `docs/ddd-reference.md`, `docs/error-model.md`, `docs/frontend-rules.md`, `docs/i18n-rules.md`, `docs/frontend-visual-proof.md`, `docs/test_convention.md`
- [ ] 📖 Read codex: `docs/codex/glossary.md` (Line/Leg/Stop), `docs/codex/runtime/ship.md` (existing state machine), `docs/codex/runtime/route-assignment.md` (LineAssignment)
- _No constraining ADRs (none exist)._

**Backend phase**

- [ ] 🗄️ ~~Database migration~~ — N/A (JSON persistence; Line is reference data in `assets/data/v0_world.json`)
- [ ] ✍️ Backend test stubs (`test-writer-backend` from contract — red confirmed)
- [ ] 🏗️ Backend implementation (minimal — make failing tests pass, no defensive/anticipatory code)
- [ ] 🔍 Backend review (`reviewer-backend` + `reviewer-arch` in parallel → `/review-triage` → apply Follow-ups; halt on (b)/(c))
- [ ] 🔗 `just generate-types` → regenerates `src/bindings.ts` (adds `Line`, `LineEligibility`, `LogisticsError`; drops `RouteEligibility`)
- [ ] 🔧 `npx tsc --noEmit` → fix FE TS errors from new bindings only (minimal compile-fix to keep main-mergeable inside the branch — full UX is the FE phase)
- [ ] 🧹 `just format`
- [ ] 💾 Commit (suggested: `feat(logistics): Line aggregate + assign/unassign + auto-shuttle`)

**Frontend phase**

- [ ] ✍️ Frontend test stubs (`test-writer-frontend` from contract; `modified_functions`: `main.svelte.ts:blockerReason`, `main.svelte.ts:assign` — red confirmed)
- [ ] 💻 Frontend implementation (minimal — make failing tests pass)
- [ ] 📸 `/visual-proof` — capture idle/running/ineligible states (`.svelte` changed)
- [ ] 🔍 Frontend review (`reviewer-frontend` → `/review-triage` → apply Follow-ups)
- [ ] 🧹 `just format`
- [ ] 💾 Commit (suggested: `feat(main): per-line assign/unassign UI + cycle status`)

**Closure**

- [ ] ✍️ E2E scenarios (`test-writer-e2e`; run `/setup-e2e` first — not yet done) — assign→shuttle→reward→unassign critical path
- [ ] ▶️ `npm run test:e2e` → green (main agent triages failures)
- [ ] 🔍 Cross-cutting review (`reviewer-e2e` + `reviewer-security` _(new Tauri commands)_ in parallel → `/review-triage`)
- [ ] 📚 Docs: `ARCHITECTURE.md` (new `logistics` BC populated + `Line` + reworked ship state machine + first typed `{BC}Error`), `docs/codex/runtime/ship.md` (line_id on Loading/InTransit), `docs/techdebt.md` follow-ups
- [ ] ✅ `spec-checker` [HARD GATE — all 24 LIN rules + both commands covered]
- [ ] 🧹 `just format`
- [ ] 💾 Commit (suggested: `test(ship-lines): E2E + spec-checker closure`)
- [ ] 🔀 `/create-pr` → single PR `feat/ship-lines` (per PR Plan below)

---

## 2. Detailed Implementation Plan

### Backend

**New (gold — `context/logistics/`):**

| Path                                                   | Contents                                                                                                                                                                                                                                                                                                                   |
| ------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src-tauri/src/context/logistics/domain/line.rs`       | `Line { id, name, route_ids }` aggregate. Factory validates LIN-050 (closed cycle), LIN-051 (≥2 legs), LIN-053 (routes exist). Derived helpers: `stops()`, `required_tier()` (max `min_tier` across legs, LIN-012/051). Pure — no I/O.                                                                                     |
| `src-tauri/src/context/logistics/domain/mod.rs`        | re-export `Line`                                                                                                                                                                                                                                                                                                           |
| `src-tauri/src/context/logistics/application/error.rs` | `LogisticsError` — first typed `{BC}Error` per `error-model.md`: `#[serde(tag="code")]`, variants `ShipNotFound{ship_id}`, `LineNotFound{line_id}`, `ShipBusy`, `ShipNotAtLineStop{ship_body_id}`, `TierTooLow{ship_class, required_tier}`, `ShipNotAssigned{ship_id}`. `thiserror` + `serde::Serialize` + `specta::Type`. |
| `src-tauri/src/context/logistics/application/mod.rs`   | re-export `LogisticsError`                                                                                                                                                                                                                                                                                                 |
| `src-tauri/src/context/logistics/mod.rs`               | wire `domain` + `application` submodules (replaces the empty stub)                                                                                                                                                                                                                                                         |

**Modified (local standard — `use_cases/tick_world/`):**

| Path                                                               | Change                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `world.rs`                                                         | `World` gains `lines: Vec<Line>`. `ShipState::Loading`/`InTransit` gain `line_id` (LIN-016 position). New methods: `assign_ship_to_line(ship_id, line_id) -> Result<(), LogisticsError>` (LIN-011/012/013/014), `unassign_ship(ship_id) -> Result<(), LogisticsError>` (LIN-040/041/042/043 — sets an "unassign-pending" intent honored by the tick). `advance_tick` rework: on arrival → reward (LIN-030) → if assigned, continue next leg via Loading at arrival stop (LIN-022/023), preserving one-step-per-tick ordering (LIN-024); if unassign-pending, park `IdleAtBody` (LIN-041). Remove `assign_ship_to_route`. Snapshot: compute `line_eligibilities` (LIN-016), drop `route_eligibilities`; `WorldSnapshot` gains `lines`. `from_seed_json` validates lines (LIN-050/051/053) at load. |
| `orchestrator.rs`                                                  | thin delegates: `assign_ship_to_line`, `unassign_ship`; drop `assign_ship_to_route`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `api.rs`                                                           | Tauri commands `assign_ship_to_line` / `unassign_ship` → `Result<WorldSnapshot, LogisticsError>`. Remove `assign_ship_to_route`. `get_world_snapshot`/`advance_tick` keep signatures.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `src-tauri/src/shared/infrastructure/specta_builder.rs` + `lib.rs` | register the two new commands; drop `assign_ship_to_route`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `assets/data/v0_world.json`                                        | add `lines: [{ id, name, route_ids: ["earth-to-station","station-to-earth"] }]`; `ship1` stays `IdleAtBody` at `earth`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |

> `LineId`/`RouteId`/`BodyId`/`ShipId` stay `String` in V0 (matches current `world.rs`; newtype is the deferred fleet/shared-kernel gold, same deviation class as `ShipClass`). Line load-validity errors (LIN-050/051/053) surface through the existing `from_seed_json` boot path (not wire-visible commands), so they need not be `LogisticsError` variants.

### Frontend

| Path                                    | Change                                                                                                                                                                                                                                                                                                               |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/infra/gateway/world.ts`            | add `assignShipToLine(shipId, lineId)`, `unassignShip(shipId)`; remove `assignShipToRoute`. Re-export `Line`, `LineEligibility` types; drop `RouteEligibility`. Typed-error pass-through (F27): `unwrap` surfaces `LogisticsError` code.                                                                             |
| `src/features/main/main.svelte.ts`      | `MainState`: replace `assign()`→`assignToLine(shipId, lineId)`, add `unassign(shipId)`; eligibility lookup by `line_id` over `line_eligibilities`; `lineName()`; rework `blockerReason(blocker: EligibilityBlocker)` — map `ShipNotAtLineStop`/`TierTooLow{required_tier}`/`ShipBusy` to i18n. `[unit-test-needed]`. |
| `src/features/main/Main.svelte`         | per-line list with assign buttons (disabled + reason when ineligible, LIN-016/018); unassign button on the active line; render ship cycle position (current leg / dwell vs transit, LIN-016).                                                                                                                        |
| `src/infra/i18n/index.ts` + locale JSON | blocker keys: `main.blocker.ship-not-at-line-stop` (param `bodyName`), `main.blocker.tier-too-low` (param `tier` ← `required_tier`), `main.blocker.ship-busy`; line/assign/unassign labels.                                                                                                                          |
| `src/features/main/main.svelte.test.ts` | reworked by `test-writer-frontend` (drops `route_eligibilities`/`station-to-moon` fixtures → line fixtures).                                                                                                                                                                                                         |

### Rules Coverage

| Rule    | Layer    | Task                                                                           | Notes                  |
| ------- | -------- | ------------------------------------------------------------------------------ | ---------------------- |
| LIN-010 | be+fe    | `World::assign_ship_to_line` + gateway `assignShipToLine` + Main.svelte button | command                |
| LIN-011 | backend  | `assign_ship_to_line` idle+at-stop guard; re-assignable when parked            |                        |
| LIN-012 | backend  | tier guard vs `Line::required_tier` → `TierTooLow`                             |                        |
| LIN-013 | backend  | not-idle guard → `ShipBusy`                                                    |                        |
| LIN-014 | backend  | body-not-a-stop guard → `ShipNotAtLineStop`                                    |                        |
| LIN-015 | be+fe    | remove `assign_ship_to_route` (BE + gateway + bindings)                        | breaking               |
| LIN-016 | be+fe    | `line_eligibilities` in snapshot + Main.svelte presentation                    |                        |
| LIN-017 | backend  | per-ship cycle position (no per-line cap)                                      | not exercised (1 ship) |
| LIN-018 | frontend | `main.svelte.ts:blockerReason`                                                 | `[unit-test-needed]`   |
| LIN-020 | backend  | 1-tick `Loading` dwell before transit                                          | reuses existing state  |
| LIN-021 | backend  | `InTransit` for leg `duration_ticks`                                           |                        |
| LIN-022 | backend  | `advance_tick` arrival → next leg                                              |                        |
| LIN-023 | backend  | cyclic wrap last→first leg                                                     |                        |
| LIN-024 | backend  | two-pass tick ordering preserved                                               | existing invariant     |
| LIN-030 | backend  | reward on each arrival (`JOURNEY_REWARD`)                                      | economy const          |
| LIN-040 | be+fe    | `World::unassign_ship` + gateway `unassignShip` + button                       | command                |
| LIN-041 | backend  | unassign in transit finishes leg, rewards, parks                               |                        |
| LIN-042 | backend  | unassign while dwelling parks immediately                                      |                        |
| LIN-043 | backend  | unassign free ship → `ShipNotAssigned`                                         |                        |
| LIN-050 | backend  | `Line` factory: closed-cycle validation at load                                |                        |
| LIN-051 | backend  | `Line` factory: ≥2 legs at load                                                |                        |
| LIN-052 | backend  | lines fixed reference data (no authoring command)                              | scope-out              |
| LIN-053 | backend  | `Line` factory: routes-exist validation at load                                |                        |

---

## 3. PR Plan

- **Strategy**: `1 PR`
- **Estimate**: BE ~9 files / ~400 LOC; FE ~6 files / ~250 LOC. Under the 20-file/500-LOC threshold, and the contract reshape (`route_eligibilities`→`line_eligibilities`, `assign_ship_to_route` removal) couples the layers — a BE-only merge would red the FE build on `main`.
- **PR list**:
  - **Title**: `feat(logistics): ship lines — assign/unassign + auto-shuttle`
  - **Scope**: all layers. Internal commits phase BE → FE → closure; the BE commit carries the minimal FE binding compile-fix so each commit keeps `just check` green. PR terminates after the Closure `/create-pr` checkpoint.
  - **Dependency**: none — branches off current `main`.
  - **Branch**: `feat/ship-lines` (already created).

> `/create-pr` fires once, at the end of Closure.
