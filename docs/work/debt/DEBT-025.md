# 2026-10-04 — DEBT-025 — after a failed load the main view still says "Loading world…"

**Found by:** manual (first visual proof of the main view, branch `chore/debt-006-screenshot-tooling`)

**Where:** `src/features/main/Main.tsx` (the `world === null` branch)

**Severity:** 🔵

**Observation:** When the first snapshot cannot be fetched, the view shows the error alert and, under it, "Loading world…" for ever: the same `world === null` covers "not loaded yet" and "could not load", and nothing offers to try again (`screenshots/Main-dark-error.png`).
