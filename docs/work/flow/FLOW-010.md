# FLOW-010 — The release path has no guard of its own

- Kind: quality
- Observed (release sweep, `reviewer-infra`): `release.py` does not check that the tree
  is clean nor that `main` equals `origin/main`; the release workflow builds the tag
  without running a test; `package-lock.json` keeps the old version; `just format` runs
  before the release commit and can leave files it does not add. v0.3.0 went through
  because `main` had just been checked.
- Proposal: `release.py` refuses a dirty tree or a `main` that differs from
  `origin/main`, and adds `package-lock.json`. The workflow stays as it is: the tag is
  only ever cut from a `main` that CI has passed.
- Costs: a dozen lines and their tests. Protects: a tag cut from the wrong state.
