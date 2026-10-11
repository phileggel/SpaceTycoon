# FLOW-006 — A branch stacked on an open pull request cannot be updated

- Kind: speed
- Observed: DEBT-005 was pushed while stacked on DEBT-002's branch. DEBT-002 then
  needed fixups; `just merge` squashed them, the base changed, and the stacked branch
  could only follow with a force-push, which is forbidden. gh#23 was closed and redone
  as gh#24: one CI round lost.
- Proposal: one line in `docs/workflow.md` § 3 — the next entry may be built on an
  unmerged branch locally, but is pushed only once its base has merged.
- Costs: nothing. Protects: a round, and a closed pull request in the history.
