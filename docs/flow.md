# Flow

What the way of working owes the two people who work this way — the owner and the agent.
`todo.md` says what the game owes its player, `techdebt.md` what the code owes itself;
this file says what to change in how work moves: the checks, the reviewers, the waits,
the owner's part. It also holds the todo and debt entries that are about the flow; each
keeps the id it was filed under.

An entry says what was observed (with its figure), what is proposed or the verdict to
keep things as they are, what it costs and what it protects. Quality comes first; a
change that buys speed says what it risks. Where nothing needs changing, "keep" is the
verdict. Ids are `FLOW-NNN`, permanent, never reused (next free: FLOW-017). An entry is
removed once it is settled. This is a small game project: a proposal that adds harness
has to pay for itself here, not in a larger sibling.

---

## Measured — the 0.3.0 batch (2026-10-03 → 2026-10-04)

One session: the kit removed, the queue workflow set up, seven queue entries, the
dependency update, the release sweep, the release.

| What                                         | Figure                                                                                                    |
| -------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Pull requests landed (one closed and redone) | 20 (gh#8–gh#28), about 10 500 lines added                                                                 |
| Time from opening a pull request to merging  | median 9 min; three over 30 min (gh#8, gh#9 waiting on the owner; gh#25 on four review rounds)            |
| CI                                           | 47 `Quality` runs, none failed; `codecov/patch` failed twice on gh#22                                     |
| A CI round                                   | backend about 8 min, frontend about 1 min                                                                 |
| Extra CI rounds                              | 5: 2 for the coverage gate (gh#22), 1 for the redone gh#23, 2 for fixups after a late review              |
| Local reviewer runs                          | 83 — spec-reviewer 19, arch 14, frontend 13, backend 11, contract 10, infra 7, spec-checker 6, security 3 |
| Real defects reviewers found before merge    | at least 14 (list under FLOW-002)                                                                         |
| Questions put to the owner                   | 9 calls, all answered in the session; 3 screenshot validations, 1 wording, 1 `[DECISION]`                 |

Reading: the reviewers paid for themselves on every entry with code. The time went to
review rounds on specs written after the code, and to waiting on the backend job.

## Used and not used — the 0.3.0 batch

Counted from the session's transcript: what the agent invoked itself. Hooks and CI ran
their share on every commit and push; that is not counted.

| What            | Used (times)                                                                                                                             | Not used                                                                                                                       |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Skills, invoked | none                                                                                                                                     | all twelve; `/whats-next`, `/design-proposal`, `/visual-proof`, `/dep-audit` were followed by hand, the other eight not at all |
| Agents          | the eight above                                                                                                                          | `adr-reviewer`, `reviewer-e2e`                                                                                                 |
| Recipes         | `merge` 42, `check-full` 40, `generate-types` 27, `arch-check` 27, `whats-next` 23, `test-scripts` 7, `check` 4, `release` 1 (the owner) | `dev`, `format`, `coverage`, `coverage-fe`, `coverage-be`, `clean-branches`, `stat`                                            |
| Native commands | `npx prettier` 67, `cargo fmt` 61, `cargo test` 50, `npx biome` 48, `npx tsc` 41, `npx vitest` 40, `cargo clippy` 30                     | —                                                                                                                              |
| Scripts, direct | `visual-proof-capture.mjs` 20, `arch-check.py` 8, `whats-next.py` 2                                                                      | `list-fresh-reviews.sh` (nothing calls it); `branch.sh`, `report-path.sh`, `review-path.sh` are called by the reviewer agents  |

---

## FLOW-001 — The skills are not invoked; the agents are

- Kind: quality + speed
- Observed: no skill was invoked in the batch. Four were followed by hand from their
  text (`whats-next`, `design-proposal`, `visual-proof`, `dep-audit`). `/review-triage`
  is what every reviewer report ends on ("run /review-triage before applying"); it was
  never run — findings were graded straight into the pull request's table, which is what
  `docs/workflow.md` § 7 asks for. `techdebt`, `spec-writer`, `contract`, `adr-writer`,
  `prune`, `setup-e2e`, `session-reflect` did nothing.
- Proposal: keep the four that describe a procedure with a script or a tool behind it.
  Remove `review-triage` (and the sentence in the reviewer agents that sends to it),
  `techdebt` (the entry format is in `docs/workflow.md` § 2), `adr-writer` with
  `adr-reviewer` (there is no `docs/adr/`), `setup-e2e` with `reviewer-e2e` and
  `docs/e2e-rules.md` (no E2E suite exists or is queued), `prune`. Keep `spec-writer`
  and `contract` only if FLOW-002 is taken; `session-reflect` is replaced by this file.
- Costs: one housekeeping pull request. Protects: `CLAUDE.md` listing only what is
  used, and reviewers that do not point at a step nobody takes.

## FLOW-002 — A spec written after the code costs three review rounds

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

## FLOW-003 — The preview harness is rewritten for every visible change

- Kind: speed + quality
- Observed: `preview.html` and `src/__preview__/main.tsx` — about 90 lines of fixtures
  and IPC mocks — were written by hand eight times and deleted each time, as the
  skills ask; the capture script ran 20 times. Each wire-shape change (positions,
  activity, market, save slot) meant re-deriving the fixture from memory. The fixture
  once showed a passenger ship carrying cargo: nothing checks it against the types
  until it runs.
- Proposal: commit the harness — `preview.html` and `src/__preview__/` with one typed
  fixture per state, excluded from the production build — and add `just visual-proof
[states]`, which starts Vite, captures and stops it. A design proposal then adds a
  state or an overlay to a file that already type-checks.
- Costs: one small pull request; a fixture to keep in step with the wire types, which
  `tsc` will enforce. Protects: the rewrite, and proofs that drift from the real types.

## FLOW-004 — "Always use `just`" is not what the inner loop does

- Kind: quality (a rule that is not followed)
- Observed: `CLAUDE.md` rule 3 forbids the native command when a recipe exists. In the
  batch `just check-full` ran 40 times — the gate before every commit — while
  `cargo test`, `cargo fmt`, `npx vitest`, `npx tsc`, `npx biome` and `npx prettier`
  ran about 340 times: one module's tests, one file's formatting, a type check between
  two edits. No recipe does those; `check-full` takes one to ten minutes.
- Proposal: say what is true. The rule becomes: a gate (before a commit, a push, a
  merge, a release) is always a recipe; the inner loop may call the tool directly.
  Add `just test-rust [filter]` and `just test-fe [path]` so the common cases have a
  name, and drop the unused `stat` and `clean-branches`.
- Costs: nothing. Protects: a rule the agent can follow literally.

## FLOW-005 — The patch-coverage gate found what the coverage rule exempts

- Kind: quality
- Observed: gh#22 changed four lines of Tauri command wrappers; `codecov/patch` refused
  it at 25 %, then at 70 %, against a target of 82 %: two extra CI rounds. The
  wrappers are "pass-through", which the owner's coverage rule exempts — and there is
  no `codecov.yml`, so the gate knows no exemption. The way out was better than an
  exemption: `tauri::test::mock_app()` hands a command its `State`, so the wrappers
  got real tests, and every command added since was tested the same way.
- Verdict: **keep the gate as it is.** One line in `docs/backend-rules.md`: a command is
  tested through `tauri::test::mock_app()`; a wrapper is not exempt.

## FLOW-006 — A branch stacked on an open pull request cannot be updated

- Kind: speed
- Observed: DEBT-005 was pushed while stacked on DEBT-002's branch. DEBT-002 then
  needed fixups; `just merge` squashed them, the base changed, and the stacked branch
  could only follow with a force-push, which is forbidden. gh#23 was closed and redone
  as gh#24: one CI round lost.
- Proposal: one line in `docs/workflow.md` § 3 — the next entry may be built on an
  unmerged branch locally, but is pushed only once its base has merged.
- Costs: nothing. Protects: a round, and a closed pull request in the history.

## FLOW-007 — A pull request with a fixup shows as "Closed", not "Merged"

- Kind: quality (the record)
- Observed: `just merge` folds `fixup!` commits and fast-forwards `main`, so the commit
  that lands is not the one GitHub saw. gh#20, gh#21 and gh#22 show "Closed" although
  their work is on `main`; only pull requests without a fixup show "Merged".
- Proposal: after the autosquash, `merge.py` comments on the pull request with the
  commit it landed as, so the record says where the work went. (Pushing the squashed
  branch first would need the force-push the rules forbid.)
- Costs: a few lines in `merge.py` and its tests. Protects: the pull request list as a
  truthful history.

## FLOW-008 — Entries with rules overshoot the size target

- Kind: quality
- Observed: the target is 1 000 lines of churn. TODO-001 landed at 2 217 lines and
  TODO-002 at 1 671; roughly half of each was tests, spec and contract, which the
  workflow requires in the same pull request. Neither could be split into halves that
  stand alone. The owner was told and agreed for TODO-001.
- Proposal: count the target on code that is neither test nor document, and keep
  1 000. An entry over it is still split or flagged.
- Costs: nothing. Protects: a target that means something for a full-stack entry.

## FLOW-009 — The release ships on tests and still images

- Kind: quality
- Observed: nobody ran the game during the batch. Ships gliding, a save and a load, a
  freighter delivering: each is proven by unit tests, a mocked canvas and screenshots
  of a mocked view. The agent may not start `just dev`; there is no E2E suite and none
  is wanted yet for a game at this stage.
- Proposal: a five-line smoke list in `docs/workflow.md`, run by the owner before
  `just release` — start, pick a speed and watch a ship move, build a freighter and
  see a delivery, save, quit, load. The agent prints it with the release ping.
- Costs: five minutes of the owner's per release. Protects: a release that starts.

## FLOW-010 — The release path has no guard of its own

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

## FLOW-011 — Action pins drift and the weekly audit gates nothing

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

## FLOW-012 — A goal the agent cannot finish loops

- Kind: speed
- Observed: the owner set the session goal "finish v3 batch". Its last step, the
  release, is the owner's by rule, so the stop hook sent the agent back eight times with
  nothing it was allowed to do.
- Proposal: nothing to build. A goal for a batch is worded to end at "ready to
  release"; the agent then stops on the release ping.

## FLOW-013 — Bulk edits break on text a formatter has rewrapped

- Kind: speed
- Observed: the agent applies a round of review fixes as one script of exact-text
  replacements. About eight times in the batch a replacement no longer matched because
  `cargo fmt`, Biome or Prettier had rewrapped the line since it was last read, and the
  script stopped part-way — once silently leaving later edits unapplied.
- Verdict: **keep the practice, with its two safeguards as now**: every replacement
  asserts it matched exactly once, and text is re-read after a formatter has run.

## FLOW-014 — A reviewer run is lost to the usage limit

- Kind: speed
- Observed: one `spec-checker` run ended on the session's usage limit and was started
  again. Nothing else was lost.
- Verdict: **keep.** Once in 83 runs.

## FLOW-015 — The queue script does not read this file

- Kind: speed
- Observed: `scripts/whats-next.py` lists todo and debt entries; a `FLOW-NNN` reference
  in `## Next` would be reported as unknown.
- Proposal: teach the script the third file when the first flow entry is queued, not
  before.

## FLOW-016 — The setup here is narrower than the sibling's, and some lines read differently

- Kind: quality
- Observed: on 2026-10-11 `docs/agentic-setup.md` and `scripts/rule-homes.py` were
  ported from the PatientManager repository, whose generic section is the reference.
  - No counterpart here — skills: `run-queue`, `next-todo`, `flow-audit`. Agent prompt:
    the shared `review-protocol.md`. Scripts (13): `next-todo.sh`, `changed-scope.sh`,
    `scoped-checks.sh`, `harness.sh`, `coverage-gate.py`, `privacy-check.py`,
    `review-lanes.sh`, `review-stop-reason.py`, `watch-pr.py`, `release-notes.py`,
    `flow-audit.py`, `usage_log.py`, `usage-log.sh`. Documents: `docs/README.md` (the
    map), `docs/lessons.md`, `.claude/rules/`, `.claude/settings.json`,
    `coverage-gates.json`.
  - A line that reads differently: `pre-push` runs the full suite here and the fast
    checks there; `whats-next.py` neither closes an entry nor gives the next id;
    `rule-homes.py` has no doc map and no one-file-per-entry rule to check; the queue is
    a section of `docs/todo.md` the agent writes on the owner's yes, where the sibling
    has a file only the owner writes; `ARCHITECTURE.md` holds the locked decisions,
    where the sibling keeps them in ADRs; `pre-commit` and `commit-msg` have no
    private-data check (nothing here is private).
  - Here only — skills: `review-triage`, `techdebt`, `prune`, `session-reflect`,
    `setup-e2e` (FLOW-001 proposes removing them); scripts: `list-fresh-reviews.sh`,
    `report-path.sh`.
- Proposal: nothing as a block. Each piece is ported as its own entry when the owner
  judges it pays for itself here, and its line then joins the generic section; a line
  that reads differently is either brought to the generic wording or kept as it is by
  decision.
- Costs: one entry per piece. Protects: two setups whose shared names mean the same
  thing, and the hour of rediscovery each time they are compared.

---

## Moved here from the tech debt

Entries that are about how work moves, not about the game. Each keeps the id it was
filed under and is queued by it. DEBT-001 (the weekly audit skipped dev dependencies)
was settled by gh#28 and is gone; DEBT-033 repeated DEBT-011 and was dropped.

## 2026-10-04 — DEBT-024 — a docs-only pull request waits on the whole pipeline

**Found by:** manual (branch `docs/queue-2026-10-04`, gh#12)

**Where:** `.github/workflows/quality.yml` (jobs `frontend`, `backend`), `.githooks/pre-push`

**Severity:** 🔵

**Observation:** A pull request that changes only Markdown still runs the frontend and backend jobs — about eight minutes for the backend build, tests and coverage — and the pre-push hook runs the full local suite twice more (once for the branch, once when `just merge` pushes `main`). Nothing in a docs-only diff can change their result, so each queue or closure edit costs roughly a quarter of an hour of waiting before it can merge.
