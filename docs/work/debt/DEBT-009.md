# 2026-06-27 — DEBT-009 — `features/main/` sub-features are not in their own subfolders (F2)

**Found by:** reviewer-arch (branch `feat/v0.1.0` @ tick-speed)

**Where:** src/features/main/ (Main.tsx, useMainState.ts, useTicker.ts at the feature root)

**Severity:** 🔵

**Observation:** F2 wants each sub-feature in its own snake_case subfolder (e.g. `features/main/game_view/`) with its component + hooks + tests colocated. `features/main/` keeps everything flat at the root, and `Main.tsx` now holds the save controls and the market panel as private components beside the fleet and lines panels. Harmless at current size; revisit if the main view splits into multiple distinct surfaces.
