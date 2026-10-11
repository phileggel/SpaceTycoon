# 2026-10-04 — DEBT-026 — a line with one leg reads "1 legs"

**Found by:** manual (first visual proof of the main view, branch `chore/debt-006-screenshot-tooling`)

**Where:** `src/features/main/Main.tsx` (`main.lines.legs`), `src/infra/i18n/locales/en.json`

**Severity:** 🔵

**Observation:** The leg count under a line's name is one fixed string with a number in it, so a single-leg line shows "1 legs". The i18n helper has no plural form.
