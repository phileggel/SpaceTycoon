# Workflow — the owner sets the queue, the agent ships it

How work moves from an entry in `docs/work/` to a release, and the conventions the agents and
skills rely on. This document is the rule set; git history records how it was built.

## 1. Who owns what

- **Owner** — the **queue**: validates the order `/plan-queue` proposes, or edits
  `docs/work/queue.md` by hand.
- **Owner** — confirming a **screenshot** before anything the player sees changes (§ 4).
- **Owner** — cutting a **release**; several merged entries may wait for one.
- **Agent** — everything else, end to end: branch, tests, code, review, commit, pull
  request, merge on green. **No pull request waits for a human.**
- **Agent** — the debt and flow entries: every observation, smell and proposal.
- **Checks** — the git hooks and CI prove the code mechanically (§ 5). Nothing merges
  that is not green.

Three owner touchpoints, plus answering open questions. Everything else is the agent's
job or a machine gate.

## 2. Ids, entries and the queue

| Id         | Names                    |
| ---------- | ------------------------ |
| `TODO-NNN` | an entry in `work/todo/` |
| `DEBT-NNN` | an entry in `work/debt/` |
| `FLOW-NNN` | an entry in `work/flow/` |
| `gh#NN`    | a GitHub issue or PR     |
| `TRI-NNN`  | a spec rule (below)      |

`#NNN` is never used for an entry: GitHub turns it into a link to PR NNN.

### Entries — one file each

- An entry is one file named by its id, in the folder of its kind:
  `docs/work/todo/TODO-NNN.md`, `docs/work/debt/DEBT-NNN.md`,
  `docs/work/flow/FLOW-NNN.md`. Its first line is its heading; `just rule-homes` fails
  when the name, the folder and the heading do not say the same id, or when an entry
  lacks a line of its kind.
- An entry that ships is deleted (`just queue close <id>`) in the pull request that
  ships it, so two pull requests never meet in a file.
- Ids are permanent and never reused: `just queue next-id <TODO|DEBT|FLOW>` prints the
  next free one, counting the entries already deleted.
- `just queue new <todo|debt|flow> "<title>"` creates an entry with its id, the date and
  the lines of its kind. The overview is `just queue`.

### The queue — `docs/work/queue.md`, the owner's

- The references of one batch (`TODO-NNN`, `DEBT-NNN`, `FLOW-NNN`) in the order to work
  them, one per line. Written once per batch, in `/plan-queue`, as the owner validated
  it; the owner may also edit it by hand.
- No pull request that ships an entry touches it: a queued reference whose file is gone
  has shipped, and `just queue remaining` lists what is left. The agent takes the first
  **ready** one.

### Todo entries — the owner's

- An entry is `# TODO-NNN — (domain) — title` and ends with `**User value:**`,
  `**Done when:**`, `**Design:**` and `**Open questions:**`. What V0 is, and what stays
  out of it, is in `docs/v0-scope.md`.
- **Ready** means: queued, a User value and a Done when are written,
  `Open questions: none`, and `Design` is `none` or `validated`.
- The agent writes to a todo entry in three places only: it sets `Design` to
  `proposed (…)` or `validated`, it adds open questions, and in `/plan-queue` it writes
  the User value and Done when the owner validated. It deletes the entry in the pull
  request that ships it. A new entry is the owner's: dictated in chat or written by hand.

### Flow entries and the audits — the agent's

- `docs/work/audits.md` holds what each batch measured: the checks, the reviewers, the
  waits and the owner's part, each with its figure. Written after a release.
- A hard point the audit finds is a flow entry, `# FLOW-NNN — title`: what was observed,
  what is proposed (or the verdict to keep things as they are), what it costs and what
  it protects.
- The same audit reads each generic piece of `docs/agentic-setup.md` against its line
  and reports any that no longer does what the line says.
- The owner promotes a flow entry by queuing its reference, like any other.

### Debt entries — the agent's

- An entry is `# YYYY-MM-DD — DEBT-NNN — title` with `**Found by:**`, `**Where:**` and
  `**Observation:**`.
- The agent files here: reviewer findings it did not fix, smells met on the way,
  proposals for new work, coverage holes.
- Entries are observations, not commitments. The owner promotes one by queuing its
  `DEBT-NNN`; `/plan-queue` proposes debt entries beside todo entries.

## 3. The loop — one entry, one commit, one pull request

A task is a queued entry or a request typed in chat ("do X"). A chat request leaves no
todo entry: the pull request body is its record. Once a queue is validated, the agent
works it in order without asking again, until it is empty or every remaining entry
waits on the owner.

1. **Pick and brief.** The open questions of an entry are asked together, once, before
   anything starts. The opening brief states Task, Scope, Design, Touching (`CLAUDE.md`).
   Branch `<type>/todo-NNN-slug`, `<type>/debt-NNN-slug` or `<type>/slug` off a fresh
   `main`, where `<type>` is the commit type the change will carry.
2. **Screenshot first** (§ 4) for anything the player sees.
3. **Rules first, then acceptance.** An entry that needs business rules gets them
   before any test, in `docs/spec/<feature>.md` (`/spec-writer` for a new feature):
   - one behaviour per rule;
   - a backend rule behind every figure a frontend rule shows;
   - every rule of another spec that this one changes is amended in the same commit,
     and listed;
   - ids are final before code cites them;
   - the entity table lists every persisted field.

   `spec-reviewer` runs once on that draft. Then each Done-when clause becomes a
   failing test: Rust for logic, Vitest for rendering. Test names carry the entry id or
   the spec rule. A new or changed command updates
   `docs/contracts/<domain>-contract.md` (`/contract`). Confirm red.

4. **Implement** to green, the right way (§ 6).
5. **Self-check:** `just check-full`.
6. **Self-review:** the reviewer agents the diff needs (§ 7), run locally, again on the
   fixes until no 🔴 remains.
7. **Evidence:** `/visual-proof` for every changed component.
8. **One commit, one pull request.** The title is the outcome (`docs/commit-rules.md`).
   The body is under 20 lines: the task, each Done-when clause with the test that proves
   it, findings that changed something, techdebt filed, screenshots.
9. **Merge:** `just merge` once every check is green — it refuses otherwise. A fix after
   the first push is a `git commit --fixup <sha>`; `just merge` folds it, so the entry
   lands on `main` as one commit.
10. **Closure**, in the same pull request: the entry's file deleted
    (`just queue close <id>`); techdebt filed; `ARCHITECTURE.md`
    if a module appeared; the spec if a rule changed. The closing brief says what
    changed for the player and what the project gained.

**Release** — the owner runs `just release` when they choose. It computes the version
from the merged titles, writes the changelog (`feat` → Added, `fix` → Fixed), tags and
pushes; CI builds the draft; the owner publishes it.

## 4. Screenshot first

Before **any** change to what the player sees — a new screen, a moved or added control,
a changed layout or wording — the agent renders the target state with the real
components and tokens (`/design-proposal`): `screenshots/design/{id}-{scheme}-{state}.png` plus a
five-line note (what moves, is added, is removed, stays). The screenshots are shown in
chat; nothing is built until the owner says yes. The yes sets the entry's `Design` line
to `validated`. On a no, what the owner wants becomes an open question on the entry and
the agent moves to the next ready one.

Once the work ships, the proposal images are deleted in the closure; the visual proofs
are the record.

## 5. The checks

Deliberately light: this is an early game. A check is added when a failure has shown the
need for it, not before.

- **Git hooks** — `commit-msg` (conventional title), `pre-commit` (lint and format),
  `pre-push` (the full suite: tests, build, lint, types).
- **CI on every pull request** (`.github/workflows/quality.yml`) — commit hygiene, then
  the shared Quality workflow of `phileggel/tauri-ci` (frontend, backend with coverage,
  E2E, the Windows build), which runs the justfile's `ci-*` recipes. A pull request that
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
- **Rule homes** (`scripts/rule-homes.py`, in the hooks and CI) — a rule or entry id is
  defined in one document only, and every script, skill, agent prompt and git hook has
  its line in `docs/agentic-setup.md`.
- **`just merge`** — refuses unless the pull request is open and every check is green.
- **Release** (`.github/workflows/release.yml`) — a version tag calls the shared release of
  `phileggel/tauri-ci`: it refuses a commit off `main`, without a green
  `quality / Quality`, or whose version files disagree with the tag; then it builds the
  Windows installer and drafts the signed release.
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
`contract-reviewer` / `adr-reviewer` when those documents change; `spec-checker` before
closing an entry that carries spec rules.

Every finding is graded with `/review-triage` and the outcome recorded in the pull
request body:

- **(a)** in scope → fix in the pull request.
- **(b)** bigger, or outside the file set → `DEBT-NNN` entry, linked from the body.
- **(c) one-off** false positive → inline comment `<reviewer> FP: <reason> — see PR #NN`.
- **(c) pattern** → a "not a finding" rule in the reviewer's prompt, same pull request.
- **`[DECISION]`** → see Conventions below.

## 8. Stop rules

- The same check failing three times on one entry → an open question on the entry, the
  pull request left open, on to the next ready entry.
- An entry that turns out larger than one pull request (§ 10) → open question "larger
  than estimated: split?", stop that entry.
- **Never:** commit or push to `main` directly, force-push, bypass a hook
  (`--no-verify`), cut a release, edit a released changelog line, change `docs/work/queue.md`
  without the owner's yes, raise a count in `arch-allowlist.json`, put AI attribution in a commit or a pull request.

## 9. Gold for new code, bit by bit for existing

Two golds: the backend layout (`backend-rules.md` B0, B37–B43) and the frontend layout
(`frontend-rules.md` F1, F28). New code follows them. Existing code touched by a task is
made conformant in the same pull request only when all three hold:

- **Size** — at most about 50 lines of conformance changes.
- **Locality** — inside the files the task already touches.
- **Mechanical** — a rename, an import, a signature; any design judgement defers it.

Otherwise the touched code keeps its current standard; a mixed codebase is fine, a
half-migrated file is not. The deciding test is **two stories**: if a reader would see
the pull request as the task plus a migration, the migration is a `DEBT-NNN` entry.

## 10. Size

One entry is one pull request of at most about 1000 lines of churn (insertions plus
deletions). An entry that cannot fit is split into entries before work starts — backend
and bindings first, then the frontend — each mergeable on its own; the split is the
owner's to validate, like any change to the queue.

## Conventions

### Spec rule numbering (TRIGRAM-NNN)

Specs name business rules `TRIGRAM-NNN` (`LIN-010`, `ENG-020`). The trigram is unique
per feature and registered in [`spec-index.md`](spec-index.md); numbers are grouped by
topic (010 eligibility, 020 creation, 030 updates, 040 deletion, 050 extensions). A
number never changes; a removed rule leaves its number vacant.

### `[DECISION]` criticals

A reviewer critical tagged `[DECISION]` needs an architectural choice, not a mechanical
fix. It is never fixed unilaterally: it becomes an open question on the entry, or goes
to the owner in chat, and the pull request stays open. Once the choice is made, record
it in `ARCHITECTURE.md` § Locked decisions (or with `/adr-writer` → `adr-reviewer` when
it is costly to reverse) before applying the fix.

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
