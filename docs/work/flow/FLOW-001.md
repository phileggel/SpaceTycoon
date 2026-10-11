# FLOW-001 — The skills are not invoked; the agents are

- Kind: quality + speed
- Observed: no skill was invoked in the batch. Four were followed by hand from their
  text (`plan-queue`, `design-proposal`, `visual-proof`, `dep-audit`). `/review-triage`
  is what every reviewer report ends on ("run /review-triage before applying"); it was
  never run — findings were graded straight into the pull request's table, which is what
  `docs/workflow.md` § 7 asks for. `techdebt`, `spec-writer`, `contract`, `adr-writer`,
  `prune`, `setup-e2e`, `session-reflect` did nothing.
- Proposal: keep the four that describe a procedure with a script or a tool behind it.
  Remove `review-triage` (and the sentence in the reviewer agents that sends to it),
  `techdebt` (the entry format is in `docs/workflow.md` § 2), `adr-writer` with
  `adr-reviewer` (there is no `docs/adr/`), `setup-e2e` with `reviewer-e2e` and
  `docs/e2e-rules.md` (no E2E suite exists or is queued), `prune`. Keep `spec-writer`
  and `contract` only if FLOW-002 is taken; `session-reflect` is replaced by the flow audit.
- Costs: one housekeeping pull request. Protects: `CLAUDE.md` listing only what is
  used, and reviewers that do not point at a step nobody takes.
- Decision (owner, 2026-10-11): remove `adr-writer` with `adr-reviewer`, `prune` and
  `session-reflect`. Keep `spec-writer`, `contract`, `review-triage` and `techdebt`, and
  — since FLOW-009 was queued the same day — `setup-e2e`, `reviewer-e2e` and
  `docs/e2e-rules.md`. Not queued in this batch.
