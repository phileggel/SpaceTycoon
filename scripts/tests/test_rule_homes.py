"""Tests for scripts/rule-homes.py — run with `just test-scripts`."""

import importlib.util
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("rule_homes", Path(__file__).resolve().parents[1] / "rule-homes.py")
homes = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(homes)


class Definitions(unittest.TestCase):
    def test_every_definition_format_is_found(self):
        text = "\n".join([
            "**B7** — factories",
            "## E1 — selectors",
            "**LIN-010 (R1) — Title**: text",
            "**LIN-113A — Sub-rule**",
            "# TODO-003 — (fleet) — An entry",
            "# 2026-10-04 — DEBT-008 — An observation",
            "# FLOW-004 — A flow entry",
        ])
        self.assertEqual(
            homes.defined_ids(text),
            ["B7", "E1", "LIN-010", "LIN-113A", "TODO-003", "DEBT-008", "FLOW-004"],
        )

    def test_a_mention_is_not_a_definition(self):
        self.assertEqual(homes.defined_ids("See **B7** — and LIN-010 in the spec.\n- **F29** — restated"), [])

    def test_an_id_defined_in_two_documents_is_reported_with_both(self):
        found = {"docs/backend-rules.md": ["B44"], "CLAUDE.md": ["B44"], "docs/e2e-rules.md": ["E1"]}
        self.assertEqual(homes.duplicates(found), {"B44": ["CLAUDE.md", "docs/backend-rules.md"]})

    def test_an_id_defined_twice_in_one_document_is_reported(self):
        self.assertEqual(homes.duplicates({"docs/x.md": ["B7", "B7"]}), {"B7": ["docs/x.md", "docs/x.md"]})


class EntryFiles(unittest.TestCase):
    """A todo, debt or flow entry is one file, named by the one ID it defines."""

    def test_an_entry_named_after_its_id_in_its_folder_passes(self):
        found = {"docs/work/debt/DEBT-008.md": ["DEBT-008"], "docs/work/audits.md": [], "docs/backend-rules.md": ["B1", "B2"]}
        self.assertEqual(homes.misnamed(found), [])

    def test_a_name_that_disagrees_with_the_heading_is_reported(self):
        found = {"docs/work/debt/DEBT-008.md": ["DEBT-009"], "docs/work/flow/FLOW-001.md": [], "docs/work/todo/TODO-002.md": ["TODO-002", "TODO-003"]}
        self.assertEqual(
            homes.misnamed(found),
            [
                "docs/work/debt/DEBT-008.md: defines DEBT-009, not the one ID DEBT-008 it is named after",
                "docs/work/flow/FLOW-001.md: defines no ID, not the one ID FLOW-001 it is named after",
                "docs/work/todo/TODO-002.md: defines TODO-002, TODO-003, not the one ID TODO-002 it is named after",
            ],
        )

    def test_a_file_of_another_kind_or_another_name_is_reported(self):
        found = {"docs/work/todo/DEBT-008.md": ["DEBT-008"], "docs/work/flow/notes.md": [], "docs/work/debt/DEBT-8.md": []}
        self.assertEqual(
            homes.misnamed(found),
            [
                "docs/work/debt/DEBT-8.md: an entry of debt/ is named DEBT-NNN.md",
                "docs/work/flow/notes.md: an entry of flow/ is named FLOW-NNN.md",
                "docs/work/todo/DEBT-008.md: an entry of todo/ is named TODO-NNN.md",
            ],
        )

    def test_an_entry_that_lacks_a_line_of_its_kind_is_reported(self):
        texts = {
            "docs/work/debt/DEBT-008.md": "# 2026-10-04 — DEBT-008 — x\n\n**Found by:** manual\n\n**Observation:** odd\n",
            "docs/work/flow/FLOW-001.md": "# FLOW-001 — x\n\n- Kind: speed\n- Observed (release sweep): once.\n",
            "docs/work/audits.md": "# Flow audits\n",
        }
        self.assertEqual(homes.incomplete(texts), ["docs/work/debt/DEBT-008.md: lacks `**Where:**`"])


class AgenticSetup(unittest.TestCase):
    """Every script, skill, agent prompt and hook has its line in the setup document."""

    SETUP = "\n".join([
        "## Generic",
        "- `scripts/merge.py` — merges a green branch. Never: merges a red one.",
        "- `.claude/skills/whats-next/` — shows the state of the entries.",
        "  It names `scripts/work-queue.py` in its prose: not a listed piece.",
        "- `docs/workflow.md` — how work moves.",
        "## This project",
        "- `.githooks/pre-push` — the full suite.",
    ])

    def test_a_piece_is_listed_where_its_path_opens_a_list_item(self):
        self.assertEqual(
            homes.listed_pieces(self.SETUP),
            ["scripts/merge.py", ".claude/skills/whats-next/", "docs/workflow.md", ".githooks/pre-push"],
        )

    def test_the_pieces_are_the_scripts_skills_agent_prompts_and_hooks(self):
        files = [
            "scripts/merge.py", "scripts/tests/test_merge.py", "scripts/branch.sh",
            ".claude/skills/whats-next/SKILL.md", ".claude/skills/whats-next/template.md",
            ".claude/agents/reviewer-infra.md", ".claude/visual-proof.json",
            ".githooks/pre-push", ".githooks/README.md", "docs/workflow.md", "src/main.ts",
        ]
        self.assertEqual(
            homes.setup_pieces(files),
            [".claude/agents/reviewer-infra.md", ".claude/skills/whats-next/", ".githooks/pre-push",
             "scripts/branch.sh", "scripts/merge.py"],
        )

    def test_a_piece_that_exists_without_a_line_is_reported(self):
        pieces = ["scripts/merge.py", "scripts/new-tool.py"]
        self.assertEqual(
            homes.setup_problems(pieces, ["scripts/merge.py"], exists=lambda path: True),
            ["scripts/new-tool.py: exists but has no line in docs/agentic-setup.md"],
        )

    def test_a_line_whose_piece_is_gone_is_reported(self):
        listed = ["scripts/merge.py", "scripts/gone.py", "docs/workflow.md"]
        self.assertEqual(
            homes.setup_problems(["scripts/merge.py"], listed, exists=lambda path: path != "scripts/gone.py"),
            ["scripts/gone.py: listed in docs/agentic-setup.md but missing"],
        )

    def test_a_piece_listed_twice_is_reported(self):
        listed = ["scripts/merge.py", "scripts/merge.py"]
        self.assertEqual(
            homes.setup_problems(["scripts/merge.py"], listed, exists=lambda path: True),
            ["scripts/merge.py: listed twice in docs/agentic-setup.md"],
        )


if __name__ == "__main__":
    unittest.main()
