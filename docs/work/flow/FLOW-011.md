# FLOW-011 — Action pins drift and the weekly audit gates nothing

- Kind: quality
- Observed: two action pins carried the wrong version label and a third lagged its
  siblings (fixed in gh#28, each checked with `git ls-remote --tags`). The weekly
  security audit skipped dev dependencies until gh#28 — which is where all 13 npm
  advisories of this batch were — and, being scheduled, blocks nothing: a red run is an
  email.
- Verdict: **keep the audit as a notice**; the gate is `/dep-audit` before a release,
  which found everything. Proposal for the pins: Dependabot for `github-actions` only,
  monthly.
- Costs: a config file and a pull request a month to merge. Protects: pins whose label
  can be trusted.
- Owner, 2026-12-05: the weekly audit is the shared one of phileggel/tauri-ci, which
  leaves dev dependencies out (`--omit=dev`), undoing gh#28's part; `/dep-audit` before
  a release still audits them. Its action pins are tauri-ci's, kept by its Dependabot.
