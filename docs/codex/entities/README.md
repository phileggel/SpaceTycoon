# Entities

Static reference data. Loaded once from `assets/data/*.json` at boot.
Each entity has a `*Dto` (serde) in its BC's `infrastructure/` and a
pure VO/entity in its BC's `domain/` — the loader maps DTO → VO.

[← Back to codex](../README.md)

## Entities

| Entity                        | Owner BC      | JSON                                        | Status |
| ----------------------------- | ------------- | ------------------------------------------- | ------ |
| [`Body`](body.md)             | `cartography` | `assets/data/bodies.json`                   | ✓      |
| [`Route`](route.md)           | `cartography` | `assets/data/routes.json`                   | _TBD_  |
| [`Resource`](resource.md)     | `economy`     | `assets/data/resources.json`                | _TBD_  |
| [`Capability`](capability.md) | shared kernel | `assets/data/balance.json`, `v0_world.json` | ✓      |

## DTO → VO discipline

CLAUDE.md mandates the domain crate stays pure (no `serde`,
no `serde_json`, no I/O). Therefore:

```
infrastructure/{entity}_loader.rs   # serde DTO + load(path) + map_to_domain()
       ↓ map
domain/{entity}.rs                  # pure struct, no derives
```

The DTO is JSON-shaped; the VO is domain-shaped. Field renames,
unit conversions, and validation happen in the mapper.

## Cross-references

When two entities reference each other, both pages must link both
ways. Stale cross-links are the first sign the doc is drifting from
the code — fix them in the same commit as the schema change.
