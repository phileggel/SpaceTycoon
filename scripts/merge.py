#!/usr/bin/env python3
"""Auto-rebase + fast-forward merge the current feature branch into a target branch.

Atomic "task done" shortcut: pull the target, rebase the branch onto it,
FF-merge into the target, push, and delete the feature branch both locally
and on origin. Fails fast with a clear recovery hint at any step that can't
proceed cleanly (rebase conflict, divergent push, dirty tree, etc.).

The merge guard: the branch must be the head of an open pull request whose
checks have all run and passed on the very commit that is checked out — an
unpushed commit is refused.

One issue lands as one commit: a fix pushed after the first push is a
`fixup!` commit (`git commit --fixup <sha>`), and the rebase folds it into the
commit it names. Only `fixup!` is supported: `squash!` / `amend!` commits are
refused, and so is a `fixup!` that names no commit of the branch. A folded branch
lands as a commit GitHub never saw, so the pull request shows as closed: the
script comments on it with the commit it landed as. Folding
leaves the tree as CI tested it; when the target moved, the rebased tree is
new, and the pre-push hook runs the full suite on it before the target is
pushed.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import NoReturn

if os.environ.get("NO_COLOR"):
    RED = GREEN = BLUE = NC = ""
else:
    RED = "\033[0;31m"
    GREEN = "\033[0;32m"
    BLUE = "\033[0;34m"
    NC = "\033[0m"


def git(*args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(["git", *args], capture_output=True, text=True, check=check)


def fail(msg: str, *recovery_lines: str) -> NoReturn:
    print(f"{RED}❌ {msg}{NC}", file=sys.stderr)
    for line in recovery_lines:
        print(f"{BLUE}   {line}{NC}", file=sys.stderr)
    sys.exit(1)


def _git_dir() -> Path:
    return Path(git("rev-parse", "--git-dir").stdout.strip())


def _rebase_in_progress() -> bool:
    """True if a rebase was started but not yet finished or aborted."""
    gdir = _git_dir()
    return (gdir / "rebase-merge").is_dir() or (gdir / "rebase-apply").is_dir()


PASSING = {"SUCCESS", "NEUTRAL", "SKIPPED"}


def _check_passed(check: dict) -> bool:
    """A check run passes on its conclusion, a commit status on its state."""
    if "conclusion" in check:
        return check.get("status") == "COMPLETED" and check.get("conclusion") in PASSING
    return check.get("state") == "SUCCESS"


def _check_key(check: dict) -> tuple[str, str]:
    return (
        check.get("workflowName") or "",
        check.get("name") or check.get("context") or "?",
    )


def _started(check: dict) -> str:
    """When a run started; one not started yet (queued) counts as the newest."""
    started = check.get("startedAt") or ""
    return "9999" if not started or started.startswith("0001-") else started


def _run_id(check: dict) -> str | None:
    """The workflow run a check belongs to, read from its link; None for a status."""
    found = re.search(r"/actions/runs/(\d+)", check.get("detailsUrl") or "")
    return found[1] if found else None


def _in_cancelled_run(check: dict, checks: list[dict]) -> bool:
    """Cancelled itself, or failed in a run that was: a job that sums up the others runs
    even then, and reads their cancellation as a failure (#100)."""
    if check.get("conclusion") == "CANCELLED":
        return True
    run = _run_id(check)
    return (
        check.get("conclusion") == "FAILURE"
        and run is not None
        and any(
            other.get("conclusion") == "CANCELLED" and _run_id(other) == run
            for other in checks
        )
    )


def _superseded(check: dict, checks: list[dict]) -> bool:
    """A check of a cancelled run with a newer run of the same check: a pull request run
    again on the same commit (its body edited) cancels the run already going, and the
    newer run is the one that counts (DEBT-055). A failure in a run that went to its end
    is never superseded."""
    return _in_cancelled_run(check, checks) and any(
        other is not check
        and _check_key(other) == _check_key(check)
        and _started(other) > _started(check)
        for other in checks
    )


def failing_checks(checks: list[dict]) -> list[str]:
    """The names of the checks that did not pass, superseded runs aside."""
    return sorted(
        c.get("name") or c.get("context") or "?"
        for c in checks
        if not _check_passed(c) and not _superseded(c, checks)
    )


def landed_comment(target: str, sha: str) -> str:
    """What the pull request says once its folded commit landed (FLOW-007)."""
    return (
        f"Landed on `{target}` as {sha}. `just merge` folded the fixup commits, "
        "so GitHub shows this pull request as closed rather than merged."
    )


def refuse_unless_green(branch: str) -> int:
    """Refuse the merge unless `branch` heads an open pull request with every check
    green; return the pull request's number."""
    try:
        result = subprocess.run(
            [
                "gh",
                "pr",
                "view",
                branch,
                "--json",
                "number,state,headRefOid,statusCheckRollup",
            ],
            capture_output=True,
            text=True,
            check=False,
            timeout=60,
        )
    except FileNotFoundError:
        fail("gh is not installed — the merge guard cannot read the checks.")
    except subprocess.TimeoutExpired:
        fail("gh pr view did not answer within 60 s — is GitHub reachable?")
    if result.returncode != 0:
        stderr = (result.stderr or "").strip()
        if "no pull requests found" in stderr.lower():
            fail(
                f"No pull request found for `{branch}`.",
                "Every change lands through a pull request: git push, then gh pr create.",
            )
        fail(
            f"gh could not read the pull request for `{branch}`.",
            f"detail: {stderr.splitlines()[-1] if stderr else '(no stderr captured)'}",
            "Check: gh auth status",
        )
    try:
        pull = json.loads(result.stdout)
    except json.JSONDecodeError:
        fail("gh pr view returned output that is not JSON — cannot read the checks.")
    if pull.get("state") != "OPEN":
        fail(f"The pull request for `{branch}` is {pull.get('state')}, not open.")
    if pull.get("headRefOid") != git("rev-parse", "HEAD").stdout.strip():
        fail(
            f"Local `{branch}` is not the commit the pull request tested.",
            "Push it and wait for the checks: git push, then gh pr checks --watch",
        )
    checks = pull.get("statusCheckRollup") or []
    if not checks:
        fail(
            f"No check has run on the pull request for `{branch}`.",
            "Wait for CI: gh pr checks --watch",
        )
    not_green = failing_checks(checks)
    if not_green:
        fail(
            f"Checks not green on `{branch}`: {', '.join(not_green)}.",
            "Wait for CI or fix the failure: gh pr checks --watch",
        )
    return pull["number"]


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "-t",
        "--target",
        default="main",
        help="Target branch to merge into (default: main).",
    )
    args = parser.parse_args()
    target = args.target

    branch = git("rev-parse", "--abbrev-ref", "HEAD").stdout.strip()

    # Pre-flight 1 — not already on the target.
    if branch == target:
        fail(
            f"Already on {target} — nothing to merge.",
            f"Run from a feature branch (not {target}).",
        )

    # Pre-flight 2 — clean working tree (both staged and unstaged).
    if (
        git("diff", "--quiet", check=False).returncode != 0
        or git("diff", "--cached", "--quiet", check=False).returncode != 0
    ):
        fail(
            "Working tree has uncommitted changes.",
            "Commit or stash them, then re-run.",
        )

    # Pre-flight 3 — no rebase in progress (from a previous interrupted run).
    if _rebase_in_progress():
        fail(
            "A rebase is already in progress in this repo.",
            "Finish or abandon it first:",
            "  git rebase --continue   # after resolving conflicts",
            "  git rebase --abort      # to abandon",
            "Then re-run.",
        )

    # Pre-flight 4 — target branch exists locally.
    if git("rev-parse", "--verify", "--quiet", target, check=False).returncode != 0:
        fail(
            f"Target branch {target} does not exist locally.",
            f"Create or fetch it: git fetch origin {target}:{target}",
        )

    # Pre-flight 5 — feature branch's origin is not ahead of local.
    # merge.py deletes `origin/<branch>` at Step 5; if origin has commits we
    # don't have locally (someone else force-pushed, or we never pulled), those
    # commits vanish silently. Refuse and surface a clear recovery path. The
    # check is skipped when origin/<branch> doesn't exist (branch never
    # pushed) — there's nothing to lose in that case.
    has_origin_branch = (
        git(
            "rev-parse", "--verify", "--quiet", f"origin/{branch}", check=False
        ).returncode
        == 0
    )
    if has_origin_branch:
        # Fetch first so the ahead/behind count reflects the actual remote
        # state, not the cached refs from the last fetch. Quiet on success.
        fetch = git("fetch", "--quiet", "origin", branch, check=False)
        if fetch.returncode != 0:
            fail(
                f"Could not fetch origin/{branch}.",
                "Origin is unreachable or the branch was deleted server-side.",
                f"Investigate: git fetch origin {branch}",
            )
        # Count commits on origin that are NOT in local. Non-zero means
        # origin has unique commits we would discard. Fail closed if the
        # count itself fails — silently passing here defeats Pre-flight 5's
        # entire purpose (preventing silent data loss at Step 5).
        ahead = git("rev-list", "--count", f"{branch}..origin/{branch}", check=False)
        if ahead.returncode != 0:
            fail(
                f"Could not compare {branch} with origin/{branch}.",
                f"Investigate: git rev-list --count {branch}..origin/{branch}",
            )
        count = ahead.stdout.strip()
        if count != "0":
            fail(
                f"origin/{branch} has {count} commit(s) not in local {branch}.",
                f"merge would delete origin/{branch} at Step 5 and lose those commits.",
                f"  git pull --ff-only origin {branch}    # incorporate them",
                f"  git pull --rebase origin {branch}     # if local has also diverged",
                "Never force-push. If an earlier `just merge` already folded this branch and",
                "only its push failed, finish with the recovery that run printed.",
                "Then re-run merge.",
            )

    has_origin_target = (
        git(
            "rev-parse", "--verify", "--quiet", f"origin/{target}", check=False
        ).returncode
        == 0
    )

    # Pre-flight 6 — only `fixup!` commits are folded.
    subjects = git("log", "--format=%s", f"{target}..{branch}").stdout.splitlines()
    unsupported = [t for t in subjects if t.startswith(("squash! ", "amend! "))]
    if unsupported:
        fail(
            f"`{branch}` carries squash!/amend! commits; only fixup! commits are folded.",
            f"first: {unsupported[0]}",
            "Carry the change as `git commit --fixup <sha>` instead, then re-run.",
        )

    folds = any(t.startswith("fixup! ") for t in subjects)

    # Pre-flight 7 — the pull request is open and green (skip only when the
    # repository has no remote at all).
    pull_number = None
    if git("remote", "get-url", "origin", check=False).returncode == 0:
        pull_number = refuse_unless_green(branch)

    # Step 1 — sync local target with origin (skip if no GitHub remote).
    result = git("checkout", target, check=False)
    if result.returncode != 0:
        detail = result.stderr.strip() or "(no stderr captured)"
        fail(
            f"Could not checkout `{target}`.",
            f"detail: {detail}",
            "Common causes: untracked files conflict, uncommitted changes. Inspect: git status",
        )
    if has_origin_target:
        result = git("pull", "--ff-only", "--quiet", "origin", target, check=False)
        if result.returncode != 0:
            fail(
                f"Could not fast-forward pull origin/{target}.",
                f"Local {target} has diverged from origin/{target}, or origin is unreachable.",
                f"Investigate: git fetch origin {target} && git log {target}..origin/{target}",
            )
    else:
        print(
            f"{BLUE}ℹ No origin/{target} remote — skipping pull.{NC}",
            file=sys.stderr,
        )

    # Step 2 — rebase the feature branch onto the (now-current) target, folding
    # every `fixup!` commit into the commit it names.
    # On conflict, abort the rebase to restore the branch to its pre-rebase
    # state — `just merge` must stay "soft": never leave the user's branch in
    # a half-rewritten state. Conflict resolution is the user's job; we just
    # report cleanly and let them rebase manually.
    result = git("checkout", branch, check=False)
    if result.returncode != 0:
        detail = result.stderr.strip() or "(no stderr captured)"
        fail(
            f"Could not checkout `{branch}`.",
            f"detail: {detail}",
            "Inspect: git status",
        )
    result = subprocess.run(
        ["git", "rebase", "--interactive", "--autosquash", target],
        capture_output=True,
        text=True,
        check=False,
        env={**os.environ, "GIT_SEQUENCE_EDITOR": "true", "GIT_EDITOR": "true"},
    )
    if result.returncode != 0:
        rebase_stderr = (result.stderr or "").strip().splitlines()
        rebase_detail = rebase_stderr[-1] if rebase_stderr else "(no stderr captured)"
        if not _rebase_in_progress():
            fail(
                f"Cannot merge `{branch}` into `{target}`: the rebase did not start.",
                f"detail: {rebase_detail}",
            )
        abort_result = git("rebase", "--abort", check=False)
        if abort_result.returncode != 0:
            # Abort itself failed — branch is in a mid-rebase state, we can't
            # promise restoration. Override the standard recovery message.
            abort_detail = abort_result.stderr.strip() or "(no stderr captured)"
            fail(
                f"Cannot merge `{branch}` into `{target}`: rebase has conflicts AND `git rebase --abort` failed.",
                f"abort stderr: {abort_detail}",
                "Branch is mid-rebase. Inspect `git status`, then `git rebase --abort` or `--continue` manually.",
            )
        else:
            fail(
                f"Cannot merge `{branch}` into `{target}`: rebase has conflicts.",
                "Branch was restored to its original state (no rewrite).",
                f"detail: {rebase_detail}",
                "Resolve manually and re-run:",
                f"  git rebase -i --autosquash {target}    # walk through the conflicts",
                "  # ...fix conflicting files, then git add + git rebase --continue",
                "  just merge              # finishes the merge",
            )

    # A `fixup!` still present names no commit of the branch: it would land on
    # the target under that title.
    leftover = [
        t
        for t in git("log", "--format=%s", f"{target}..{branch}").stdout.splitlines()
        if t.startswith("fixup! ")
    ]
    if leftover:
        fail(
            f"`{branch}` carries a fixup that names no commit of the branch: {leftover[0]}",
            "Nothing was merged. Give it a real title or fold it by hand:",
            f"  git rebase -i {target}",
        )

    # Step 3 — fast-forward merge target onto the rebased branch.
    # After step 2 this is guaranteed to FF; we still pass --ff-only for safety.
    result = git("checkout", target, check=False)
    if result.returncode != 0:
        detail = result.stderr.strip() or "(no stderr captured)"
        fail(
            f"Could not checkout `{target}` after rebase.",
            f"detail: {detail}",
            f"Rebase of `{branch}` onto `{target}` succeeded locally — only the checkout failed.",
            f"Manually: git checkout {target} && git merge --ff-only {branch}",
        )
    result = git("merge", "--ff-only", branch, check=False)
    if result.returncode != 0:
        # Defensive — should be unreachable after a successful rebase.
        fail(
            f"Unexpected: FF-merge of `{branch}` into `{target}` failed after rebase.",
            f"This should be unreachable after a successful rebase — `{target}` likely moved.",
            f"Inspect: git log {target}..{branch} && git status",
            "If target moved, re-run `just merge` — the second pass catches the new state.",
        )

    # Step 4 — push target to origin (skip if no GitHub remote).
    if has_origin_target:
        result = git("push", "origin", target, check=False)
        if result.returncode != 0:
            fail(
                f"Could not push {target} to origin/{target}.",
                f"Local `{target}` already contains the FF-merged feature branch — only the push failed.",
                "Origin probably moved while merging. Reconcile and retry:",
                f"  git fetch origin {target}",
                f"  git rebase origin/{target}",
                f"  git push origin {target}",
            )
        # A folded branch lands as a commit GitHub never saw: say where it went, by
        # number, before the branch is deleted. A failure here merges all the same.
        if folds and pull_number is not None:
            sha = git("rev-parse", "--short", "HEAD").stdout.strip()
            try:
                commented = (
                    subprocess.run(
                        [
                            "gh",
                            "pr",
                            "comment",
                            str(pull_number),
                            "--body",
                            landed_comment(target, sha),
                        ],
                        capture_output=True,
                        text=True,
                        check=False,
                        timeout=60,
                    ).returncode
                    == 0
                )
            except (FileNotFoundError, subprocess.TimeoutExpired):
                commented = False
            if not commented:
                print(
                    f"{BLUE}ℹ Could not comment on #{pull_number}; landed as {sha}.{NC}",
                    file=sys.stderr,
                )

    # Step 5 — delete the remote feature branch (if it exists).
    # Restores the "atomic shortcut" property: one command cleans up both
    # local and remote feature branches. Also removes the upstream reference
    # so Step 6's `git branch -d` falls back to the "merged-in-HEAD" check
    # (which passes after Step 3's FF-merge) instead of the stricter
    # "merged-in-upstream" check that would refuse if the feature branch was
    # ahead of its origin counterpart.
    #
    # Failure modes we distinguish:
    #   - Remote ref doesn't exist (race: someone else deleted it). Benign,
    #     fall through to local cleanup as if it had never been there.
    #   - Protected branch / pre-receive hook declined. The user needs to
    #     know — partial state on the remote, fix-forward required.
    #   - Network / auth failure. Same surface as the protected case.
    remote_state = "skipped"  # one of: skipped, deleted, gone, failed
    if has_origin_target:
        has_origin_branch = (
            git(
                "rev-parse", "--verify", "--quiet", f"origin/{branch}", check=False
            ).returncode
            == 0
        )
        if has_origin_branch:
            result = git("push", "--delete", "origin", branch, check=False)
            if result.returncode == 0:
                remote_state = "deleted"
            elif "remote ref does not exist" in (result.stderr or "").lower():
                remote_state = "gone"  # race — already removed elsewhere
            else:
                remote_state = "failed"
                stderr_excerpt = (result.stderr or "").strip().splitlines()
                detail = stderr_excerpt[-1] if stderr_excerpt else "no stderr"
                print(
                    f"{RED}❌ Failed to delete origin/{branch}: {detail}{NC}",
                    file=sys.stderr,
                )
                print(
                    f"{BLUE}   Retry manually once unblocked: "
                    f"git push --delete origin {branch}{NC}",
                    file=sys.stderr,
                )

    # Step 6 — delete the local branch.
    result = git("branch", "-d", branch, check=False)
    if result.returncode != 0:
        fail(
            f"Could not delete local branch {branch}.",
            "The branch is merged into target, but git refused the delete —",
            f"most likely a stale upstream config. Inspect: git branch -vv | grep {branch}",
            f"Confirm the merge: git log {target}..{branch}",
            f"Force-delete if confirmed: git branch -D {branch}",
        )

    # Compose an accurate success summary. Each segment reflects observed state,
    # not assumed state — important because Step 5's failure path leaves the
    # remote branch behind and the user must see that in the success line.
    parts = ["local"]
    if remote_state == "deleted":
        parts.append("remote")
    elif remote_state == "failed":
        parts.append("remote delete failed — see above")
    suffix = ", pushed" if has_origin_target else ""
    print(
        f"{GREEN}✅ {branch} rebased + merged into {target}{suffix}, "
        f"and deleted ({' + '.join(parts)}).{NC}",
        file=sys.stderr,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
