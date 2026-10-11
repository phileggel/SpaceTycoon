# 2026-06-27 — DEBT-011 — backend `tracing` logs lack the `target: BACKEND` field

**Found by:** reviewer-backend (branch `feat/v0.1.0` @ SHB; updated `feat/v0.2.0` @ actor PR1)

**Where:** src-tauri/src/use_cases/tick_world/api.rs (`actor_gone()`)

**Severity:** 🔵

**Observation:** B29/B30 want backend-specific logs tagged `target: BACKEND` against a named `BACKEND` constant in `shared::infrastructure::logger`. That constant does not exist yet. The actor refactor removed the per-command lock-poison logs; the single remaining production `tracing::error!` is in `actor_gone()` and still omits the target. Introducing the logger constant + tagging the call site is a single small infra sweep.
