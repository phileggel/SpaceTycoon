# 2026-06-28 — DEBT-017 — pixi.js inflates the main bundle (no code-split)

**Found by:** reviewer-infra (branch `feat/v0.2.0` @ space-view canvas)

**Where:** package.json (pixi.js ^8) / vite build output

**Severity:** 🔵

**Observation:** adding `pixi.js` pushes the main Vite chunk to ~627 KB (gzip ~197 KB), over the 500 KB warning threshold. Pixi is legitimately large; the fix is to defer it — `React.lazy` + `Suspense` around `SpaceCanvas` (no vite config change) or a `manualChunks` `vendor-pixi` split. Low urgency for a desktop app where the canvas is the primary view; revisit when more views land. The npm-audit advisories surfaced at install (jsdom→undici, esbuild→vite→vitest) are dev-tooling only, not pixi, and already tracked (2026-06-06).
