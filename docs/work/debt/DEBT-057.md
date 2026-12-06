# 2026-12-06 — DEBT-057 — a green pull request proves nothing of the release workflow

**Found by:** reviewer-infra (branch `ci/flow-011-dependabot`)

**Where:** `.github/workflows/release-windows.yml`, `.github/dependabot.yml`

**Severity:** 🔵

**Observation:** The release workflow runs on a version tag only, so no check of a pull request runs it. Dependabot now moves its action pins once a month and `just merge` merges any green pull request: a pin that breaks the Windows build is found at the next release, by the owner. A manual run against an existing tag would prove it, but it attaches its installer to a draft release; a build-only path the pull request can run (or the shared `release.yml` of tauri-ci, with its own sample release, once the project takes it) would not.
