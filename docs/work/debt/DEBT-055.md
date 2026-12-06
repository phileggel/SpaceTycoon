# 2026-12-06 — DEBT-055 — `just merge` counts a run that a newer run superseded

**Found by:** main agent (branch `ci/shared-security-audit`, gh#52)

**Where:** `scripts/merge.py` (`refuse_unless_green`), `.github/workflows/quality.yml` (`concurrency`, `pull_request` types)

**Severity:** 🔵

**Observation:** Editing a pull request's body fires Quality again (`edited`); the concurrency group cancels the run already going on the same commit, and the newer one goes green. `statusCheckRollup` keeps both, so the guard refuses on the cancelled checks until a new commit is pushed. A cancelled check whose name passed in a later run of the same commit is no failure: the guard could keep the latest check per name, or Quality could leave out `edited`, which only `pr-checks` needs if a title change is to be rechecked.

**User value:** none directly — `just merge` refuses only on a real failure.

**Done when:** a check run cancelled and then green under the same name in a later run of the same commit no longer blocks the merge, while a cancelled check with no later green run still does; both are tested in `scripts/tests/`.
