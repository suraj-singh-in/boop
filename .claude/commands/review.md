---
description: Review recent commits for quality, scope and consistency with the docs
---

Review the last 5 task commits (or the range in $ARGUMENTS, e.g. `HEAD~10..HEAD`).

1. `git log --oneline -n 5` and `git show --stat` for each.
2. Read the diffs. Check against CLAUDE.md §5, `CONVENTIONS.md`, and the requirement IDs each task references.
3. Look for cross-task problems a single-task review misses: duplicated helpers, inconsistent naming, types defined outside `sayai-core` that cross IPC, error codes not in the enum, tests that don't assert behaviour, UI not using tokens/components, anything that logs user text or keys.
4. Fix small issues directly (one commit: `review: <summary>`). For bigger issues, add new tasks to `tasks.md` right after the current position (IDs like `T-034a`) with owner and Accept.
5. Run `bash scripts/check.sh`.
6. Append a `review` line to `progress.log` and report findings in ≤ 8 bullets.
