# FLOW-008 — Entries with rules overshoot the size target

- Kind: quality
- Observed: the target is 1 000 lines of churn. TODO-001 landed at 2 217 lines and
  TODO-002 at 1 671; roughly half of each was tests, spec and contract, which the
  workflow requires in the same pull request. Neither could be split into halves that
  stand alone. The owner was told and agreed for TODO-001.
- Proposal: count the target on code that is neither test nor document, and keep
  1 000. An entry over it is still split or flagged.
- Costs: nothing. Protects: a target that means something for a full-stack entry.
