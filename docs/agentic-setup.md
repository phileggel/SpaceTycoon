# The agentic setup

What each piece of the setup is for, in one line, and what it must never do. The
content of a piece differs from one repository to another; its responsibility does not.
This document is complete on its own: no command reads a second repository.

`scripts/rule-homes.py` fails when a script, a skill, an agent prompt or a git hook
exists without a line here, or when a line names a path that is gone. The audit written
after a release (`docs/work/audits.md`) reads each generic piece against its line. A piece is a
list item opened by its path.

## Generic

Written to read the same in every repository that works this way.

### Documents

- `CLAUDE.md` — the index the agent reads every turn: authority, forbidden actions,
  pointers. Never: states a rule that has a home elsewhere.
- `docs/workflow.md` — how work moves from an entry to the main branch, and who decides
  what. Never: says how code is written.
- `docs/commit-rules.md` — the commit format and what each type means. Never: restated
  in a hook's message beyond the line that failed.
- `docs/codex/` — what the domain words and concepts mean. Never: a business rule,
  which a spec holds.
- `docs/work/queue.md` — the batch, in the order the owner validated. Never: edited by
  a pull request that ships an entry.
- `docs/work/audits.md` — the measured section of each batch. Never: a figure nothing
  counted.
- `ARCHITECTURE.md` — where code lives, and the locked decisions with their reasons.
  Never: a rule on how code is written, which a rules document holds.
- `justfile` — the one entry point to every command. Never: holds logic a script
  should own and test.
- `arch-allowlist.json` — the frozen architecture debt. Never: raised.

### Skills

- `.claude/skills/plan-queue/` — shows the state of the entries and proposes the next
  queue. Never: queues anything the owner has not validated.
- `.claude/skills/design-proposal/` — renders the target state before anything a user
  sees changes. Never: builds what it shows.
- `.claude/skills/visual-proof/` — captures the states a change shows in, from the
  committed preview. Never: stands in for the design proposal.
- `.claude/skills/spec-writer/` — interviews the owner and writes a feature's business
  rules. Never: documents existing code, nor invents a rule.
- `.claude/skills/contract/` — derives the record of a domain's commands from a
  validated spec. Never: overwrites a command it was not asked to change.
- `.claude/skills/adr-writer/` — records a technical choice that is costly to reverse.
  Never: a functional decision, nor a tentative one.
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
- `.claude/agents/adr-reviewer.md` — checks an ADR's structure, gate and status.
  Never: writes one.

### Scripts

- `scripts/work-queue.py` — classifies the entries, the queue and the open pull
  requests; files and closes an entry. Never: ranks or recommends.
- `scripts/branch.sh` — where the branch left the main branch, and its diff, log and
  files. Never: changes the tree.
- `scripts/check.py` — the quality checks of each layer, fast or full. Never: fixes
  what it reports unless asked to format.
- `scripts/arch-check.py` — enforces the architecture rules a machine can check.
  Never: lets the allowlist grow.
- `scripts/rule-homes.py` — one home per rule, one file per entry, one line here per
  piece. Never: judges what a document says.
- `scripts/docs-only.py` — says whether a range of commits changes Markdown only, for
  the push hook and CI. Never: calls a range it cannot read docs-only.
- `scripts/review-path.sh` — where a reviewer writes its report. Never: writes it.
- `scripts/merge.py` — rebases a branch whose checks are all green, merges it and
  deletes it; a pull request whose fixups it folded gets a comment naming the landed
  commit. Never: merges on a red or missing check, nor force-pushes.
- `scripts/release.py` — computes the version, writes the changelog, tags and pushes,
  for the owner, from a clean main level with origin. Never: run by the agent.

### Git hooks

- `.githooks/pre-commit` — refuses a commit on the main branch, then runs the fast
  checks. Never: tests.
- `.githooks/commit-msg` — refuses a title outside the commit format or an attribution
  line. Never: rewrites the message.
- `.githooks/pre-push` — the full checks of the tree being pushed: tests, build, lint;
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
- `.claude/skills/techdebt/` — writes one debt entry in the format, with the next free
  id. Never: saves it itself.
- `.claude/skills/prune/` — reports code that could be removed or simplified, from a
  coverage report. Never: edits code, nor touches the architecture.
- `.claude/skills/session-reflect/` — proposes what a session earned or contradicted in
  `CLAUDE.md`. Never: applies a proposal the owner has not confirmed.
- `.claude/skills/setup-e2e/` — installs the WebDriver test infrastructure, once.
  Never: writes a test.
- `scripts/list-fresh-reviews.sh` — lists the reviewer reports newer than the last
  commit, for `/review-triage`. Never: reads them.
- `scripts/report-path.sh` — where a skill writes its one-shot report. Never: writes
  it.
- `scripts/visual-proof-capture.mjs` — starts Vite, captures the committed preview
  state by state and stops Vite (`just visual-proof`). Never: captures the real backend.
