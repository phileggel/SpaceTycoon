# Git hooks

Once per clone:

```bash
git config core.hooksPath .githooks
```

| Hook               | Refuses                                                                                                                        |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------ |
| `pre-commit`       | a commit on `main`, or one that fails `scripts/check.py --fast`                                                                |
| `commit-msg`       | a title without a known type, over 72 characters or ending with a period; a body over 5 lines; a `Co-Authored-By` line         |
| `pre-push`         | a branch's first push whose reviews have not run; a push that fails the full suite (the format checks alone for Markdown only) |
| `pre-merge-commit` | a merge commit                                                                                                                 |

A hook that refuses is never bypassed: fix what it prints, then run the command again.
`just check-full` gives the full report.
