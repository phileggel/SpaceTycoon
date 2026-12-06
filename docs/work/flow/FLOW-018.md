# FLOW-018 — The patch-coverage gate is only known after a CI round

- Kind: speed
- Observed: gh#44 moved the backend's start-up wiring and failed `codecov/patch` at
  77.8 % against 84.2 %: one eight-minute CI round lost, then three local tarpaulin runs
  and a one-off script to learn which changed lines were not hit. `just check-full` and
  `just merge` know nothing of that figure before the push; `just coverage` writes the
  reports and compares nothing.
- Proposal: a `just patch-coverage` recipe — the changed lines of the branch against the
  two lcov reports, the lines not hit listed, the percentage beside the project's
  current one — run by the agent before the first push of an entry that touches code.
- Costs: one small script with its tests; a backend coverage run (`just coverage-be`) on
  backend entries. Protects: a CI round an entry, and coverage found by reading rather
  than by guessing.
