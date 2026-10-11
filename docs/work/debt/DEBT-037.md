# 2026-10-04 — DEBT-037 — the build view keeps the previous preview and its error a moment too long

**Found by:** reviewer-frontend (release sweep, v0.3.0)

**Where:** `src/features/shipyard/useShipyard.ts`, `src/features/shipyard/BuildView.tsx`

**Severity:** 🔵

**Observation:** When the player changes the engine or the payload, the previous pair's figures stay on screen, and Build stays enabled, until the new preview answers; the backend still refuses a build it would not accept. A preview that failed leaves its alert up after a later preview succeeds — only a build attempt clears it.
