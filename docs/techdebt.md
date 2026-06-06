# Tech debt

Normalized observations (not commitments). Format owned by the kit's
`/techdebt` skill; `/whats-next` surfaces these as backlog candidates
labelled `docs/techdebt.md (DATE)`. Each entry describes _what's odd_,
not _what to do_.

---

## 2026-06-06 — npm audit skips devDependency advisories

- Found by: reviewer-infra
- Where: .github/workflows/security-audit.yml:39
- Context: branch `ci/adapt-gold-ci` @ `70f3baa`
- Severity: 🔵
- Observation: The `npm audit` job runs with `--omit=dev`, so advisories against build/test tooling (devDependencies) produce no CI signal — only production-bundle dependencies are scanned.

## 2026-06-06 — open production Svelte ReDoS advisory

- Found by: reviewer-infra
- Where: package.json (svelte ^5) / GHSA-9rmh-mm8f-r9h6
- Context: branch `ci/adapt-gold-ci` @ `70f3baa`
- Severity: 🟡
- Observation: `npm audit --omit=dev` reports a production advisory — a ReDoS in Svelte's `<svelte:element>` tag validation — meaning the resolved `svelte@5` is below the patched release. The new cron-only security-audit workflow will flag this on its first scheduled run.
