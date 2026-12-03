---
description: Do the next task from tasks.md (delegating LOCAL tasks to the local worker)
---

Follow CLAUDE.md §2 and §3 for exactly ONE task:

1. `git status`, `tail -n 60 progress.log`, `git log --oneline -n 10`.
2. Pick the first task in `tasks.md` marked `[ ]` whose dependencies are done and whose owner is not HUMAN. $ARGUMENTS (if a task ID is given here, do that task instead).
3. Mark it `[~]`.
4. If owner is LOCAL: write `.sayai-agent/msg/T-NNN.md` (CLAUDE.md §4.1 template), add any dependency it needs yourself, then run `bash scripts/delegate.sh T-NNN --accept "<Accept command>" --msg-file .sayai-agent/msg/T-NNN.md <files>`. Retry up to 2 times with `--retry` and a sharper message; then escalate.
   If owner is CLAUDE: implement it yourself.
5. Run the Accept command, then `bash scripts/check.sh` (use `SKIP_DESKTOP=1` if the desktop crate isn't touched).
6. Review the diff with CLAUDE.md §5. Commit as `T-NNN: <summary>`.
7. Tick `[x]`, append to `progress.log`, and report in 3–5 lines: what was done, who did it (LOCAL attempts / CLAUDE / escalated), what's next.
