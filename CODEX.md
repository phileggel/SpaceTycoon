# Codex Adapter

This repository is primarily managed with Claude Code.
The canonical workflow, roles, and conventions live in `CLAUDE.md`,
`.claude/`, and `docs/`. This file is only a thin compatibility layer
for Codex.

Do not duplicate Claude instructions here. Keep `.claude/`
canonical.

## Source Of Truth

- Read `CLAUDE.md` first for project status, locked decisions, layout,
  and workflow.
- Read `docs/workflow.md` for the conventions the skills and agents rely
  on; the skills and agents themselves live in `.claude/`.
- Treat the convention docs in `docs/` as active unless
  `docs/repo-layout.md` explicitly tightens them.

## Skills

Claude skills in `.claude/skills/*/SKILL.md` are main-agent workflow
recipes.

For Codex, a skill means:

1. Open the relevant `SKILL.md`.
2. Follow its steps in the current main Codex context.
3. Map Claude-only tools to Codex equivalents where needed:
   - `Bash` -> shell command
   - `Read`, `Grep`, `Glob` -> file reads, `rg`, `find`
   - `TaskCreate`, `TaskUpdate` -> Codex task plan
   - `AskUserQuestion` -> ask the user directly

Codex cannot invoke Claude slash commands such as `/start`,
`/spec-writer`, `/contract`, `/smart-commit`, or `/create-pr` directly.
Instead, read the matching skill file and execute the described workflow
manually.

## Agents

Claude agents in `.claude/agents/*.md` are intended to run as isolated
specialist contexts in Claude Code. They are not only reviewers; they
include planners, test writers, reviewers, spec checkers, and other
task-specific roles.

For Codex, an agent means:

1. Open the relevant agent file.
2. Follow its role, inputs, process, and output format.
3. Preserve the agent's lane boundaries. For example, a test-writer
   writes tests, a planner writes plans, and a reviewer reports findings.

If Codex can create an isolated subagent context, use that for Claude
agent roles. If Codex cannot create an isolated context, it may follow
the agent file directly in the main context as a fallback, but this loses
the main semantic benefit of agents: isolation.

## Context Model

- Skill: main-agent workflow recipe.
- Agent: isolated specialist context in Claude Code.
- Codex fallback for agents: main-context role prompt when isolated
  subagents are unavailable.

In fallback mode, skills and agents are both executed by the main Codex
agent. The distinction still matters because agent files define narrower
role boundaries and output formats, but isolation is not preserved.

## Workflow

Follow the same high-level flow as Claude Code:

```text
spec -> contract -> plan -> test-first -> verify
```

For simple maintenance work, use the simple workflow (Workflow B) from
`.claude/skills/start/SKILL.md`. For new features, business logic,
significant UI work, or complex refactors, use the full feature workflow
(Workflow A) from the same skill.

Before code changes:

- Check the current branch and avoid working directly on `main` unless
  the user explicitly asks.
- Read the relevant docs before editing.
- Keep edits scoped to the current task.
- Run the appropriate project checks, usually `python3 scripts/check.py`
  or `just check-full` for full verification.

## Commits And PRs

Claude's `/smart-commit` and `/create-pr` are skills, not native Codex
commands. Codex should not invent a separate commit or PR process. When
asked to commit or open a PR, read the corresponding skill and follow its
checks and prompts as closely as Codex tooling allows.
