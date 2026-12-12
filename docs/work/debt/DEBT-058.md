# 2026-12-12 — DEBT-058 — a cancelled run of the shared Quality workflow blocks just merge

**Found by:** reviewer-infra (branch `ci/shared-quality-v0-6-4`)

**Where:** `scripts/merge.py` (`_superseded`), `.github/workflows/quality.yml` (`types`), `phileggel/tauri-ci` `quality.yml` (the `quality` job)

**Severity:** 🟡

**Observation:** The summing job `quality / Quality` runs `if: always()`, so in a cancelled run it ends `failure`, not `cancelled` (run 47635618724). `just merge` never supersedes a failure, so editing a pull request's body while CI runs can leave it refusing that commit; rerunning the cancelled run should clear it. The `edited` trigger also starts the whole suite, the Windows build included, on each body edit.
