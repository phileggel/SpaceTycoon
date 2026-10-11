# 2026-06-07 — DEBT-004 — Line couples to cartography Route; stops/required_tier panic on missing routes

**Found by:** reviewer-arch, reviewer-backend (branch `feat/ship-lines` @ `0ca24be`)

**Where:** src-tauri/src/context/logistics/domain/line.rs

**Severity:** 🔵

**Observation:** `logistics/domain/Line` takes `&[Route]` (cartography's public type) in `validate`/`stops`/`required_tier`, structurally coupling the two BCs at the domain layer; `stops`/`required_tier` carry an informal "call only after validate" precondition and panic otherwise. A `ValidatedLine<'a>` wrapper (holding resolved `&Route`s) returned by `validate`, and/or a purpose-built port type instead of cartography's `Route`, would remove both the panics and the coupling once cartography stabilises.
