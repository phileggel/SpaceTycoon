# FLOW-002 — A spec written after the code costs three review rounds

- Kind: speed
- Observed: `spec-reviewer` ran 19 times. DEBT-022, TODO-001 and TODO-002 each took
  three passes; TODO-005 two. The criticals were the same every time: a rule stating
  two behaviours, a frontend rule with no backend rule behind it, a rule in another
  spec left contradicted, a cross-reference to a renumbered rule. The rules were
  written once the code existed, by the agent that wrote the code.
- What the reviewers did catch that mattered (kept as the measure of their worth): a
  merge guard that accepted unpushed commits; `unassign_ship` deciding by its own
  match; the tick interval measured in the interface; a zero tick period that panics
  the scheduler; a use case importing another (B18); a save with no flush, no lock and
  no size cap; a tick landing on a just-loaded world; a save counter that could reuse
  a ship id; duplicate ids accepted on load; focus lost after confirming a load; a hold
  that one rule kept and another rejected; a hold check missing at game start; a
  freighter's hold not bounded by its capacity; tests that could not fail.
- Proposal: for an entry that needs rules, write them first — before the tests — with
  a five-line checklist in `docs/workflow.md` § 3: one behaviour per rule; a backend
  rule behind every figure a frontend rule shows; every rule in another spec that this
  one changes is amended in the same commit and listed; ids are final before code
  cites them; the entity table lists every persisted field. Run `spec-reviewer` once on
  that draft, then code. `spec-checker` stays where it is, at the end.
- Costs: the rules are drafted on less knowledge and one pass may still be needed after
  the code. Protects: about two review rounds an entry (a round is two to three minutes
  of reviewer and five to ten of rework), and code comments citing ids that then move.
