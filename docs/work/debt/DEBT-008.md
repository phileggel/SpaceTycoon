# 2026-06-27 — DEBT-008 — i18n keys use kebab-case, not the F-rules snake_case

**Found by:** reviewer-frontend, reviewer-arch (branch `feat/v0.1.0` @ SHB / tick-speed)

**Where:** src/infra/i18n/locales/en.json (whole file)

**Severity:** 🔵

**Observation:** `docs/i18n-rules.md` prescribes snake_case for every key segment (`auth.login_form.submit_button`); the locale file is uniformly kebab-case for multi-word segments (`main.ship.idle-at`, `simulation.speed-label`, `builder.build-cost`). New SHB/ticker keys followed the established kebab pattern to keep the file internally consistent rather than introduce a mixed standard. A one-shot rename of the whole file to snake_case (keys + all `t("…")` call sites) is the gold fix.
