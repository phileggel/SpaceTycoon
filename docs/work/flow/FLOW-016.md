# FLOW-016 — The setup here is narrower than the sibling's, and some lines read differently

- Kind: quality
- Observed: on 2026-10-11 `docs/agentic-setup.md`, `scripts/rule-homes.py`, the
  one-file-per-entry layout and `just queue` were ported from the PatientManager
  repository, whose generic section is the reference.
  - No counterpart here — skills: `run-queue`, `run-entry`, `flow-audit`, `file-entry`.
    Agent prompt: the shared `review-protocol.md`. Scripts (13): `run-entry.sh`,
    `changed-scope.sh`, `scoped-checks.sh`, `harness.sh`, `coverage-gate.py`,
    `privacy-check.py`, `review-lanes.sh`, `review-stop-reason.py`, `watch-pr.py`,
    `release-notes.py`, `flow-audit.py`, `usage_log.py`, `usage-log.sh`. Documents:
    `docs/README.md` (the map), `docs/lessons.md`, `.claude/rules/`,
    `.claude/settings.json`, `coverage-gates.json`.
  - A line that reads differently: `pre-push` runs the full suite here and the fast
    checks there; the planning skill is `whats-next` here and `plan-queue` there;
    `work-queue.py` reads no entry size, no GitHub issue and no Dependabot pull request,
    and a flow entry needs no decision line to be workable; `rule-homes.py` has no doc
    map to check; `ARCHITECTURE.md` holds the locked decisions, where the sibling keeps
    them in ADRs; `pre-commit` and `commit-msg` have no private-data check (nothing here
    is private).
  - Here only — skills: `review-triage`, `techdebt`, `prune`, `session-reflect`,
    `setup-e2e` (FLOW-001 proposes removing them); scripts: `list-fresh-reviews.sh`,
    `report-path.sh`.
- Proposal: nothing as a block. Each piece is ported as its own entry when the owner
  judges it pays for itself here, and its line then joins the generic section; a line
  that reads differently is either brought to the generic wording or kept as it is by
  decision.
- Costs: one entry per piece. Protects: two setups whose shared names mean the same
  thing, and the hour of rediscovery each time they are compared.
