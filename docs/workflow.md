# Workflow — the owner sets the batch, the agent ships it

How work moves from an issue to a release. The method is daneel's `flow` plugin (its
`method.md`): who owns what, issues and the board, batches, the backlog ceiling, stop
rules, the flow audit. **It is not repeated here**: this document holds only what is this
project's own, and the differences § 1 lists win over the method. How one ticket reaches
`main` is [`loop.md`](loop.md).

Once a batch is approved, the owner launches it with `/run-batch`; the agent works it in
order without asking again, until it is empty or every remaining issue waits on the owner.

## 1. Where this project differs from the method

- **Force-push** — never, not even by the landing script on the task's own branch.
- **`.claude/settings.json`** — the agent changes it through a committed script, never
  by hand: `just flow-pin <tag>` moves the pin of daneel's plugins and installs them.
  The change still lands through a pull request.
- **What waits on the owner enters the proposal** — `/flow:plan-batch` takes the issues by
  priority, `needs-owner` and Inbox ones included, marks those with an open question, then
  asks only what is missing, one question at a time. An issue is queued once answered; a
  mock still to validate does not keep it out (`loop.md` § 2).
- **Design and rules** — settled issue by issue (`loop.md` § 1), not for the whole batch at its
  start.

## 2. Issues and the board

The board is [SpaceTycoon](https://github.com/users/phileggel/projects/8).

- **Filing** — `/flow:backlog`, then the issue from its form, as the method's § 2 says.
  No local skill does it.
- **Priority** — one label on every `bug`, `feature` and `task`, set when it is filed.
  `P1` an important bug (it spoils the game or loses progress), or what the owner puts
  first; `P2` any other feature or bug; `P3` a task where something can go wrong
  (security, data, robustness, decided tooling); `P4` refactoring, drift and cleanup. It
  decides what enters a batch, not the order inside it.
- **In progress** — GitHub does not set it: the agent does, when the issue's branch exists.
- **The end of a batch** — `/run-batch` runs it: the `batch/<date>` tag on `main`, the batch's
  `batch-audit` issue, `/flow:flow-audit`, then the closing brief.
- **Old ids** — an issue that opens with "Migrated from `DEBT-NNN`" was a file until
  2026-12-20. A `TODO-NNN`, `DEBT-NNN` or `FLOW-NNN` still cited in the code names work
  that shipped before that day; git history holds its text.

## 3. The checks

Deliberately light: this is an early game. A check is added when a failure has shown the
need for it, not before.

- **Git hooks** — `commit-msg` (conventional title), `pre-commit` (lint and format),
  `pre-push` (the reviews of a branch's first push have run, then the full suite: tests,
  build, lint, types).
- **CI on every pull request** (`.github/workflows/quality.yml`) — commit hygiene, then
  the shared Quality workflow of `phileggel/tauri-ci` (frontend, backend with coverage,
  E2E, the Linux build), which runs the justfile's `ci-*` recipes. A pull request that
  changes a lockfile runs the dependency audit too. Scripts only: no agent runs in CI.
- **The game is played, not only tested in parts** — `src-tauri/tests/game_session.rs`
  plays a whole session against the real backend on a fast-forwarded clock, and
  `just e2e` (`e2e/`, `wdio.conf.ts`) launches the built game and drives its real window
  through WebDriver; both run in CI. `just e2e` needs a built game and a display, so
  it is not part of `check-full`: `just merge` waits for its CI job. The owner does not
  test: that the game runs is proven here.
- **A change that is Markdown only** (`scripts/docs-only.py`) runs lint, format and rule
  homes, in `pre-push` and on a pull request, and skips the tests, the build and the
  coverage: none of them reads a document. A push to `main` runs everything in CI.
- **Architecture rule A1** (`scripts/arch-check.py`, in the hooks and CI) — the interface
  gains no game decision; today's sites are frozen in `arch-allowlist.json` and may only
  shrink. The scripts' own unit tests (`just test-scripts`) run in CI.
- **Rule homes** (`scripts/rule-homes.py`, in the hooks and CI) — a rule id is
  defined in one document only, and every script, skill, agent prompt and git hook has
  its line in `docs/agentic-setup.md`.
- **`just merge`** — refuses unless the pull request is open and every check is green.
- **Release** (`.github/workflows/release.yml`) — a version tag calls the shared release of
  `phileggel/tauri-ci`: it refuses a commit off `main`, without a green
  `quality / Quality`, or whose version files disagree with the tag; then it builds the
  Linux AppImage and `.deb` and drafts the signed release. Another platform is a name
  added to `platforms` there and in `quality.yml`.
- **Dependency advisories** — `security-audit.yml`, on a schedule.
- **Action pins** — Dependabot (`.github/dependabot.yml`), monthly: one grouped pull
  request moves the pins, the `phileggel/tauri-ci` ones included. The scheduled audit
  runs on no pull request: when the pin of `security-audit.yml` moves, it is run on the
  branch (`gh workflow run security-audit.yml --ref <branch>`) before the merge.

## 4. The release

On the owner's word, the agent:

1. runs the sweep below, and waits for `main`'s head to be green;
   a known vulnerability in what ships stops the release;
2. runs `just release -y`: it computes the version from the merged titles, writes the
   changelog (`feat` → Added, `fix` → Fixed), tags and pushes;
3. once CI has built the draft, gives it the changelog's section as notes
   (`gh release edit vX.Y.Z --notes-file <file>`) and says it is ready.

The owner publishes it with `just publish-release`.

### Release sweep

Before a release, run the reviewer agents in `release-sweep` mode (the invoking prompt
contains `release-sweep`) alongside `/dep-audit`.
