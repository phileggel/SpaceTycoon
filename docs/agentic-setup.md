# The agentic setup

What each piece of the setup is for, in one line, and what it must never do. The
content of a piece differs from one repository to another; its responsibility does not.
The batch planning, the backlog check, the flow audit and the guard hook are not listed:
they come from daneel's `flow` plugin, pinned in `.claude/settings.json`.

`scripts/rule-homes.py` fails when a script, a skill, an agent prompt or a git hook
exists without a line here, or when a line names a path that is gone. The audit written
after a batch (`/flow:flow-audit`) reads each generic piece against its line. A piece is a
list item opened by its path.

## Generic

Written to read the same in every repository that works this way.

### Documents

- `CLAUDE.md` — the index the agent reads every turn: authority, forbidden actions,
  pointers. Never: states a rule that has a home elsewhere.
- `docs/workflow.md` — how a batch moves from the board to a release, and who decides
  what. Never: says how one ticket is worked.
- `docs/loop.md` — how one ticket reaches the main branch: its steps, its reviews, its
  stop rules. Never: holds a rule of the layers' rules documents.
- `docs/commit-rules.md` — the commit format and what each type means. Never: restated
  in a hook's message beyond the line that failed.
- `docs/codex/` — what the domain words and concepts mean. Never: a business rule,
  which a spec holds.
- `.claude/daneel.json` — what daneel's plugin reads of this project: its board, its
  backlog's healthy size, its guides. Never: a rule.
- `ARCHITECTURE.md` — where code lives, and the locked decisions with their reasons.
  Never: a rule on how code is written, which a rules document holds.
- `justfile` — the one entry point to every command. Never: holds logic a script
  should own and test.
- `arch-allowlist.json` — the frozen architecture debt. Never: raised.

### Skills

- `.claude/skills/run-entry/` — runs one ticket through the loop to its merge. Never:
  restates the loop, nor takes a ticket nobody asked for.
- `.claude/skills/run-batch/` — runs the approved batch through `run-entry`, then ends
  it. Never: runs without the owner's launch, changes the batch, nor cuts a release.
- `.claude/skills/design-proposal/` — renders the target state before anything a user
  sees changes. Never: builds what it shows.
- `.claude/skills/visual-proof/` — captures the states a change shows in, from the
  committed preview. Never: stands in for the design proposal.
- `.claude/skills/spec-writer/` — interviews the owner and writes a feature's business
  rules. Never: documents existing code, nor invents a rule.
- `.claude/skills/contract/` — derives the record of a domain's commands from a
  validated spec. Never: overwrites a command it was not asked to change.
- `.claude/skills/dep-audit/` — checks the dependencies for outdated versions and known
  vulnerabilities before a release. Never: upgrades by itself.

### Agent prompts

- `.claude/agents/reviewer-infra.md` — reviews workflows, scripts, hooks, recipes,
  prompts and settings. Never: application code.
- `.claude/agents/reviewer-security.md` — reviews the surface an attacker reaches, on
  a change and across the whole code before a release. Never: code quality.
- `.claude/agents/spec-reviewer.md` — judges a spec before anything is built from it.
  Never: checks code against it.
- `.claude/agents/spec-checker.md` — checks that every rule of a spec is implemented
  and tested. Never: judges the spec itself.
- `.claude/agents/contract-reviewer.md` — checks a contract against its spec. Never:
  amends it.

### Scripts

- `scripts/branch.sh` — where the branch left the main branch, and its diff, log and
  files. Never: changes the tree.
- `scripts/check.py` — the quality checks of each layer, fast or full; both load the
  Godot scripts, so the first run fetches Godot. Never: fixes
  what it reports unless asked to format.
- `scripts/godot.py` — fetches Godot at its one version, opens the game, checks its
  scripts and runs its tests; exports the Linux package and starts it to its first
  screen. Never: runs a Godot it has not checked the checksum of.
- `scripts/arch-check.py` — enforces the architecture rules a machine can check.
  Never: lets the allowlist grow.
- `scripts/rule-homes.py` — one home per rule, one line here per
  piece. Never: judges what a document says.
- `scripts/docs-only.py` — says whether a range of commits changes Markdown only, for
  the push hook and CI. Never: calls a range it cannot read docs-only.
- `scripts/patch-coverage.py` — the changed lines of the branch no test reaches in
  full, and their share beside the project's. Never: runs the tests, nor trusts a stale report.
- `scripts/reviews-ran.py` — refuses a branch's first push while a reviewer its changes
  owe has no report made on it. Never: runs a reviewer, nor reads what one found.
- `scripts/review-path.sh` — where a reviewer writes its report. Never: writes it.
- `scripts/flow-pin.py` — moves the pin of daneel's plugins in `.claude/settings.json`
  to a tag their repository holds, installs them at it and prints what their changelogs
  ask since (`just flow-pin`). Never: changes another value of that file, nor commits.
- `scripts/merge.py` — rebases a branch whose checks are all green, merges it and
  deletes it; a pull request whose fixups it folded gets a comment naming the landed
  commit. Never: merges on a red or missing check, nor force-pushes.
- `scripts/release.py` — computes the version, writes the changelog, tags and pushes,
  from a clean main level with origin. Never: run without the owner's word.
- `scripts/publish_release.py` — the owner publishes the newest draft, its packages and
  its run checked, on a yes. Never: run by the agent, or without a terminal.

### Git hooks

- `.githooks/pre-commit` — refuses a commit on the main branch, then runs the fast
  checks. Never: tests.
- `.githooks/commit-msg` — refuses a title outside the commit format or an attribution
  line. Never: rewrites the message.
- `.githooks/pre-push` — the reviews of a branch's first push, then the full checks of the tree being pushed: tests, build, lint;
  the format checks when the push changes Markdown only. Never: skipped for a push that
  carries commits.
- `.githooks/pre-merge-commit` — refuses a merge commit, so history stays linear.
  Never: blocks a fast-forward.

## This project

The pieces only this repository has: the reviewers of its stack, the tools of its build.

- `.claude/agents/reviewer-backend.md` — the quality of Rust code against
  `backend-rules.md`. Never: layering, which is `reviewer-arch`'s.
- `.claude/agents/reviewer-frontend.md` — the quality and UX of TypeScript and React
  code against `frontend-rules.md`. Never: layering.
- `.claude/agents/reviewer-arch.md` — bounded contexts and the direction of data
  across both layers. Never: style.
- `.claude/agents/reviewer-e2e.md` — the WebDriver tests against `e2e-rules.md`.
  Never: runs when no E2E file changed.
- `.claude/skills/review-triage/` — grades every reviewer finding before one is
  applied. Never: applies a fix, nor waits for the owner.
- `scripts/list-fresh-reviews.sh` — lists the reviewer reports newer than the last
  commit, for `/review-triage`. Never: reads them.
- `scripts/report-path.sh` — where a skill writes its one-shot report. Never: writes
  it.
- `scripts/visual-proof-capture.mjs` — starts Vite, captures the committed preview
  state by state and stops Vite (`just visual-proof`). Never: captures the real backend.
