# FLOW-007 — A pull request with a fixup shows as "Closed", not "Merged"

- Kind: quality (the record)
- Observed: `just merge` folds `fixup!` commits and fast-forwards `main`, so the commit
  that lands is not the one GitHub saw. gh#20, gh#21 and gh#22 show "Closed" although
  their work is on `main`; only pull requests without a fixup show "Merged".
- Proposal: after the autosquash, `merge.py` comments on the pull request with the
  commit it landed as, so the record says where the work went. (Pushing the squashed
  branch first would need the force-push the rules forbid.)
- Costs: a few lines in `merge.py` and its tests. Protects: the pull request list as a
  truthful history.

**User value:** none directly — the pull request list says where each piece of work landed.

**Done when:** after a merge that folded `fixup!` commits, `merge.py` comments on the pull request with the commit it landed as; tested in `scripts/tests/`.
