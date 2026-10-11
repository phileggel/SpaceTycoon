"""Tests for scripts/work-queue.py — run with `just test-scripts`."""

import importlib.util
import subprocess
import sys
import unittest
from pathlib import Path
from unittest import mock

SPEC = importlib.util.spec_from_file_location("work_queue", Path(__file__).resolve().parents[1] / "work-queue.py")
plan = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = plan  # dataclasses resolve their module by name
SPEC.loader.exec_module(plan)

QUEUE = """# Queue

<!-- - TODO-999 in a comment is not queued -->

- TODO-002
- DEBT-005
- TODO-404
"""

# The entries of a kind as the script reads them: one file after the other.
TODO = """# TODO-001 — (ci) — Ready, not queued

Body mentioning **Done when:** nowhere near a line start.

**User value:** faster releases

**Done when:** the job is green

**Design:** none

**Open questions:** none

# TODO-002 — (frontend) — Queued, waits on a design

**User value:** a clearer list

**Done when:** the list shows the total

**Design:** proposed (screenshots/design/todo-002-light.png)

**Open questions:** none

# TODO-003 — (backend) — Blocked, not queued

**User value:**

**Done when:**

**Design:** none

**Open questions:**

- [ ] which unit?
- [ ] rounded how?
"""

DEBT = """# 2026-10-04 — DEBT-005 — a queued observation

**Found by:** manual

**Where:** `scripts/merge.py:12`

**Observation:** odd.

# 2026-06-07 — DEBT-003 — an observation on a file that is gone

**Found by:** reviewer-arch

**Where:** `src/gone.ts`, `somewhere/else.ts`, `src/features/*/index.ts`

**Observation:** odd too.
"""

FLOW = """# FLOW-004 — A rule that is not followed

- Kind: quality
- Observed: forty times.
"""


def classified(deleted=()):
    return plan.classify(
        plan.queue(QUEUE), plan.todo_entries(TODO), plan.debt_entries(DEBT), plan.flow_entries(FLOW), deleted
    )


class Queue(unittest.TestCase):
    def test_the_queue_is_read_in_order_and_ignores_comments(self):
        self.assertEqual(plan.queue(QUEUE), ["TODO-002", "DEBT-005", "TODO-404"])

    def test_a_numbered_queue_and_a_flow_reference_are_read(self):
        self.assertEqual(plan.queue("1. TODO-001\n2. FLOW-004\n"), ["TODO-001", "FLOW-004"])

    def test_a_file_with_no_reference_is_an_empty_queue(self):
        self.assertEqual(plan.queue("# Queue\n\nProse naming TODO-001.\n"), [])

    def test_each_comment_is_a_note_on_one_line(self):
        self.assertEqual(plan.notes("<!-- Bundle:\n  TODO-001 with DEBT-005 -->\n<!-- -->\n"), ["Bundle: TODO-001 with DEBT-005"])


class Entries(unittest.TestCase):
    def test_every_todo_entry_is_found_with_its_title(self):
        todos = plan.todo_entries(TODO)
        self.assertEqual([t.id for t in todos], ["TODO-001", "TODO-002", "TODO-003"])
        self.assertEqual(todos[0].title, "(ci) — Ready, not queued")

    def test_a_complete_entry_waits_on_nothing(self):
        self.assertEqual(plan.waits_on(plan.todo_entries(TODO)[0]), [])

    def test_an_unvalidated_design_blocks(self):
        self.assertEqual(plan.waits_on(plan.todo_entries(TODO)[1]), ["design approval"])

    def test_empty_fields_block_and_each_open_question_is_listed(self):
        self.assertEqual(
            plan.waits_on(plan.todo_entries(TODO)[2]),
            ["User value", "Done when", "open question: which unit?", "open question: rounded how?"],
        )

    def test_debt_entries_carry_id_date_title_and_where(self):
        debt = plan.debt_entries(DEBT)[0]
        self.assertEqual((debt.id, debt.date, debt.title, debt.where), ("DEBT-005", "2026-10-04", "a queued observation", "`scripts/merge.py:12`"))

    def test_only_rooted_paths_are_checked_and_patterns_are_not_paths(self):
        where = plan.debt_entries(DEBT)[1].where
        self.assertEqual(plan.missing_paths(where, exists=lambda path: False), ["src/gone.ts"])
        self.assertEqual(plan.missing_paths(where, exists=lambda path: True), [])

    def test_flow_entries_are_found_with_their_title(self):
        flows = plan.flow_entries(FLOW)
        self.assertEqual([(f.id, f.title) for f in flows], [("FLOW-004", "A rule that is not followed")])


class Classification(unittest.TestCase):
    def test_queued_keeps_the_order_and_says_what_each_waits_on(self):
        queued = classified()["queued"]
        self.assertEqual([(ref, waits) for ref, _, waits in queued], [
            ("TODO-002", ["design approval"]),
            ("DEBT-005", []),
            ("TODO-404", ["no such entry"]),
        ])

    def test_ready_blocked_debt_and_flow_exclude_what_is_queued(self):
        buckets = classified()
        self.assertEqual([t.id for t in buckets["ready"]], ["TODO-001"])
        self.assertEqual([t.id for t, _ in buckets["blocked"]], ["TODO-003"])
        self.assertEqual([d.id for d in buckets["debt"]], ["DEBT-003"])
        self.assertEqual([f.id for f in buckets["flow"]], ["FLOW-004"])

    def test_a_queued_flow_entry_is_ready(self):
        buckets = plan.classify(["FLOW-004"], [], [], plan.flow_entries(FLOW))
        self.assertEqual([(ref, waits) for ref, _, waits in buckets["queued"]], [("FLOW-004", [])])
        self.assertEqual(buckets["flow"], [])


class QueueWrittenOnce(unittest.TestCase):
    """The queue is not edited when an entry ships: its file is deleted, and that is what says so."""

    def test_a_queued_entry_whose_file_was_deleted_has_shipped(self):
        queued = classified(deleted=["TODO-404"])["queued"]
        self.assertEqual(queued[2], ("TODO-404", None, ["shipped"]))

    def test_a_queued_reference_that_never_had_a_file_is_no_entry(self):
        self.assertEqual(classified()["queued"][2][2], ["no such entry"])

    def test_what_remains_is_everything_not_shipped_in_order(self):
        self.assertEqual(plan.remaining(classified(deleted=["TODO-404"])["queued"]), ["TODO-002", "DEBT-005"])

    def test_the_report_counts_what_remains_and_names_what_shipped(self):
        text = plan.render(classified(deleted=["TODO-404"]), [], exists=lambda path: True)
        self.assertIn("Queued (docs/work/queue.md, in order; 2 of 3 remaining):", text)
        self.assertIn("3. TODO-404 — shipped", text)


class PullRequests(unittest.TestCase):
    def test_checks_are_summarised_worst_first(self):
        self.assertEqual(plan.checks_state([]), "no checks")
        self.assertEqual(plan.checks_state([{"status": "COMPLETED", "conclusion": "SUCCESS"}]), "green")
        self.assertEqual(plan.checks_state([{"status": "IN_PROGRESS"}, {"conclusion": "SUCCESS"}]), "running")
        self.assertEqual(
            plan.checks_state([{"status": "IN_PROGRESS"}, {"name": "backend", "conclusion": "FAILURE"}]),
            "failing (backend)",
        )

    def test_a_finished_check_that_did_not_pass_is_never_green(self):
        for conclusion in ("CANCELLED", "TIMED_OUT", "ACTION_REQUIRED", "STARTUP_FAILURE"):
            self.assertEqual(plan.checks_state([{"name": "ci", "conclusion": conclusion}]), "failing (ci)")
        self.assertEqual(plan.checks_state([{"context": "codecov/patch", "state": "FAILURE"}]), "failing (codecov/patch)")

    def test_github_that_cannot_be_asked_returns_none(self):
        for error in (OSError("no gh"), subprocess.CalledProcessError(1, "gh"), subprocess.TimeoutExpired("gh", 20)):
            with mock.patch.object(plan.subprocess, "run", side_effect=error):
                self.assertIsNone(plan.open_pull_requests())

    def test_open_pull_requests_are_returned_as_github_gives_them(self):
        answer = mock.Mock(stdout='[{"number": 7, "title": "t", "headRefName": "b", "statusCheckRollup": []}]')
        with mock.patch.object(plan.subprocess, "run", return_value=answer):
            self.assertEqual(plan.open_pull_requests()[0]["number"], 7)


class Close(unittest.TestCase):
    FILES = ("docs/work/todo/TODO-002.md", "docs/work/debt/DEBT-005.md")

    def exists(self, path):
        return path in self.FILES

    def test_closing_entries_names_the_files_to_delete(self):
        self.assertEqual(plan.close(["TODO-002", "DEBT-005"], self.exists), list(self.FILES))

    def test_an_unknown_entry_stops_the_whole_closure(self):
        with self.assertRaisesRegex(plan.NoSuchEntry, "TODO-404: no such entry"):
            plan.close(["TODO-002", "TODO-404"], self.exists)

    def test_an_entry_named_twice_is_refused(self):
        with self.assertRaisesRegex(plan.NoSuchEntry, "TODO-002: no such entry"):
            plan.close(["TODO-002", "TODO-002"], self.exists)

    def test_a_reference_that_is_not_an_entry_id_is_refused(self):
        with self.assertRaisesRegex(plan.NoSuchEntry, "gh#12: not an entry id"):
            plan.close(["gh#12"], self.exists)


class NextId(unittest.TestCase):
    def test_the_next_id_follows_the_highest_ever_given(self):
        names = ["DEBT-041.md", "docs/work/debt/DEBT-057.md", "DEBT-043.md"]
        self.assertEqual(plan.next_id("DEBT", names), "DEBT-058")

    def test_the_ids_given_before_the_move_are_never_given_again(self):
        self.assertEqual(plan.next_id("TODO", ["TODO-004.md"]), f"TODO-{plan.ID_FLOORS['TODO'] + 1:03d}")

    def test_another_kind_s_files_do_not_count(self):
        self.assertEqual(plan.next_id("FLOW", ["DEBT-099.md"]), f"FLOW-{plan.ID_FLOORS['FLOW'] + 1:03d}")


class NewEntry(unittest.TestCase):
    def test_a_debt_entry_is_dated_and_carries_its_lines(self):
        path, text = plan.new_entry("DEBT", " an odd thing ", "DEBT-041", "2026-10-11")
        self.assertEqual(path, "docs/work/debt/DEBT-041.md")
        self.assertEqual(text.splitlines()[0], "# 2026-10-11 — DEBT-041 — an odd thing")
        self.assertEqual(plan.debt_entries(text)[0].id, "DEBT-041")
        for line in ("**Found by:**", "**Where:**", "**Observation:**"):
            self.assertIn(line, text)

    def test_a_todo_and_a_flow_entry_carry_theirs(self):
        path, text = plan.new_entry("TODO", "(fleet) — A title", "TODO-006", "2026-10-11")
        self.assertEqual(path, "docs/work/todo/TODO-006.md")
        self.assertEqual(plan.waits_on(plan.todo_entries(text)[0])[:2], ["User value", "Done when"])
        path, text = plan.new_entry("FLOW", "A title", "FLOW-017", "2026-10-11")
        self.assertEqual(path, "docs/work/flow/FLOW-017.md")
        self.assertEqual(plan.flow_entries(text)[0].title, "A title")

    def test_a_title_on_several_lines_or_empty_is_refused(self):
        for title in ("", "  ", "two\nlines"):
            with self.assertRaises(ValueError):
                plan.new_entry("FLOW", title, "FLOW-017", "2026-10-11")


class CommandLine(unittest.TestCase):
    def test_an_unknown_subcommand_is_refused_not_answered_with_the_report(self):
        with mock.patch.object(plan.sys, "stderr"):
            self.assertEqual(plan.main(["bogus"]), 2)
            self.assertEqual(plan.main(["close"]), 2)
            self.assertEqual(plan.main(["next-id", "BUG"]), 2)
            self.assertEqual(plan.main(["new", "bug", "a title"]), 2)


class Render(unittest.TestCase):
    def test_the_report_names_every_bucket_and_stale_paths(self):
        pulls = [{"number": 12, "title": "docs: x", "headRefName": "docs/x", "statusCheckRollup": [{"conclusion": "SUCCESS"}]}]
        text = plan.render(classified(), pulls, exists=lambda path: False, queue_notes=["Bundle: A with B"])
        for expected in (
            "1. TODO-002 — (frontend) — Queued, waits on a design — waits on: design approval",
            "2. DEBT-005 — a queued observation — ready",
            "3. TODO-404 — waits on: no such entry",
            "Notes of the queue:\n  Bundle: A with B",
            "- TODO-001 — (ci) — Ready, not queued",
            "- TODO-003 — (backend) — Blocked, not queued — waits on: User value; Done when",
            "- DEBT-003 (2026-06-07) — an observation on a file that is gone — path gone: src/gone.ts",
            "- FLOW-004 — A rule that is not followed",
            "- gh#12 — docs: x (docs/x) — green",
        ):
            self.assertIn(expected, text)

    def test_an_unreachable_github_is_unknown_never_empty(self):
        self.assertIn("Open pull requests: unknown", plan.render(classified(), None, exists=lambda path: True))
        self.assertIn("Open pull requests: none", plan.render(classified(), [], exists=lambda path: True))


if __name__ == "__main__":
    unittest.main()
