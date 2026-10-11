# 2026-06-28 — DEBT-016 — build view lacks a full focus trap

**Found by:** reviewer-frontend (branch `feat/v0.2.0` @ build-view redesign)

**Where:** src/features/shipyard/BuildView.tsx (overlay) + BlockSlot.tsx (picker)

**Severity:** 🔵

**Observation:** the `role="dialog" aria-modal` overlay now focuses itself on open and closes on Escape (BlockSlot pickers too), but Tab is not trapped — a keyboard user can Tab into the paused standard view behind the `fixed inset-0` surface. Full WAI-ARIA modal behaviour (Tab/Shift-Tab boundary, focus restore to the FAB on close) is deferred; the cheap wins (focus-on-open, Escape-to-cancel) shipped. The block picker was also simplified from an incomplete `role="listbox"` to a plain disclosure (button + list) to avoid an ARIA role conflict; a real listbox with arrow-key nav lands with the a11y pass.
