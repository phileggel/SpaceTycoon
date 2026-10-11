# 2026-10-11 — DEBT-045 — the i18n helper has no plural form

**Found by:** manual (closing DEBT-026, branch `test/debt-026-no-one-leg-line`)

**Where:** `src/infra/i18n/index.ts` (`t`), `src/infra/i18n/locales/en.json`

**Severity:** 🔵

**Observation:** `t(key, params)` substitutes placeholders and knows no singular. No string needs one today: the only count of things, a line's legs (`main.lines.legs`), is two or more by LIN-051, which is why DEBT-026 ("1 legs") was closed as unreachable on the owner's decision. The first string that can count one of something — one ship, one delivery, one tick — will read wrong until the helper takes a form per count.
