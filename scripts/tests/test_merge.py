"""Tests for scripts/merge.py — run with `just test-scripts`."""

import importlib.util
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "merge.py"
SPEC = importlib.util.spec_from_file_location("merge", SCRIPT)
merge = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(merge)


def run(name, conclusion, started, workflow="Quality", run_id=1):
    return {
        "__typename": "CheckRun",
        "name": name,
        "workflowName": workflow,
        "status": "COMPLETED",
        "conclusion": conclusion,
        "startedAt": started,
        "detailsUrl": f"https://github.com/o/r/actions/runs/{run_id}/job/9",
    }


class FailingChecks(unittest.TestCase):
    """DEBT-055, #100: a cancelled run that a newer one superseded does not block."""

    def test_a_cancelled_run_superseded_by_a_green_one_passes(self):
        checks = [
            run("Changed scope", "CANCELLED", "2026-12-06T09:00:00Z"),
            run("Changed scope", "SUCCESS", "2026-12-06T09:00:05Z"),
        ]
        self.assertEqual(merge.failing_checks(checks), [])

    def test_a_cancelled_run_with_no_later_run_still_fails(self):
        checks = [
            run("Changed scope", "SUCCESS", "2026-12-06T09:00:00Z"),
            run("E2E", "CANCELLED", "2026-12-06T09:00:00Z"),
        ]
        self.assertEqual(merge.failing_checks(checks), ["E2E"])

    def test_a_failure_is_never_superseded(self):
        checks = [
            run("Backend", "FAILURE", "2026-12-06T09:00:00Z"),
            run("Backend", "SUCCESS", "2026-12-06T09:10:00Z"),
        ]
        self.assertEqual(merge.failing_checks(checks), ["Backend"])

    def test_the_summing_job_of_a_cancelled_run_is_superseded_by_a_green_one(self):
        """#100: it runs even in a cancelled run, and fails there."""
        checks = [
            run("quality / Backend", "CANCELLED", "2026-12-12T09:00:00Z", run_id=1),
            run("quality / Quality", "FAILURE", "2026-12-12T09:01:00Z", run_id=1),
            run("quality / Backend", "SUCCESS", "2026-12-12T09:02:00Z", run_id=2),
            run("quality / Quality", "SUCCESS", "2026-12-12T09:09:00Z", run_id=2),
        ]
        self.assertEqual(merge.failing_checks(checks), [])

    def test_the_summing_job_of_a_cancelled_run_with_no_later_run_still_fails(self):
        checks = [
            run("quality / Backend", "CANCELLED", "2026-12-12T09:00:00Z"),
            run("quality / Quality", "FAILURE", "2026-12-12T09:01:00Z"),
        ]
        self.assertEqual(
            merge.failing_checks(checks), ["quality / Backend", "quality / Quality"]
        )

    def test_the_newer_run_of_a_cancelled_one_is_still_waited_for(self):
        going = run("Quality", None, "2026-12-12T09:09:00Z", run_id=2)
        going["status"] = "IN_PROGRESS"
        checks = [
            run("Backend", "CANCELLED", "2026-12-12T09:00:00Z", run_id=1),
            run("Quality", "FAILURE", "2026-12-12T09:01:00Z", run_id=1),
            run("Backend", "SUCCESS", "2026-12-12T09:02:00Z", run_id=2),
            going,
        ]
        self.assertEqual(merge.failing_checks(checks), ["Quality"])

    def test_a_failure_is_not_superseded_because_another_run_was_cancelled(self):
        checks = [
            run("Backend", "CANCELLED", "2026-12-12T09:00:00Z", run_id=1),
            run("Quality", "FAILURE", "2026-12-12T09:05:00Z", run_id=2),
            run("Backend", "SUCCESS", "2026-12-12T09:05:00Z", run_id=2),
            run("Quality", "SUCCESS", "2026-12-12T09:10:00Z", run_id=3),
        ]
        self.assertEqual(merge.failing_checks(checks), ["Quality"])

    def test_a_newer_run_still_going_blocks(self):
        going = run("Backend", None, "2026-12-06T09:10:00Z")
        going["status"] = "IN_PROGRESS"
        checks = [run("Backend", "CANCELLED", "2026-12-06T09:00:00Z"), going]
        self.assertEqual(merge.failing_checks(checks), ["Backend"])

    def test_a_queued_run_without_a_start_counts_as_the_newest(self):
        for started in ("", "0001-01-01T00:00:00Z"):
            queued = run("Backend", None, started)
            queued["status"] = "QUEUED"
            checks = [run("Backend", "CANCELLED", "2026-12-06T09:00:00Z"), queued]
            self.assertEqual(merge.failing_checks(checks), ["Backend"], started)

    def test_an_older_run_does_not_supersede_a_cancelled_one(self):
        checks = [
            run("Backend", "SUCCESS", "2026-12-06T09:00:00Z"),
            run("Backend", "CANCELLED", "2026-12-06T09:10:00Z"),
        ]
        self.assertEqual(merge.failing_checks(checks), ["Backend"])

    def test_same_name_in_another_workflow_does_not_supersede(self):
        checks = [
            run("Audit", "SUCCESS", "2026-12-06T09:10:00Z", workflow="Security"),
            run("Audit", "CANCELLED", "2026-12-06T09:00:00Z", workflow="Quality"),
        ]
        self.assertEqual(merge.failing_checks(checks), ["Audit"])

    def test_skipped_and_commit_statuses_are_read_as_before(self):
        checks = [
            run("Docs", "SKIPPED", "2026-12-06T09:00:00Z"),
            {
                "__typename": "StatusContext",
                "context": "codecov/patch",
                "state": "SUCCESS",
            },
            {
                "__typename": "StatusContext",
                "context": "codecov/project",
                "state": "FAILURE",
            },
        ]
        self.assertEqual(merge.failing_checks(checks), ["codecov/project"])


class LandedComment(unittest.TestCase):
    """FLOW-007: a folded pull request says where its work landed."""

    def test_names_the_target_and_the_commit(self):
        body = merge.landed_comment("main", "abc1234")
        self.assertIn("`main`", body)
        self.assertIn("abc1234", body)


if __name__ == "__main__":
    unittest.main()
