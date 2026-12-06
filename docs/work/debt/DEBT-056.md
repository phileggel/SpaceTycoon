# 2026-12-06 — DEBT-056 — the weekly audit fails on two Cargo advisories

**Found by:** main agent (shared security audit, gh#52)

**Where:** `src-tauri/Cargo.lock` (`cookie` 0.18.2, `url` 2.5.8)

**Severity:** 🟡

**Observation:** The weekly security audit has failed on `main` every Monday since 2026-11-16 on RUSTSEC-2026-0594 (`cookie` 0.18.2: private cookie nonces can repeat in processes that fork; fixed in 0.18.3) and RUSTSEC-2026-0592 (`url` 2.5.8: stack overflow in `Url::origin()` on nested `blob:` URLs; fixed in 2.5.9). Both come in through dependencies; a lockfile update within their semver ranges should take both.

**User value:** none directly — the weekly audit goes green again, so a new advisory shows instead of drowning in a known one.

**Done when:** `cargo audit` in `src-tauri` reports no vulnerability; `just check-full` and the E2E pass.
