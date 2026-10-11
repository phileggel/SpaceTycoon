# 2026-10-11 — DEBT-050 — the end-to-end files are not type-checked

**Found by:** manual (branch `test/flow-009-real-app-run`)

**Where:** `tsconfig.json` (`include`), `e2e/session.test.ts`, `wdio.conf.ts`

**Severity:** 🔵

**Observation:** `tsc --noEmit` reads `src/` only, so the scenario and the WebdriverIO configuration are linted and formatted but never type-checked: a misspelt command fails when the suite runs, not before. Adding them to the include fails as it stands — the `browser`, `$` and `expect` of `@wdio/globals` need the WebdriverIO type packages named in a configuration of their own (`types`), apart from the app's.
