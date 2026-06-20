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

## 2026-06-07 — tick_world read commands still use Result<\_, String>

- Found by: reviewer-backend, reviewer-arch
- Where: src-tauri/src/use_cases/tick_world/api.rs (`get_world_snapshot`, `advance_tick`) + world.rs (`snapshot_for_ship` returns anyhow::Result)
- Context: branch `feat/ship-lines` @ `0ca24be`
- Severity: 🟡
- Observation: `get_world_snapshot` and `advance_tick` predate the typed-error work and still return `Result<WorldSnapshot, String>`, collapsing failures into an opaque string the FE cannot narrow on a `code`. Now that `TickWorldError` exists (built for assign/unassign), these two and the underlying `snapshot_for_ship` (anyhow) could migrate to the same composite for a uniform typed wire surface.

## 2026-06-07 — capability tier is a stringly-typed rank with a duplicated ladder

- Found by: reviewer-backend, reviewer-arch
- Where: src-tauri/src/use_cases/tick_world/world.rs (`TIERS` + `tier_rank`) and context/logistics/domain/line.rs (`required_tier`'s local `TIERS`)
- Context: branch `feat/ship-lines` @ `0ca24be`
- Severity: 🟡
- Observation: Capability tier is a `&str` ranked against a `TIERS` slice now defined twice (world.rs and line.rs), and several `tier_rank(...).expect("validated at boot")` calls rely on a load-time invariant. A `Tier` value object (`#[derive(PartialOrd, Ord)] enum Tier { Ferry, Lunar, … }`) in one shared location would remove the duplication and the runtime `expect`s.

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
