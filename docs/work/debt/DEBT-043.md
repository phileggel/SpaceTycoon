# 2026-10-11 — DEBT-043 — the header controls drop under the title while a load is being confirmed

**Found by:** manual (first capture of the committed preview, branch `chore/flow-003-preview-harness`)

**Where:** `src/features/main/Main.tsx` (header, `SaveControl`)

**Severity:** 🔵

**Observation:** The header holds the title on the left and the credits, the tick, the speeds and Save / Load on the right, wrapping when they do not fit. Arming a load swaps Load for "Confirm load" and "Cancel", which is wider: at the 1 600-pixel capture width the whole control row then drops under the title and everything below moves down by its height, and moves back on Cancel (`screenshots/Main-dark-load-confirm.png` beside `Main-dark-saved.png`). Whether the row should keep its place is a visible change, so the owner's call.
