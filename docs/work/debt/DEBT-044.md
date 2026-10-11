# 2026-10-11 — DEBT-044 — a Rust comment that changes leaves bindings.ts stale and nothing says so

**Found by:** manual (branch `refactor/debt-003-shared-tier`)

**Where:** `src/bindings.ts`, `justfile` (`generate-types`), `scripts/check.py`, `.github/workflows/quality.yml`

**Severity:** 🔵

**Observation:** `src/bindings.ts` is generated and committed. Regenerating it for DEBT-003 also rewrote the comment on `Credits`, which had changed in Rust in an earlier commit without the file being regenerated: a doc comment does not change a type, so `tsc` sees nothing, and no check compares the committed file with what `just generate-types` writes. A type that drifts is caught by the compiler only where the interface uses it. A check that regenerates into a temporary file and compares would close both.
