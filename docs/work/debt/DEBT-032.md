# 2026-10-04 — DEBT-032 — the map follows a window resize only when the next world arrives

**Found by:** reviewer-frontend (branch `feat/todo-005-ships-glide`)

**Where:** `src/features/space_view/SpaceCanvas.tsx` (`Scene`)

**Severity:** 🔵

**Observation:** `Scene` reads `app.screen` while rendering to frame the bodies, and nothing re-renders it when the canvas is resized: Pixi resizes the canvas, but the bodies, routes and ships keep the old framing until the next world is published. That is up to one tick while the world runs, and for as long as it stays paused.
