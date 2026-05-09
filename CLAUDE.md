# SpaceTycoon

New Tauri 2 + React 19 + Rust game project, scaffolded with [claude-kit](https://github.com/phileggel/claude-kit).

## Workflow

This project follows the **spec → contract → plan → test-first → verify** flow defined by claude-kit. The agents, skills, scripts, and conventions live under `.claude/` and `docs/` after running `just sync-kit`.

See [`.claude/kit-tools.md`](.claude/kit-tools.md) for the full inventory of agents, skills, scripts, hooks, and recipes the kit ships. Current version is recorded in [`.claude/kit-version.md`](.claude/kit-version.md).

Begin every task with `/start [scope]` to select the workflow (full vs simple). Use `/whats-next` to triage pending work when resuming a cold session.

## Updating the kit

```bash
just sync-kit            # latest release
just sync-kit v4.2.0     # pin to a tag
```

The bootstrap (`scripts/sync-config.sh`) is intentionally stable and never overwritten by a sync.
