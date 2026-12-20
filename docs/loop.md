# The loop — how one ticket reaches `main`

One ticket at a time, from its brief to its merge on green. `/run-entry` runs it and
`/run-batch` runs it over a whole batch: both follow this document and repeat none of it.
What is around it (the board, the batches, the checks, the release) is in
[`workflow.md`](workflow.md); the method is daneel's `flow` plugin (its `method.md`).

## 1. One issue, one commit, one pull request

1. **Pick and brief.** The opening brief states Task, Scope, Design, Touching
   (`CLAUDE.md`).
2. **Screenshot first** (§ 2) for anything the player sees.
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

4. **Implement** to green, the right way (§ 3).
5. **Self-check:** `just check-full`; for a change to code, once it is committed and before
   the first push, `just coverage-fe` and/or `just coverage-be` (the sides it touches),
   then `just patch-coverage`: it lists the changed lines `codecov/patch` would refuse.
6. **Self-review:** the reviewer agents the diff needs (§ 4), run locally, again on the
   fixes until no 🔴 remains.
7. **Evidence:** `/visual-proof` for every changed component.
8. **One commit, one pull request**, opened once step 6 is done. The title is the outcome
   (`docs/commit-rules.md`). The body is under 20 lines, the lines of rejected and deferred
   findings not counted:
   - `Closes #123` and the task;
   - each Done-when clause with its test's name and where it was seen red, or `no test`
     and why none can prove it;
   - the findings that changed something, and one line for each one deferred or rejected
     (§ 4);
   - the issues filed, the screenshots.
9. **Merge:** `just merge` once every check is green — it refuses otherwise. A fix after
   the first push is a `git commit --fixup <sha>`; `just merge` folds it, so the issue
   lands on `main` as one commit. The next issue may be built locally on a branch not yet
   merged; it is pushed only once that branch has merged.
10. **Closure**, in the same pull request: `ARCHITECTURE.md` if a module appeared; the
    spec if a rule changed; what is still owed filed as issues, each with
    its priority and on the board (`workflow.md` § 2). After the merge, the
    issue is closed: when `just merge` folded or rebased the branch, GitHub does not see
    the pull request as merged and leaves its issue open, so the agent closes it:
    `gh issue close 123 --comment "Landed as <sha>"`. The closing brief says what
    changed for the player and what the project gained.

## 2. Screenshot first

Before **any** change to what the player sees — a new screen, a moved or added control,
a changed layout or wording — the agent renders the target state with the real
components and tokens (`/design-proposal`): `screenshots/design/{id}-{scheme}-{state}.png` plus a
five-line note (what moves, is added, is removed, stays). The screenshots are shown in
chat; nothing is built until the owner says yes. The yes sets the issue's Design
to `validated`. On a no, what the owner wants becomes a question on the issue
(`needs-owner`) and the agent moves to the next ready one.

Once the work ships, the proposal images are deleted in the closure; the visual proofs
are the record.

## 3. The right way to code

- **Gold layouts** for new code (`docs/backend-rules.md` B0/B37–B43,
  `docs/frontend-rules.md` F1/F28); bit by bit for existing code (§ 6).
- **All game logic in Rust, a dumb interface** — the frontend renders and forwards
  intents; it decides and derives nothing (`docs/frontend-rules.md` F29, guarded by A1).
- **The domain stays pure** — no `tauri`, `tokio`, I/O, async or `serde_json` inside a
  `domain/` folder (`ARCHITECTURE.md` § Locked decisions).
- **Typed errors** on the wire (`docs/error-model.md`); Tauri commands are player
  intents, never CRUD.
- **Stable ids** on every interactive element; text from i18n.
- **Surgical:** touch the file set the task needs; boyscout inside it, never beyond.

## 4. Reviewers and the triage policy

Reviewers run **locally**, before the pull request, and again on the fixes until no 🔴
remains. `pre-push` refuses a branch's first push while a lane it owes has no report
(`scripts/reviews-ran.py`). The lanes follow the paths the branch touches:

| The branch touches                                                 | Run                                   |
| ------------------------------------------------------------------ | ------------------------------------- |
| any `.rs`                                                          | `reviewer-backend` + `reviewer-arch`  |
| `.ts` / `.tsx` under `src/`                                        | `reviewer-frontend` + `reviewer-arch` |
| `api.rs`, `capabilities/`, the command registry                    | `reviewer-security`                   |
| workflows, hooks, `scripts/`, `justfile`, manifests, agent prompts | `reviewer-infra`                      |
| `e2e/**/*.test.ts`                                                 | `reviewer-e2e`                        |
| documentation only                                                 | none                                  |

Also: `spec-reviewer` on the draft of the rules, before the code (§ 1);
`contract-reviewer` when a contract changes; `spec-checker` before
closing an issue that carries spec rules.

Every finding is graded with `/review-triage`. The pull request body carries one line for
each (b) and (c), opening with its grade and its lane and ending with its source: the
issue that holds it, or the reason it is rejected (a rule, a file, a measure, the owner's
word). "Pre-existing" alone is no reason.

    - (c) reviewer-arch 🟡 "accent held in two constants" — one role per colour, `docs/asset-pipeline.md` § Palette

- **(a)** in scope → fix in the pull request.
- **(b)** bigger, or outside the file set → a `task` issue (`workflow.md` § 2, Filing), linked from the body.
- **(c) one-off** false positive → inline comment `<reviewer> FP: <reason> — see PR #NN`.
- **(c) pattern** → a "not a finding" rule in the reviewer's prompt, same pull request.
- **`[DECISION]`** → see Conventions below.

## 5. Stop rules

The method's § 4 holds them, with what `CLAUDE.md` core rule 1 forbids.

## 6. Gold for new code, bit by bit for existing

Two golds: the backend layout (`backend-rules.md` B0, B37–B43) and the frontend layout
(`frontend-rules.md` F1, F28). New code follows them. Existing code touched by a task is
made conformant in the same pull request only when all three hold:

- **Size** — at most about 50 lines of conformance changes.
- **Locality** — inside the files the task already touches.
- **Mechanical** — a rename, an import, a signature; any design judgement defers it.

Otherwise the touched code keeps its current standard; a mixed codebase is fine, a
half-migrated file is not. The deciding test is **two stories**: if a reader would see
the pull request as the task plus a migration, the migration is a `task` issue.

## 7. Size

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
