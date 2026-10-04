# Tech debt

Observations of code smells, inconsistencies and brittle patterns — agent-owned
(`docs/workflow.md` § 2). Not commitments: an entry becomes work when its `DEBT-NNN`
is queued in `docs/todo.md` § Next. Each entry describes _what's odd_, not _what to
do_. Ids are permanent and never reused; newest entries first; an entry is removed in
the pull request that resolves it.

---

## 2026-10-04 — DEBT-040 — the save commands do their file work on the async runtime

**Found by:** reviewer-backend (release sweep, v0.3.0)

**Where:** `src-tauri/src/use_cases/shared/game_persistence.rs` (`save`, `load`, `slot`), `src-tauri/src/shared/infrastructure/persistence.rs`

**Severity:** 🔵

**Observation:** Saving, loading and reading the slot run `std::fs` calls — including a flush to disk — directly inside async commands, under a `std` mutex. Nothing deadlocks (the lock is never held across an await) and the file is a few kilobytes, but a slow disk stalls a runtime worker for as long as the write takes. How long that is was not measured.

---

## 2026-10-04 — DEBT-039 — the world's lookups rely on "validated at boot" expects

**Found by:** reviewer-backend (release sweep, v0.3.0)

**Where:** `src-tauri/src/use_cases/tick_world/world.rs` (nine `expect("… validated at boot")` in non-test code)

**Severity:** 🔵

**Observation:** Engine, payload, route and tier lookups in the tick and the snapshot `expect` that `validate` accepted the world, which it does on both the start and the load path. The invariant holds today; nothing in the types carries it, so a new way to change a ship or a route that skips `validate` would turn a bad id into a panic that ends the looper.

---

## 2026-10-04 — DEBT-038 — two errors share the wire code `ShipNotFound`

**Found by:** reviewer-backend (release sweep, v0.3.0)

**Where:** `src-tauri/src/context/fleet/application/error.rs`, `src-tauri/src/context/logistics/application/error.rs`, `src/bindings.ts`

**Severity:** 🔵

**Observation:** `FleetError::ShipNotFound` and `LogisticsError::ShipNotFound` serialize to the same code with the same shape, and both sit in the untagged `TickWorldError`. The interface reads only the code, so nothing misbehaves; `ShipNotIdle` was renamed away from `ShipBusy` for exactly this reason and this pair was left.

---

## 2026-10-04 — DEBT-037 — the build view keeps the previous preview and its error a moment too long

**Found by:** reviewer-frontend (release sweep, v0.3.0)

**Where:** `src/features/shipyard/useShipyard.ts`, `src/features/shipyard/BuildView.tsx`

**Severity:** 🔵

**Observation:** When the player changes the engine or the payload, the previous pair's figures stay on screen, and Build stays enabled, until the new preview answers; the backend still refuses a build it would not accept. A preview that failed leaves its alert up after a later preview succeeds — only a build attempt clears it.

---

## 2026-10-04 — DEBT-036 — `world.rs` carries every cross-context rule in one file

**Found by:** reviewer-arch (branch `feat/todo-002-water-ice-loop`)

**Where:** `src-tauri/src/use_cases/tick_world/world.rs`

**Severity:** 🔵

**Observation:** The file holds the world, its tick, its checks, the save conversion, every wire view and their tests: about 2 800 lines, 475 of them added with the market. The seams are there — the market's loading and paying, the wire views (`FleetShip`, `LineCard`, `MarketView`), the save conversion, the test modules — but nothing splits along them. `Delivery` is both a wire type and saved world state, so a change to what the panel shows is also a change to the save format.

---

## 2026-10-04 — DEBT-035 — credits and counters use unchecked arithmetic

**Found by:** reviewer-backend, reviewer-security (branch `feat/todo-001-save-load`)

**Where:** `src-tauri/src/context/economy/` (`Credits::add`, `spend`), `src-tauri/src/use_cases/tick_world/world.rs` (`tick += 1`, block `age`, `dwell_ticks`, `progress_ticks`)

**Severity:** 🔵

**Observation:** The world's sums and counters add without a check. A game reaches none of their limits by play, but a saved game edited by hand can now set any of them to its maximum: the next addition then wraps in a release build and panics in a debug build, which ends the looper. A load checks ids, the ship-number counter and each hold's size (SAV-023, MKT-013); it does not bound credits, the tick, the ages (`engine_maintenance` multiplies by the age) or a hold's unit price (`Cargo::earning_at` subtracts it).

---

## 2026-10-04 — DEBT-033 — the error model prescribes a log target no code uses

**Found by:** reviewer-backend (branch `refactor/debt-002-typed-read-errors`)

**Where:** `docs/error-model.md` (logging of internal errors), `src-tauri/src/use_cases/tick_world/api.rs` (`actor_gone`, `scheduler_gone`)

**Severity:** 🔵

**Observation:** `docs/error-model.md` asks internal errors to be logged with `target: BACKEND`. No Rust file defines or uses a `BACKEND` target: the two helpers that log a dead actor or scheduler call `tracing::error!` with no target. Either the document describes a convention this project never adopted, or the code is missing it.

---

## 2026-10-04 — DEBT-032 — the map follows a window resize only when the next world arrives

**Found by:** reviewer-frontend (branch `feat/todo-005-ships-glide`)

**Where:** `src/features/space_view/SpaceCanvas.tsx` (`Scene`)

**Severity:** 🔵

**Observation:** `Scene` reads `app.screen` while rendering to frame the bodies, and nothing re-renders it when the canvas is resized: Pixi resizes the canvas, but the bodies, routes and ships keep the old framing until the next world is published. That is up to one tick while the world runs, and for as long as it stays paused.

---

## 2026-10-04 — DEBT-031 — where bodies sit has no business rule

**Found by:** spec-reviewer, contract-reviewer (branch `refactor/debt-021-positions-from-backend`)

**Where:** `docs/spec/ship-lines.md` (Context, LIN-025), `docs/codex/entities/body.md`, `docs/contracts/logistics-contract.md` (`Body`), `src-tauri/src/context/cartography/domain/body.rs`

**Severity:** 🔵

**Observation:** Every body carries a `position`, ships are placed from it (LIN-025) and the map draws it (LIN-062, a frontend rule with no backend rule behind it), yet no spec states it: there is no cartography spec or contract, so the place of a body is described only in the codex, and `Body` is declared in the logistics contract for want of its own. Nothing says that two bodies may not share a place, or which way the y axis points on the map. `Route` is in the same position and is declared in no contract.

---

## 2026-10-04 — DEBT-030 — the contracts say commands return the world; they return nothing

**Found by:** contract-reviewer (branch `refactor/debt-020-build-pause`)

**Where:** `docs/contracts/fleet-contract.md` (Commands table, note under Shared Types), `docs/contracts/logistics-contract.md` (Commands table), `src-tauri/src/use_cases/tick_world/api.rs`

**Severity:** 🟡

**Observation:** Both contracts list `WorldSnapshot` as the return value of `build_ship`, `scrap_ship`, `assign_ship_to_line` and `unassign_ship`, and the fleet contract says this matches "every other mutating command in the project". Since the world moved onto the `world-updated` stream, those commands return `()` and the snapshot arrives on the stream (`ARCHITECTURE.md` § Tauri command surface says so). The contracts were not updated with that change. They also write each command's arguments as a struct (`BuildShipArgs`, `AssignShipToLineArgs`, …) where the wire takes plain positional arguments, and still name an `advance_tick` command that no longer exists.

---

## 2026-10-04 — DEBT-029 — the scheduler imports the engine's types from a use case

**Found by:** reviewer-arch (branch `refactor/debt-020-build-pause`)

**Where:** `src-tauri/src/shared/infrastructure/scheduler.rs` (`use crate::use_cases::tick_world::{SpeedControl, TickRates, WorldCommand}`), `src-tauri/src/use_cases/tick_world/speed.rs`

**Severity:** 🔵

**Observation:** `shared/` is meant to know nothing above it (B1), yet the scheduler in `shared/infrastructure` imports its speed and command types from `use_cases/tick_world`. The import predates the build pause; that work added `SpeedControl`, a value that carries a game rule, to it. `speed.rs` also keeps the pure value types (`SimSpeed`, `SpeedControl`, `TickRates`, `Cadence`) in the same file as `change_speed`, which depends on tokio's `watch` channel, so the pure part cannot be lifted out as it stands. `TickRates` is read from `balance.json` by `load_tick_rates`, which stays in the scheduler, apart from the type it fills. `use_cases/shared/game_persistence.rs` and the `save_game` / `load_game` commands import the world and its handle from `use_cases/tick_world` for the same reason: the engine's types live in a use case, so everything that drives the engine imports one.

---

## 2026-10-04 — DEBT-028 — the engine's commands have no contract

**Found by:** manual (branch `refactor/debt-020-build-pause`)

**Where:** `docs/contracts/` (no `engine-contract.md`), `src-tauri/src/use_cases/tick_world/api.rs` (`get_world_snapshot`, `set_sim_speed`), `docs/spec/engine.md`

**Severity:** 🟡

**Observation:** `set_sim_speed` and `get_world_snapshot` belong to the engine spec (ENG), which has no contract: their arguments, return values and errors are described only in `ARCHITECTURE.md` and in the code. `set_sim_speed` returns a `Cadence` — the speed the world runs at and its tick period (ENG-032) — and that return value has no contract to be recorded in, although the interface's speed control and the map's glide depend on it. `begin_build` and `end_build` change engine state too; they are recorded in the fleet contract because their rules are ship-builder rules, and `SimSpeed` and `Cadence` are declared there for the same reason — all would sit more naturally in an engine contract.

---

## 2026-10-04 — DEBT-027 — nothing shows that a ship in transit has been asked to unassign

**Found by:** spec-reviewer (branch `refactor/debt-019-ship-actions`)

**Where:** `src/features/main/Main.tsx` (unassign control), `src-tauri/src/use_cases/tick_world/world.rs` (`unassign_pending`), `docs/spec/ship-lines.md` (LIN-041, LIN-044)

**Severity:** 🔵

**Observation:** A ship unassigned while in transit finishes its leg and parks on arrival (LIN-041). Until then it still runs its line, so the Unassign control stays on screen exactly as before the click and the player cannot tell the request was taken. The pending park is known to the backend (`unassign_pending`) but is not in the snapshot. Whether to show "parking on arrival", or hide the control, is the owner's call.

---

## 2026-10-04 — DEBT-026 — a line with one leg reads "1 legs"

**Found by:** manual (first visual proof of the main view, branch `chore/debt-006-screenshot-tooling`)

**Where:** `src/features/main/Main.tsx` (`main.lines.legs`), `src/infra/i18n/locales/en.json`

**Severity:** 🔵

**Observation:** The leg count under a line's name is one fixed string with a number in it, so a single-leg line shows "1 legs". The i18n helper has no plural form.

---

## 2026-10-04 — DEBT-025 — after a failed load the main view still says "Loading world…"

**Found by:** manual (first visual proof of the main view, branch `chore/debt-006-screenshot-tooling`)

**Where:** `src/features/main/Main.tsx` (the `world === null` branch)

**Severity:** 🔵

**Observation:** When the first snapshot cannot be fetched, the view shows the error alert and, under it, "Loading world…" for ever: the same `world === null` covers "not loaded yet" and "could not load", and nothing offers to try again (`screenshots/Main-dark-error.png`).

---

## 2026-10-04 — DEBT-024 — a docs-only pull request waits on the whole pipeline

**Found by:** manual (branch `docs/queue-2026-10-04`, gh#12)

**Where:** `.github/workflows/quality.yml` (jobs `frontend`, `backend`), `.githooks/pre-push`

**Severity:** 🔵

**Observation:** A pull request that changes only Markdown still runs the frontend and backend jobs — about eight minutes for the backend build, tests and coverage — and the pre-push hook runs the full local suite twice more (once for the branch, once when `just merge` pushes `main`). Nothing in a docs-only diff can change their result, so each queue or closure edit costs roughly a quarter of an hour of waiting before it can merge.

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

**Observation:** F2 wants each sub-feature in its own snake_case subfolder (e.g. `features/main/game_view/`) with its component + hooks + tests colocated. `features/main/` keeps everything flat at the root, and `Main.tsx` now holds the save controls and the market panel as private components beside the fleet and lines panels. Harmless at current size; revisit if the main view splits into multiple distinct surfaces.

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

**Observation:** SHB introduced `fleet::Tier` (`#[derive(Ord)] enum Tier { Ferry, … }`) and `world.rs` now ranks via it, removing that duplication. **Remaining**: `LogisticsError`/`EligibilityBlocker` still carry tier as `String`, and `line.rs::required_tier` still returns a `&str` from a local `TIERS` slice — bridged to `Tier` in the `tick_world` aggregator. The owner has decided that `Tier` belongs in `shared/domain/` (shared kernel), so logistics can reference it without a cross-context import (B13); it still sits in `fleet`.

---

## 2026-06-06 — DEBT-001 — npm audit skips devDependency advisories

**Found by:** reviewer-infra (branch `ci/adapt-gold-ci` @ `70f3baa`)

**Where:** .github/workflows/security-audit.yml:39

**Severity:** 🔵

**Observation:** The `npm audit` job runs with `--omit=dev`, so advisories against build/test tooling (devDependencies) produce no CI signal — only production-bundle dependencies are scanned.

---
