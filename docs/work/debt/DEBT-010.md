# 2026-06-27 — DEBT-010 — features lack an `index.ts` public surface (F1)

**Found by:** reviewer-arch (branch `feat/v0.1.0` @ SHB-FE)

**Where:** src/features/main/ (and the `ledger`/`routes`/`space_view` stubs)

**Severity:** 🔵

**Observation:** F1 wants each feature to expose a controlled public surface via `index.ts`. `features/shipyard/` got one this branch (it is imported cross-feature by `main`), but `features/main/` and the stub features still reach in by file path. Also `infra/gateway/world.ts` is a single shared gateway rather than per-feature `gateway.ts` files — both hooks consume it correctly (no component imports `@/bindings`), so this is a layout-convention gap, not a leak. Add `index.ts` per feature when each is next touched.
