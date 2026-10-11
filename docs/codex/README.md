# SpaceTycoon — Codex

The codex is the agreed reference for every game concept: identifiers,
entities, runtime state, and conventions. Every page links to its
source files; every cross-reference is a real hyperlink.

> **Pre-V0**: only `Body` and `BodyId` are filled. Other pages exist as
> stubs marked _TBD_ — they grow as each bounded context's spec lands.

## Sections

- **[Identifiers](identifiers/README.md)** — Shared Kernel IDs that
  cross bounded contexts. The vocabulary every BC agrees on.
- **[Entities](entities/README.md)** — static reference data, loaded
  once from `assets/data/*.json` at boot.
- **[Runtime state](runtime/README.md)** — mutable aggregates, advanced
  by the tick loop and persisted via `serde_json` snapshots.
- **[Conventions](conventions.md)** — ID format, world units, palette
  tokens, time units.
- **[Glossary](glossary.md)** — domain vocabulary.

## How to update this codex

When you add or change an entity:

1. Update the relevant page (`entities/{name}.md` or `runtime/{name}.md`).
2. Update the JSON DTO and domain VO together with the doc — they
   move as a triple: **doc + DTO + VO**.
3. If a new identifier crosses BCs, add an `identifiers/{name}.md`
   page and link it from every entity that uses it.

## Related docs

- [`../v0-scope.md`](../v0-scope.md) — V0 scope and what is left of it
- [`../../ARCHITECTURE.md`](../../ARCHITECTURE.md) — current code state, locked decisions
- [`../repo-layout.md`](../repo-layout.md) — where things live in code
- [`../asset-pipeline.md`](../asset-pipeline.md) — art workflow
- `../spec/` — per-feature business rules (TRIGRAM-NNN), one folder per feature when specs land
