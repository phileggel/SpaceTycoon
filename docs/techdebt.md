# Tech debt

Observations of code smells, inconsistencies and brittle patterns — agent-owned
(`docs/workflow.md` § 2). Not commitments: an entry becomes work when its `DEBT-NNN`
is queued in `docs/todo.md` § Next. Each entry describes _what's odd_, not _what to
do_. Ids are permanent and never reused; newest entries first; an entry is removed in
the pull request that resolves it.

---

## 2026-10-03 — DEBT-023 — nothing mechanical keeps a game decision out of the interface

**Found by:** manual (logic-in-Rust audit, branch `chore/logic-in-rust`)

**Where:** `scripts/` (no architecture check exists) / `.claude/agents/reviewer-frontend.md`

**Severity:** 🔵

**Observation:** F29 is enforced only by the local `reviewer-frontend` run. No script fails when feature code gains a new comparison on game values, a `.filter(` / `.sort(` / `.reduce(` or a `Math.` use, so a pull request that skips the reviewer can add a decision unnoticed. The sibling projects freeze today's sites per file in an allowlist that may only shrink; this project has chosen to keep its checks light until a failure shows the need.

---

## 2026-10-03 — DEBT-022 — the snapshot is not shaped like the screen, so the view joins and counts

**Found by:** manual (logic-in-Rust audit, branch `chore/logic-in-rust`)

**Where:** `src/features/main/useMainState.ts` (`bodyName`, `routeName`, `lineName`, `eligibilityFor`), `src/features/main/Main.tsx` (`line.route_ids.length`), `src/features/main/useMainState.ts` (`SIM_SPEEDS`)

**Severity:** 🔵

**Observation:** A ship's state carries ids, and the view looks each one up in `world.bodies` / `world.routes` / `world.lines` to print a name, pairs each line with its eligibility by id, and counts a line's legs itself. The list of selectable speeds and its order are a constant in the interface, while their rates come from `balance.json`. None of these is a decision, but each is a figure or a pairing the backend already has and the interface rebuilds.

---

## 2026-10-03 — DEBT-021 — where things are in space is worked out by the view

**Found by:** manual (logic-in-Rust audit, branch `chore/logic-in-rust`)

**Where:** `src/features/space_view/layout.ts` (`bodyLayout`, `shipPoint`), `src/features/main/Main.tsx` (progress bar width)

**Severity:** 🟡

**Observation:** Bodies carry no coordinates in the snapshot, so `bodyLayout` invents them from their order in the list: where Earth and the Moon sit is decided by the canvas, not by `cartography`. A ship's position along its leg is then derived in the view from `progress_ticks / duration_ticks`, and the same ratio is computed a second time for the progress bar in `Main.tsx` — once with a guard against a zero duration and once without. Easing the marker between two ticks is rendering; the position and the progress it eases toward are game state.

---

## 2026-10-03 — DEBT-020 — pausing for the build view, and the speed itself, live in the interface

**Found by:** manual (logic-in-Rust audit, branch `chore/logic-in-rust`)

**Where:** `src/features/main/Main.tsx` (`openBuild`, `closeBuild`, `resumeSpeed`), `src/features/main/useMainState.ts` (`simSpeed`), `docs/spec/ship-builder.md` (SHB-064, SHB-065)

**Severity:** 🟡

**Observation:** "The game is paused while a ship is being composed, and the previous speed comes back afterwards" is a game rule, and the interface carries it out: it remembers the speed in a ref, sends `pause`, and sends the remembered speed on exit. The snapshot does not carry the current speed, so the interface keeps its own copy, assumes `pause` at start, and updates it before the backend has answered — after a failed command, or a reload, the highlighted speed and the scheduler's real speed can differ. The spec tags both rules "(frontend)".

---

## 2026-10-03 — DEBT-019 — what a ship may do is read off its state by the view

**Found by:** manual (logic-in-Rust audit, branch `chore/logic-in-rust`)

**Where:** `src/features/main/Main.tsx` (`assignedLineId`, `isIdle`, `activeShipId`), `src-tauri/src/use_cases/tick_world/world.rs` (`ships.first()` in `snapshot`)

**Severity:** 🟡

**Observation:** The view decides which controls a ship gets from `state.kind`: scrap only when `IdleAtBody` (SHB-040), unassign whenever the state names a line. The backend applies the same rules when the command arrives (`ShipNotIdle`), so each rule is written twice and the two can drift. The ship that receives an assignment is `world.ships[0]` in the view, mirroring `ships.first()` in the backend's eligibility computation — one choice made on both sides; TODO-003 replaces that choice with the player's.

---

## 2026-10-03 — DEBT-018 — the interface decides whether a ship can be afforded

**Found by:** manual (logic-in-Rust audit, branch `chore/logic-in-rust`)

**Where:** `src/features/shipyard/useShipyard.ts` (`buildBlockReason`), `docs/spec/ship-builder.md` (SHB-061)

**Severity:** 🟡

**Observation:** `buildBlockReason` compares `preview.build_cost` with the credits it was handed and turns the result into the "unaffordable" reason and the disabled Build control. The backend makes the same comparison when the build command arrives (SHB-012, `InsufficientCredits`), and `BuildPreview` carries the figures but not the verdict, so the rule exists in both languages. The spec tags SHB-061 "(frontend)".

---

## 2026-06-28 — DEBT-017 — pixi.js inflates the main bundle (no code-split)

**Found by:** reviewer-infra (branch `feat/v0.2.0` @ space-view canvas)

**Where:** package.json (pixi.js ^8) / vite build output

**Severity:** 🔵

**Observation:** adding `pixi.js` pushes the main Vite chunk to ~627 KB (gzip ~197 KB), over the 500 KB warning threshold. Pixi is legitimately large; the fix is to defer it — `React.lazy` + `Suspense` around `SpaceCanvas` (no vite config change) or a `manualChunks` `vendor-pixi` split. Low urgency for a desktop app where the canvas is the primary view; revisit when more views land. The npm-audit advisories surfaced at install (jsdom→undici, esbuild→vite→vitest) are dev-tooling only, not pixi, and already tracked (2026-06-06).

---

## 2026-06-28 — DEBT-016 — build view lacks a full focus trap

**Found by:** reviewer-frontend (branch `feat/v0.2.0` @ build-view redesign)

**Where:** src/features/shipyard/BuildView.tsx (overlay) + BlockSlot.tsx (picker)

**Severity:** 🔵

**Observation:** the `role="dialog" aria-modal` overlay now focuses itself on open and closes on Escape (BlockSlot pickers too), but Tab is not trapped — a keyboard user can Tab into the paused standard view behind the `fixed inset-0` surface. Full WAI-ARIA modal behaviour (Tab/Shift-Tab boundary, focus restore to the FAB on close) is deferred; the cheap wins (focus-on-open, Escape-to-cancel) shipped. The block picker was also simplified from an incomplete `role="listbox"` to a plain disclosure (button + list) to avoid an ARIA role conflict; a real listbox with arrow-key nav lands with the a11y pass.

---

## 2026-06-28 — DEBT-015 — startup data-load panics via `expect`

**Found by:** reviewer-backend (branch `feat/v0.2.0` @ engine PR2)

**Where:** src-tauri/src/shared/infrastructure/scheduler.rs (`load_tick_rates`) + src-tauri/src/lib.rs (`load_initial_world`)

**Severity:** 🔵

**Observation:** both parse bundled `assets/data/*.json` (baked via `include_str!`) and `expect` on parse failure, panicking inside `setup()` before the event loop starts. `include_str!` guarantees the bytes exist + are UTF-8 at compile time but not valid JSON structure — that runs at startup. Practical risk is low: inline tests (`scheduler::tests`, `world` seed tests) parse the same files, so a malformed bundle fails CI before merge. Kept consistent with the established `load_initial_world().expect(...)` startup idiom. The clean fix is to thread `Result` out of both loaders and bubble through the `setup()` closure (which already returns `Result`); migrate both together so the startup path is uniform.

---

## 2026-06-28 — DEBT-014 — no concurrency guard between auto-tick and user commands

**Found by:** reviewer-frontend (original), manual (regression) (branch `feat/v0.2.0`)

**Where:** src/features/main/useMainState.ts (`run`)

**Severity:** 🔵

**Observation:** `run` has no re-entrancy guard, so an auto-tick can fire while a user command (assign/scrap/unassign) is in flight; whichever resolves last sets `world`. Benign today because every command returns the full authoritative `WorldSnapshot`, so any transient overwrite self-heals within one tick. A `useRef` guard was tried but **removed** — combined with React StrictMode's double-mount it dropped the initial load's refetch and stuck the UI on "Loading world..." (covered now by a StrictMode regression test in `Main.integration.test.tsx`). The correct fix, if a real race ever surfaces, is a per-request generation token / `AbortController` that ignores stale resolutions without blocking new calls.

---

## 2026-06-27 — DEBT-013 — fleet `BalanceConfig` holds non-fleet config

**Found by:** reviewer-arch (branch `feat/v0.1.0` @ SHB)

**Where:** src-tauri/src/context/fleet/domain/config.rs (`TimeConfig`, `EconomyConfig.starting_credits`)

**Severity:** 🔵

**Observation:** `BalanceConfig` lives in `fleet/domain` (defensible — its `EngineSpec`/`PayloadSpec` reference `Tier`, so `shared/domain` ownership would invert the dependency). But two sub-fields read cross-cutting: `TimeConfig` (`tick_hours`, `turnaround_ticks` — scheduler concerns) and `EconomyConfig.starting_credits` (an economy seed). When a dedicated tick/economy config type is formalized, these could migrate to `shared/domain/`, leaving `BalanceConfig` holding only the catalogs.

---

## 2026-06-27 — DEBT-012 — orchestrator/composite typed-error seams

**Found by:** reviewer-arch, reviewer-backend (branch `feat/v0.1.0` @ SHB)

**Where:** src-tauri/src/use_cases/tick_world/orchestrator.rs + context/fleet/application/error.rs

**Severity:** 🔵

**Observation:** Two small seams in the use-case error model. (1) The `orchestrator` functions return BC-specific errors (`LogisticsError` / `FleetError`) rather than the `TickWorldError` composite; the conversion happens via `?` + `#[from]` at the api.rs boundary. Consistent, but means the aggregator leaks BC error types. (2) `FleetError::ShipNotFound` shares its wire `code` + shape (`{ code, ship_id }`) with `LogisticsError::ShipNotFound` — a deliberate, FE-transparent overlap (identical concept → identical message), kept because renaming has no user-facing benefit; revisit only if the two ever need to diverge.

---

## 2026-06-27 — DEBT-011 — backend `tracing` logs lack the `target: BACKEND` field

**Found by:** reviewer-backend (branch `feat/v0.1.0` @ SHB; updated `feat/v0.2.0` @ actor PR1)

**Where:** src-tauri/src/use_cases/tick_world/api.rs (`actor_gone()`)

**Severity:** 🔵

**Observation:** B29/B30 want backend-specific logs tagged `target: BACKEND` against a named `BACKEND` constant in `shared::infrastructure::logger`. That constant does not exist yet. The actor refactor removed the per-command lock-poison logs; the single remaining production `tracing::error!` is in `actor_gone()` and still omits the target. Introducing the logger constant + tagging the call site is a single small infra sweep.

---

## 2026-06-27 — DEBT-010 — features lack an `index.ts` public surface (F1)

**Found by:** reviewer-arch (branch `feat/v0.1.0` @ SHB-FE)

**Where:** src/features/main/ (and the `ledger`/`routes`/`space_view` stubs)

**Severity:** 🔵

**Observation:** F1 wants each feature to expose a controlled public surface via `index.ts`. `features/shipyard/` got one this branch (it is imported cross-feature by `main`), but `features/main/` and the stub features still reach in by file path. Also `infra/gateway/world.ts` is a single shared gateway rather than per-feature `gateway.ts` files — both hooks consume it correctly (no component imports `@/bindings`), so this is a layout-convention gap, not a leak. Add `index.ts` per feature when each is next touched.

---

## 2026-06-27 — DEBT-009 — `features/main/` sub-features are not in their own subfolders (F2)

**Found by:** reviewer-arch (branch `feat/v0.1.0` @ tick-speed)

**Where:** src/features/main/ (Main.tsx, useMainState.ts, useTicker.ts at the feature root)

**Severity:** 🔵

**Observation:** F2 wants each sub-feature in its own snake_case subfolder (e.g. `features/main/game_view/`) with its component + hooks + tests colocated. `features/main/` keeps everything flat at the root. Harmless at current size; revisit if the main view splits into multiple distinct surfaces.

---

## 2026-06-27 — DEBT-008 — i18n keys use kebab-case, not the F-rules snake_case

**Found by:** reviewer-frontend, reviewer-arch (branch `feat/v0.1.0` @ SHB / tick-speed)

**Where:** src/infra/i18n/locales/en.json (whole file)

**Severity:** 🔵

**Observation:** `docs/i18n-rules.md` prescribes snake_case for every key segment (`auth.login_form.submit_button`); the locale file is uniformly kebab-case for multi-word segments (`main.ship.idle-at`, `simulation.speed-label`, `builder.build-cost`). New SHB/ticker keys followed the established kebab pattern to keep the file internally consistent rather than introduce a mixed standard. A one-shot rename of the whole file to snake_case (keys + all `t("…")` call sites) is the gold fix.

---

## 2026-06-27 — DEBT-007 — error surfaces use raw Tailwind red, not an M3 token

**Found by:** reviewer-frontend (branch `feat/v0.1.0` @ SHB-FE)

**Where:** src/features/main/Main.tsx (error alert + scrap-confirm) + src/features/shipyard/BuilderPanel.tsx (error `<p>`)

**Severity:** 🔵

**Observation:** Error/destructive surfaces use raw `text-red-100` / `border-red-400/60` / `bg-red-950/40` rather than a shared M3 error token (e.g. a `text-error` alias). The pattern pre-dates this branch (the main error alert); the SHB builder + scrap-confirm follow it for consistency. Best fixed as one M3-token migration across all error surfaces, not per-component.

---

## 2026-06-07 — DEBT-006 — visual proof not captured for the Main UI (infra absent)

**Found by:** manual (Phase 3) (branch `feat/ship-lines` @ `0ca24be`)

**Where:** src/features/main/Main.tsx / scripts/visual-proof-capture.mjs

**Severity:** 🔵

**Observation:** `/visual-proof` was skipped for this feature: Playwright is not installed and there is no per-component preview harness, so capturing screenshots of the idle / running / ineligible-with-reason states would require a one-time `/setup`-style bootstrap. The states are behaviour-verified by the 9 `Main.integration.test.tsx` integration tests in the interim. A future `/setup-visual-proof` would install Playwright + a preview harness and let the screenshot artifact be generated.

---

## 2026-06-07 — DEBT-005 — gateway flattens typed command errors to a string (F27)

**Found by:** reviewer-frontend (branch `feat/ship-lines` @ `0ca24be`)

**Where:** src/infra/gateway/world.ts (`unwrap`)

**Severity:** 🟡

**Observation:** The gateway `unwrap` throws `new Error(error.code)` for the typed `TickWorldError`/`LogisticsError` union, discarding the structured `code` before it reaches the viewmodel — so `useMainState`'s `errorMessage` holds a raw code string (e.g. `"ShipNotAtLineStop"`) rendered verbatim in the error alert. Low-frequency in V0 because line eligibility pre-screens these errors and disables the assign button before they can fire. A presenter mapping `LogisticsError.code → i18n` (the F27 pipeline) is the post-V0 fix as the logistics command set grows. Related: the `shipStatus` presenter resolves via `t()` directly instead of returning an i18n key like the reworked `blockerReason` — same presenter-purity gap.

---

## 2026-06-07 — DEBT-004 — Line couples to cartography Route; stops/required_tier panic on missing routes

**Found by:** reviewer-arch, reviewer-backend (branch `feat/ship-lines` @ `0ca24be`)

**Where:** src-tauri/src/context/logistics/domain/line.rs

**Severity:** 🔵

**Observation:** `logistics/domain/Line` takes `&[Route]` (cartography's public type) in `validate`/`stops`/`required_tier`, structurally coupling the two BCs at the domain layer; `stops`/`required_tier` carry an informal "call only after validate" precondition and panic otherwise. A `ValidatedLine<'a>` wrapper (holding resolved `&Route`s) returned by `validate`, and/or a purpose-built port type instead of cartography's `Route`, would remove both the panics and the coupling once cartography stabilises.

---

## 2026-06-07 — DEBT-003 — capability tier is a stringly-typed rank with a duplicated ladder

**Found by:** reviewer-backend, reviewer-arch (branch `feat/ship-lines` @ `0ca24be`; partially resolved on `feat/v0.1.0` (SHB))

**Where:** context/logistics (`LogisticsError::TierTooLow`, `EligibilityBlocker::TierTooLow`) + context/logistics/domain/line.rs (`required_tier`'s local `TIERS`)

**Severity:** 🟡

**Observation:** SHB introduced `fleet::Tier` (`#[derive(Ord)] enum Tier { Ferry, … }`) and `world.rs` now ranks via it, removing that duplication. **Remaining**: `LogisticsError`/`EligibilityBlocker` still carry tier as `String`, and `line.rs::required_tier` still returns a `&str` from a local `TIERS` slice — bridged to `Tier` in the `tick_world` aggregator. A `[DECISION]` is open on whether `Tier` is fleet-owned or belongs in `shared/domain/` (shared kernel) so logistics can reference it without a cross-context import (B13).

---

## 2026-06-07 — DEBT-002 — tick_world read commands still use Result<\_, String>

**Found by:** reviewer-backend, reviewer-arch (branch `feat/ship-lines` @ `0ca24be`; still open on `feat/v0.1.0` (SHB))

**Where:** src-tauri/src/use_cases/tick_world/api.rs (`get_world_snapshot`, `advance_tick`)

**Severity:** 🟡

**Observation:** `get_world_snapshot` and `advance_tick` predate the typed-error work and still return `Result<WorldSnapshot, String>`, collapsing failures into an opaque string the FE cannot narrow on a `code`. SHB made the underlying `World::snapshot` / `advance_tick` infallible, so the only remaining issue is the `String` actor-unavailable wrapper in these two commands — they could surface `TickWorldError::UnknownError` like the mutating commands for a uniform typed wire. PR2 of the actor work removes `advance_tick` (the tick moves into the backend) and is the natural point to type `get_world_snapshot`.

---

## 2026-06-06 — DEBT-001 — npm audit skips devDependency advisories

**Found by:** reviewer-infra (branch `ci/adapt-gold-ci` @ `70f3baa`)

**Where:** .github/workflows/security-audit.yml:39

**Severity:** 🔵

**Observation:** The `npm audit` job runs with `--omit=dev`, so advisories against build/test tooling (devDependencies) produce no CI signal — only production-bundle dependencies are scanned.

---
