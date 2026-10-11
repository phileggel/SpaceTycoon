# 2026-10-11 — DEBT-041 — a stray .pytest_cache fails the Markdown format check

**Found by:** manual (branch `ci/debt-024-docs-only-checks`)

**Where:** `scripts/check.py` (`_PRETTIER_DOCS_CMD`), `.gitignore`, `justfile` (`queue *ARGS`)

**Severity:** 🔵

**Observation:** The Markdown format check reads `**/*.md` and ignores what the root `.gitignore` lists. A reviewer agent that runs the script tests with `pytest` leaves a `.pytest_cache/` whose `README.md` the check then refuses; the directory ignores itself with a `.gitignore` of its own, which the check does not read, so a push is blocked by a file git does not see. Met on the way: `just queue new debt "<title>"` passes the title unquoted, so a title of more than one word is refused; `python3 scripts/work-queue.py new debt "<title>"` works.
