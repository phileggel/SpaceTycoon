# 2026-10-11 — DEBT-053 — a ship card's action buttons sit beside or under its details depending on their width

**Found by:** manual (visual proof of TODO-004, `screenshots/Main-dark-deep-space.png`)

**Where:** `src/features/main/Main.tsx` (ship card: the details and the Unassign / Scrap group in one wrapping row)

**Severity:** 🔵

**Observation:** The card puts the ship's details and its action buttons in one row that wraps. A ship whose engine, payload and status are short keeps its button at the right of the card; a longer one pushes it underneath, at the left. In one fleet list the same button therefore appears in two places — Ship 2's Scrap under its details, Ship 3's at the top right — and moves as a ship's status text changes length. Same cause as the header in DEBT-043. Where the buttons should sit is a visible change, so the owner's call.
