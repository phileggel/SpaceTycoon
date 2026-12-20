# Workflow — the owner sets the batch, the agent ships it

How work moves from an issue to a release. The method is daneel's `flow` plugin (its
`method.md`): who owns what, issues and the board, batches, the backlog ceiling, stop
rules, the flow audit. **It is not repeated here**: this document holds only what is this
project's own, and the differences § 1 lists win over the method.

## 1. Where this project differs from the method

- **Force-push** — never, not even by the landing script on the task's own branch.
- **What waits on the owner enters the proposal** — `/flow:plan-batch` takes the issues by
  priority, `needs-owner` and Inbox ones included, marks those with an open question, then
  asks only what is missing, one question at a time. An issue is queued once answered; a
  mock still to validate does not keep it out (§ 3).
- **Design and rules** — settled issue by issue (§ 3), not for the whole batch at its
  start.

## 2. Issues and the board

The board is [SpaceTycoon](https://github.com/users/phileggel/projects/8).

- **Filing** — `/flow:backlog`, then the issue from its form, as the method's § 2 says.
  No local skill does it.
- **Priority** — one label on every `bug`, `feature` and `task`, set when it is filed; a
  `flow` issue has none (the method says when it enters). `P1` an important bug (it
  spoils the game or loses progress), or what the owner puts first; `P2` any other
  feature or bug; `P3` a task where something can go wrong (security, data, robustness,
  decided tooling); `P4` refactoring, drift and cleanup. It decides what enters a batch,
  not the order inside it.
- **In progress** — GitHub does not set it: the agent does, when the issue's branch exists.
- **The end of a batch** — no script runs it here: the agent tags `batch/<date>` on `main`,
  pushes the tag, opens the batch's `batch-audit` issue, then runs `/flow:flow-audit`.
- **Old ids** — an issue that opens with "Migrated from `DEBT-NNN`" was a file until
  2026-12-20. A `TODO-NNN`, `DEBT-NNN` or `FLOW-NNN` still cited in the code names work
  that shipped before that day; git history holds its text.

## 3. The loop — one issue, one commit, one pull request

Once a batch is approved, the agent works it in order without asking again, until it is
empty or every remaining issue waits on the owner.

1. **Pick and brief.** The opening brief states Task, Scope, Design, Touching
   (`CLAUDE.md`).
2. **Screenshot first** (§ 4) for anything the player sees.
3. **Rules first, then acceptance.** An issue that needs business rules gets them
   before any test, in `docs/spec/<feature>.md` (`/spec-writer` for a new feature):
   - one behaviour per rule;
   - a backend rule behind every figure a frontend rule shows;
   - every rule of another spec that this one changes is amended in the same commit,
     and listed;
   - ids are final before code cites them;
   - the entity table lists every persisted field.

   `spec-reviewer` runs once on that draft. Then each Done-when clause becomes a
   failing test: Rust for logic, Vitest for rendering. Test names carry the spec rule
   or the issue's number. A new or changed command updates
   `docs/contracts/<domain>-contract.md` (`/contract`). Confirm red.

4. **Implement** to green, the right way (§ 6).
5. **Self-check:** `just check-full`; for a change to code, once it is committed and before
   the first push, `just coverage-fe` and/or `just coverage-be` (the sides it touches),
   then `just patch-coverage`: it lists the changed lines `codecov/patch` would refuse.
6. **Self-review:** the reviewer agents the diff needs (§ 7), run locally, again on the
   fixes until no 🔴 remains.
7. **Evidence:** `/visual-proof` for every changed component.
8. **One commit, one pull request.** The title is the outcome (`docs/commit-rules.md`).
   The body is under 20 lines: `Closes #123`, the task, each Done-when clause with the
   test that proves it, findings that changed something, issues filed, screenshots.
9. **Merge:** `just merge` once every check is green — it refuses otherwise. A fix after
   the first push is a `git commit --fixup <sha>`; `just merge` folds it, so the issue
   lands on `main` as one commit. The next issue may be built locally on a branch not yet
   merged; it is pushed only once that branch has merged.
10. **Closure**, in the same pull request: `ARCHITECTURE.md` if a module appeared; the
    spec if a rule changed; what is still owed filed as issues. After the merge, the
    issue is closed: when `just merge` folded or rebased the branch, GitHub does not see
    the pull request as merged and leaves its issue open, so the agent closes it:
    `gh issue close 123 --comment "Landed as <sha>"`. The closing brief says what
    changed for the player and what the project gained.

**Release** — on the owner's word, the agent:

1. runs the release sweep and `/dep-audit` (§ 7), and waits for `main`'s head to be green;
   a known vulnerability in what ships stops the release;
2. runs `just release -y`: it computes the version from the merged titles, writes the
   changelog (`feat` → Added, `fix` → Fixed), tags and pushes;
3. once CI has built the draft, gives it the changelog's section as notes
   (`gh release edit vX.Y.Z --notes-file <file>`) and says it is ready.

The owner publishes it with `just publish-release`.

## 4. Screenshot first

Before **any** change to what the player sees — a new screen, a moved or added control,
a changed layout or wording — the agent renders the target state with the real
components and tokens (`/design-proposal`): `screenshots/design/{id}-{scheme}-{state}.png` plus a
five-line note (what moves, is added, is removed, stays). The screenshots are shown in
chat; nothing is built until the owner says yes. The yes sets the issue's Design
to `validated`. On a no, what the owner wants becomes a question on the issue
(`needs-owner`) and the agent moves to the next ready one.

Once the work ships, the proposal images are deleted in the closure; the visual proofs
are the record.

## 5. The checks

Deliberately light: this is an early game. A check is added when a failure has shown the
need for it, not before.

- **Git hooks** — `commit-msg` (conventional title), `pre-commit` (lint and format),
  `pre-push` (the full suite: tests, build, lint, types).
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

## 6. The right way to code

- **Gold layouts** for new code (`docs/backend-rules.md` B0/B37–B43,
  `docs/frontend-rules.md` F1/F28); bit by bit for existing code (§ 9).
- **All game logic in Rust, a dumb interface** — the frontend renders and forwards
  intents; it decides and derives nothing (`docs/frontend-rules.md` F29, guarded by A1).
- **The domain stays pure** — no `tauri`, `tokio`, I/O, async or `serde_json` inside a
  `domain/` folder (`ARCHITECTURE.md` § Locked decisions).
- **Typed errors** on the wire (`docs/error-model.md`); Tauri commands are player
  intents, never CRUD.
- **Stable ids** on every interactive element; text from i18n.
- **Surgical:** touch the file set the task needs; boyscout inside it, never beyond.

## 7. Reviewers and the triage policy

Reviewers run **locally**, before the pull request, and again on the fixes until no 🔴
remains. The lanes follow the paths the branch touches:

| The branch touches                                                 | Run                                   |
| ------------------------------------------------------------------ | ------------------------------------- |
| any `.rs`                                                          | `reviewer-backend` + `reviewer-arch`  |
| `.ts` / `.tsx` under `src/`                                        | `reviewer-frontend` + `reviewer-arch` |
| `api.rs`, `capabilities/`, the command registry                    | `reviewer-security`                   |
| workflows, hooks, `scripts/`, `justfile`, manifests, agent prompts | `reviewer-infra`                      |
| `e2e/**/*.test.ts`                                                 | `reviewer-e2e`                        |
| documentation only                                                 | none                                  |

Also: `spec-reviewer` on the draft of the rules, before the code (§ 3);
`contract-reviewer` when a contract changes; `spec-checker` before
closing an issue that carries spec rules.

Every finding is graded with `/review-triage` and the outcome recorded in the pull
request body:

- **(a)** in scope → fix in the pull request.
- **(b)** bigger, or outside the file set → a `task` issue (§ 2, Filing), linked from the body.
- **(c) one-off** false positive → inline comment `<reviewer> FP: <reason> — see PR #NN`.
- **(c) pattern** → a "not a finding" rule in the reviewer's prompt, same pull request.
- **`[DECISION]`** → see Conventions below.

## 8. Stop rules

The method's § 4 holds them, with what `CLAUDE.md` core rule 1 forbids.

## 9. Gold for new code, bit by bit for existing

Two golds: the backend layout (`backend-rules.md` B0, B37–B43) and the frontend layout
(`frontend-rules.md` F1, F28). New code follows them. Existing code touched by a task is
made conformant in the same pull request only when all three hold:

- **Size** — at most about 50 lines of conformance changes.
- **Locality** — inside the files the task already touches.
- **Mechanical** — a rename, an import, a signature; any design judgement defers it.

Otherwise the touched code keeps its current standard; a mixed codebase is fine, a
half-migrated file is not. The deciding test is **two stories**: if a reader would see
the pull request as the task plus a migration, the migration is a `task` issue.

## 10. Size

One issue is one pull request of at most about 1000 lines of churn (insertions plus
deletions), tests and documents not counted. An issue that cannot fit is split into sub-issues before work starts — backend
and bindings first, then the frontend — each mergeable on its own; the split is the
owner's to validate, like any change to the batch. One that turns out
larger during the work stops on the question "larger than estimated: split?".

## Conventions

### Spec rule numbering (TRIGRAM-NNN)

Specs name business rules `TRIGRAM-NNN` (`LIN-010`, `ENG-020`). The trigram is unique
per feature and registered in [`spec-index.md`](spec-index.md); numbers are grouped by
topic (010 eligibility, 020 creation, 030 updates, 040 deletion, 050 extensions). A
number never changes; a removed rule leaves its number vacant.

### `[DECISION]` criticals

A reviewer critical tagged `[DECISION]` needs an architectural choice, not a mechanical
fix. It is never fixed unilaterally: it becomes a question on the issue, or goes
to the owner in chat, and the pull request stays open. Once the choice is made, record
it in `ARCHITECTURE.md` § Locked decisions before applying the fix.

### Reviewer reports — `.review/`

The `reviewer-*` agents save their full output to `.review/{slug}-{date}-{NN}.md` via
`bash scripts/review-path.sh {slug}`; `/review-triage` reads them to grade findings.
`.review/` is gitignored and safe to delete.

### Authoring rule — no compound shell in agent / skill prompts

Bash blocks in `.claude/agents/*.md` and `.claude/skills/*/SKILL.md` must not use
command substitution (`$(...)`), `&&`, `||`, `;`, or `cd X && cmd` chains: the
permission allowlist matches a command by literal prefix, so a compound line prompts on
every run. Move the logic into a script under `scripts/` and call it by name; for a
multi-line payload, write a temp file and pass it (`gh pr create --body-file …`).

### Release sweep

Before a release, run the reviewer agents in `release-sweep` mode (the invoking prompt
contains `release-sweep`) alongside `/dep-audit`.
