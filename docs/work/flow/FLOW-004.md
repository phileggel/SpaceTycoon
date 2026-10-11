# FLOW-004 — "Always use `just`" is not what the inner loop does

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
