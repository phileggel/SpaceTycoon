# Tech debt

Normalized observations (not commitments). Format owned by the kit's
`/techdebt` skill; `/whats-next` surfaces these as backlog candidates
labelled `docs/techdebt.md (DATE)`. Each entry describes _what's odd_,
not _what to do_.

---

## 2026-06-06 — npm audit skips devDependency advisories

- Found by: reviewer-infra
- Where: .github/workflows/security-audit.yml:39
- Context: branch `ci/adapt-gold-ci` @ `70f3baa`
- Severity: 🔵
- Observation: The `npm audit` job runs with `--omit=dev`, so advisories against build/test tooling (devDependencies) produce no CI signal — only production-bundle dependencies are scanned.

## 2026-06-06 — open production Svelte ReDoS advisory

- Found by: reviewer-infra
- Where: package.json (svelte ^5) / GHSA-9rmh-mm8f-r9h6
- Context: branch `ci/adapt-gold-ci` @ `70f3baa`
- Severity: 🟡
- Observation: `npm audit --omit=dev` reports a production advisory — a ReDoS in Svelte's `<svelte:element>` tag validation — meaning the resolved `svelte@5` is below the patched release. The new cron-only security-audit workflow will flag this on its first scheduled run.
- Resolved: 2026-06-20 — the React migration removed `svelte` from `package.json` entirely, eliminating the advisory.

## 2026-06-07 — the entire World lives behind one global RwLock

- Found by: manual (user)
- Where: src-tauri/src/use_cases/tick_world/api.rs (`TickWorldState { world: RwLock<World> }`)
- Context: branch `feat/ship-lines` @ `0ca24be`
- Severity: 🟡
- Observation: The whole game `World` (tick, credits, bodies, routes, ships, lines, unassign*pending) sits behind a single `RwLock`, registered as Tauri-managed state — a de-facto global singleton every command reaches through `State<'*, TickWorldState>`. The `RwLock`(reads shared, writes exclusive) models the access pattern better than a`Mutex`but does not remove the two underlying smells for the "real product": one coarse lock over all aggregates, and ambient global mutable state rather than explicitly-owned/threaded state.`std::sync`lock poisoning is the specific wart that still forces the`TickWorldError::UnknownError`path. ARCHITECTURE.md flags this as a placeholder pending the real-time scheduler; the eventual model is likely a tick-owning actor/loop that owns`World` and serves commands by message (removing the global, the coarse lock, and the poisoning at once).
- Resolved: 2026-06-28 (branch `feat/v0.2.0`, PR1) — `TickWorldState` now holds an `mpsc::Sender<WorldCommand>`; a single actor task (`use_cases/tick_world/actor.rs`) owns `World` and serves every command FIFO. No lock, no global mutable state, no poison path. `UnknownError` now means the actor channel is closed.

## 2026-06-07 — tick_world read commands still use Result<\_, String>

- Found by: reviewer-backend, reviewer-arch
- Where: src-tauri/src/use_cases/tick_world/api.rs (`get_world_snapshot`, `advance_tick`)
- Context: branch `feat/ship-lines` @ `0ca24be`; still open on `feat/v0.1.0` (SHB)
- Severity: 🟡
- Observation: `get_world_snapshot` and `advance_tick` predate the typed-error work and still return `Result<WorldSnapshot, String>`, collapsing failures into an opaque string the FE cannot narrow on a `code`. SHB made the underlying `World::snapshot` / `advance_tick` infallible, so the only remaining issue is the `String` actor-unavailable wrapper in these two commands — they could surface `TickWorldError::UnknownError` like the mutating commands for a uniform typed wire. PR2 of the actor work removes `advance_tick` (the tick moves into the backend) and is the natural point to type `get_world_snapshot`.

## 2026-06-07 — capability tier is a stringly-typed rank with a duplicated ladder

- Found by: reviewer-backend, reviewer-arch
- Where: context/logistics (`LogisticsError::TierTooLow`, `EligibilityBlocker::TierTooLow`) + context/logistics/domain/line.rs (`required_tier`'s local `TIERS`)
- Context: branch `feat/ship-lines` @ `0ca24be`; partially resolved on `feat/v0.1.0` (SHB)
- Severity: 🟡
- Observation: SHB introduced `fleet::Tier` (`#[derive(Ord)] enum Tier { Ferry, … }`) and `world.rs` now ranks via it, removing that duplication. **Remaining**: `LogisticsError`/`EligibilityBlocker` still carry tier as `String`, and `line.rs::required_tier` still returns a `&str` from a local `TIERS` slice — bridged to `Tier` in the `tick_world` aggregator. A `[DECISION]` is open on whether `Tier` is fleet-owned or belongs in `shared/domain/` (shared kernel) so logistics can reference it without a cross-context import (kit B13).

## 2026-06-07 — Line couples to cartography Route; stops/required_tier panic on missing routes

- Found by: reviewer-arch, reviewer-backend
- Where: src-tauri/src/context/logistics/domain/line.rs
- Context: branch `feat/ship-lines` @ `0ca24be`
- Severity: 🔵
- Observation: `logistics/domain/Line` takes `&[Route]` (cartography's public type) in `validate`/`stops`/`required_tier`, structurally coupling the two BCs at the domain layer; `stops`/`required_tier` carry an informal "call only after validate" precondition and panic otherwise. A `ValidatedLine<'a>` wrapper (holding resolved `&Route`s) returned by `validate`, and/or a purpose-built port type instead of cartography's `Route`, would remove both the panics and the coupling once cartography stabilises.

## 2026-06-07 — gateway flattens typed command errors to a string (F27)

- Found by: reviewer-frontend
- Where: src/infra/gateway/world.ts (`unwrap`)
- Context: branch `feat/ship-lines` @ `0ca24be`
- Severity: 🟡
- Observation: The gateway `unwrap` throws `new Error(error.code)` for the typed `TickWorldError`/`LogisticsError` union, discarding the structured `code` before it reaches the viewmodel — so `useMainState`'s `errorMessage` holds a raw code string (e.g. `"ShipNotAtLineStop"`) rendered verbatim in the error alert. Low-frequency in V0 because line eligibility pre-screens these errors and disables the assign button before they can fire. A presenter mapping `LogisticsError.code → i18n` (the F27 pipeline) is the post-V0 fix as the logistics command set grows. Related: the `shipStatus` presenter resolves via `t()` directly instead of returning an i18n key like the reworked `blockerReason` — same presenter-purity gap.

## 2026-06-07 — visual proof not captured for the Main UI (infra absent)

- Found by: manual (Phase 3)
- Where: src/features/main/Main.tsx / scripts/visual-proof-capture.mjs
- Context: branch `feat/ship-lines` @ `0ca24be`
- Severity: 🔵
- Observation: `/visual-proof` was skipped for this feature: Playwright is not installed and there is no per-component preview harness, so capturing screenshots of the idle / running / ineligible-with-reason states would require a one-time `/setup`-style bootstrap. The states are behaviour-verified by the 9 `Main.integration.test.tsx` integration tests in the interim. A future `/setup-visual-proof` would install Playwright + a preview harness and let the screenshot artifact be generated.

## 2026-06-27 — error surfaces use raw Tailwind red, not an M3 token

- Found by: reviewer-frontend
- Where: src/features/main/Main.tsx (error alert + scrap-confirm) + src/features/shipyard/BuilderPanel.tsx (error `<p>`)
- Context: branch `feat/v0.1.0` @ SHB-FE
- Severity: 🔵
- Observation: Error/destructive surfaces use raw `text-red-100` / `border-red-400/60` / `bg-red-950/40` rather than a shared M3 error token (e.g. a `text-error` alias). The pattern pre-dates this branch (the main error alert); the SHB builder + scrap-confirm follow it for consistency. Best fixed as one M3-token migration across all error surfaces, not per-component.

## 2026-06-27 — i18n keys use kebab-case, not the F-rules snake_case

- Found by: reviewer-frontend, reviewer-arch
- Where: src/infra/i18n/locales/en.json (whole file)
- Context: branch `feat/v0.1.0` @ SHB / tick-speed
- Severity: 🔵
- Observation: `docs/i18n-rules.md` prescribes snake_case for every key segment (`auth.login_form.submit_button`); the locale file is uniformly kebab-case for multi-word segments (`main.ship.idle-at`, `simulation.speed-label`, `builder.build-cost`). New SHB/ticker keys followed the established kebab pattern to keep the file internally consistent rather than introduce a mixed standard. A one-shot rename of the whole file to snake_case (keys + all `t("…")` call sites) is the gold fix.

## 2026-06-27 — `features/main/` sub-features are not in their own subfolders (F2)

- Found by: reviewer-arch
- Where: src/features/main/ (Main.tsx, useMainState.ts, useTicker.ts at the feature root)
- Context: branch `feat/v0.1.0` @ tick-speed
- Severity: 🔵
- Observation: F2 wants each sub-feature in its own snake_case subfolder (e.g. `features/main/game_view/`) with its component + hooks + tests colocated. `features/main/` keeps everything flat at the root. Harmless at current size; revisit if the main view splits into multiple distinct surfaces.

## 2026-06-27 — features lack an `index.ts` public surface (F1)

- Found by: reviewer-arch
- Where: src/features/main/ (and the `ledger`/`routes`/`space_view` stubs)
- Context: branch `feat/v0.1.0` @ SHB-FE
- Severity: 🔵
- Observation: F1 wants each feature to expose a controlled public surface via `index.ts`. `features/shipyard/` got one this branch (it is imported cross-feature by `main`), but `features/main/` and the stub features still reach in by file path. Also `infra/gateway/world.ts` is a single shared gateway rather than per-feature `gateway.ts` files — both hooks consume it correctly (no component imports `@/bindings`), so this is a layout-convention gap, not a leak. Add `index.ts` per feature when each is next touched.

## 2026-06-27 — backend `tracing` logs lack the `target: BACKEND` field

- Found by: reviewer-backend
- Where: src-tauri/src/use_cases/tick_world/api.rs (`actor_gone()`)
- Context: branch `feat/v0.1.0` @ SHB; updated `feat/v0.2.0` @ actor PR1
- Severity: 🔵
- Observation: kit B29/B30 want backend-specific logs tagged `target: BACKEND` against a named `BACKEND` constant in `shared::infrastructure::logger`. That constant does not exist yet. The actor refactor removed the per-command lock-poison logs; the single remaining production `tracing::error!` is in `actor_gone()` and still omits the target. Introducing the logger constant + tagging the call site is a single small infra sweep.

## 2026-06-27 — orchestrator/composite typed-error seams

- Found by: reviewer-arch, reviewer-backend
- Where: src-tauri/src/use_cases/tick_world/orchestrator.rs + context/fleet/application/error.rs
- Context: branch `feat/v0.1.0` @ SHB
- Severity: 🔵
- Observation: Two small seams in the use-case error model. (1) The `orchestrator` functions return BC-specific errors (`LogisticsError` / `FleetError`) rather than the `TickWorldError` composite; the conversion happens via `?` + `#[from]` at the api.rs boundary. Consistent, but means the aggregator leaks BC error types. (2) `FleetError::ShipNotFound` shares its wire `code` + shape (`{ code, ship_id }`) with `LogisticsError::ShipNotFound` — a deliberate, FE-transparent overlap (identical concept → identical message), kept because renaming has no user-facing benefit; revisit only if the two ever need to diverge.

## 2026-06-27 — fleet `BalanceConfig` holds non-fleet config

- Found by: reviewer-arch
- Where: src-tauri/src/context/fleet/domain/config.rs (`TimeConfig`, `EconomyConfig.starting_credits`)
- Context: branch `feat/v0.1.0` @ SHB
- Severity: 🔵
- Observation: `BalanceConfig` lives in `fleet/domain` (defensible — its `EngineSpec`/`PayloadSpec` reference `Tier`, so `shared/domain` ownership would invert the dependency). But two sub-fields read cross-cutting: `TimeConfig` (`tick_hours`, `turnaround_ticks` — scheduler concerns) and `EconomyConfig.starting_credits` (an economy seed). When a dedicated tick/economy config type is formalized, these could migrate to `shared/domain/`, leaving `BalanceConfig` holding only the catalogs.

## 2026-06-28 — no concurrency guard between auto-tick and user commands

- Found by: reviewer-frontend (original), manual (regression)
- Where: src/features/main/useMainState.ts (`run`)
- Context: branch `feat/v0.2.0`
- Severity: 🔵
- Observation: `run` has no re-entrancy guard, so an auto-tick can fire while a user command (assign/scrap/unassign) is in flight; whichever resolves last sets `world`. Benign today because every command returns the full authoritative `WorldSnapshot`, so any transient overwrite self-heals within one tick. A `useRef` guard was tried but **removed** — combined with React StrictMode's double-mount it dropped the initial load's refetch and stuck the UI on "Loading world..." (covered now by a StrictMode regression test in `Main.integration.test.tsx`). The correct fix, if a real race ever surfaces, is a per-request generation token / `AbortController` that ignores stale resolutions without blocking new calls.
- **Resolved 2026-06-28 (engine PR2):** the FE auto-tick is gone (the backend scheduler drives ticks) and mutations now return `void`; the `world-updated` event stream is the sole writer of `world` (besides the one-shot initial `refresh`). With a single authoritative writer, no two paths race to set `world`, so `guard` (formerly `run`) correctly keeps no re-entrancy guard.

## 2026-06-28 — startup data-load panics via `expect`

- Found by: reviewer-backend
- Where: src-tauri/src/shared/infrastructure/scheduler.rs (`load_tick_rates`) + src-tauri/src/lib.rs (`load_initial_world`)
- Context: branch `feat/v0.2.0` @ engine PR2
- Severity: 🔵
- Observation: both parse bundled `assets/data/*.json` (baked via `include_str!`) and `expect` on parse failure, panicking inside `setup()` before the event loop starts. `include_str!` guarantees the bytes exist + are UTF-8 at compile time but not valid JSON structure — that runs at startup. Practical risk is low: inline tests (`scheduler::tests`, `world` seed tests) parse the same files, so a malformed bundle fails CI before merge. Kept consistent with the established `load_initial_world().expect(...)` startup idiom. The clean fix is to thread `Result` out of both loaders and bubble through the `setup()` closure (which already returns `Result`); migrate both together so the startup path is uniform.

## 2026-06-28 — build view lacks a full focus trap

- Found by: reviewer-frontend
- Where: src/features/shipyard/BuildView.tsx (overlay) + BlockSlot.tsx (picker)
- Context: branch `feat/v0.2.0` @ build-view redesign
- Severity: 🔵
- Observation: the `role="dialog" aria-modal` overlay now focuses itself on open and closes on Escape (BlockSlot pickers too), but Tab is not trapped — a keyboard user can Tab into the paused standard view behind the `fixed inset-0` surface. Full WAI-ARIA modal behaviour (Tab/Shift-Tab boundary, focus restore to the FAB on close) is deferred; the cheap wins (focus-on-open, Escape-to-cancel) shipped. The block picker was also simplified from an incomplete `role="listbox"` to a plain disclosure (button + list) to avoid an ARIA role conflict; a real listbox with arrow-key nav lands with the a11y pass.

## 2026-06-28 — pixi.js inflates the main bundle (no code-split)

- Found by: reviewer-infra
- Where: package.json (pixi.js ^8) / vite build output
- Context: branch `feat/v0.2.0` @ space-view canvas
- Severity: 🔵
- Observation: adding `pixi.js` pushes the main Vite chunk to ~627 KB (gzip ~197 KB), over the 500 KB warning threshold. Pixi is legitimately large; the fix is to defer it — `React.lazy` + `Suspense` around `SpaceCanvas` (no vite config change) or a `manualChunks` `vendor-pixi` split. Low urgency for a desktop app where the canvas is the primary view; revisit when more views land. The npm-audit advisories surfaced at install (jsdom→undici, esbuild→vite→vitest) are dev-tooling only, not pixi, and already tracked (2026-06-06).
