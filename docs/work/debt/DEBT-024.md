# 2026-10-04 — DEBT-024 — a docs-only pull request waits on the whole pipeline

**Found by:** manual (branch `docs/queue-2026-10-04`, gh#12)

**Where:** `.github/workflows/quality.yml` (jobs `frontend`, `backend`), `.githooks/pre-push`

**Severity:** 🔵

**Observation:** A pull request that changes only Markdown still runs the frontend and backend jobs — about eight minutes for the backend build, tests and coverage — and the pre-push hook runs the full local suite twice more (once for the branch, once when `just merge` pushes `main`). Nothing in a docs-only diff can change their result, so each queue or closure edit costs roughly a quarter of an hour of waiting before it can merge.
