---
description: Work through tasks.md on your own until blocked, a HUMAN task is needed, or the task limit is reached
---

Run the `/next-task` procedure repeatedly, following CLAUDE.md.

- Task limit for this run: $ARGUMENTS (default 8 if empty).
- After every 5 completed tasks, run the `/review` procedure before continuing.
- Skip HUMAN tasks; collect them. Continue with any later task that does not depend on them.
- Stop early if: `bash scripts/check.sh` fails and you cannot fix it within the current task; the same task has been escalated and still fails; a decision is irreversible or changes MVP scope; or every remaining task depends on a HUMAN task.
- Do not ask for confirmation between tasks.

When you stop, print a short report:
1. Tasks completed this run (ID, title, LOCAL/CLAUDE/escalated).
2. Current state of `bash scripts/check.sh`.
3. HUMAN tasks waiting, each with the exact steps the developer must take.
4. The next task you would do.
