# 2026-10-11 — DEBT-042 — nothing checks that the app does not import the preview

**Found by:** reviewer-arch (branch `chore/flow-003-preview-harness`)

**Where:** `src/__preview__/`, `scripts/arch-check.py`

**Severity:** 🔵

**Observation:** The preview stays out of the production build only because nothing under `src/` imports `src/__preview__/` and `preview.html` is not a build entry. That holds by convention: an import from a feature would bundle the mocked backend and its fixtures into the game, and no check would say so. `arch-check.py` could refuse such an import in one rule.
