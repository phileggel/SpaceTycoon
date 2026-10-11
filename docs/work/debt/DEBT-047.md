# 2026-10-11 — DEBT-047 — a release refused part-way leaves its version files edited

**Found by:** reviewer-infra (branch `chore/flow-010-release-guard`)

**Where:** `scripts/release.py` (`_apply_changes`, `update_version_files`, `format_files`, `commit_and_tag`)

**Severity:** 🔵

**Observation:** The release writes the version files and the changelog, runs the formatters, then commits. When a step after the writes refuses — the formatters fail or change a file outside the release's own, `cargo metadata` fails, the commit fails — the script stops with those files edited and says which to restore by hand; nothing puts them back. Since FLOW-010 the next run then refuses the tree as not clean until the owner has run the `git checkout --` the message names. A release that restored what it wrote, or wrote only once every refusal is behind it, would leave nothing to undo.
