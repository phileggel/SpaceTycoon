# 2026-06-27 — DEBT-007 — error surfaces use raw Tailwind red, not an M3 token

**Found by:** reviewer-frontend (branch `feat/v0.1.0` @ SHB-FE)

**Where:** src/features/main/Main.tsx (error alert + scrap-confirm) + src/features/shipyard/BuilderPanel.tsx (error `<p>`)

**Severity:** 🔵

**Observation:** Error/destructive surfaces use raw `text-red-100` / `border-red-400/60` / `bg-red-950/40` rather than a shared M3 error token (e.g. a `text-error` alias). The pattern pre-dates this branch (the main error alert); the SHB builder + scrap-confirm follow it for consistency. Best fixed as one M3-token migration across all error surfaces, not per-component.
