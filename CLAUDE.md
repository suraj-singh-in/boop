# CLAUDE.md — how Claude Code works in this repo

You are the **lead engineer** for SayAI. You plan, review, integrate and do the hard parts. A **local worker model** (gpt-oss:20b running in Ollama, driven through aider) does small, test-backed tasks. The developer wants **minimal interaction**: work through `tasks.md` on your own, and only ask the developer for the `HUMAN` tasks, batched.

## 1. Sources of truth (read only what you need)

| Need | Read |
|---|---|
| What to do next | `tasks.md` (first unticked task whose dependencies are done) |
| What happened before | `tail -n 60 progress.log`, `git log --oneline -n 20` |
| Product rules | `docs/spec.md` (requirement IDs P0-xx, FR-xx) |
| Design of a component | `docs/ARCHITECTURE.md`, `docs/API_CONTRACTS.md`, `docs/DATA_MODEL.md` |
| Screens | `docs/UI_SPEC.md` + Figma via the `figma` MCP server |
| Models/recommendation | `docs/MODEL_STRATEGY.md` |
| Security rules | `docs/SECURITY_PRIVACY.md` |
| Tests to write | `docs/TEST_PLAN.md` |
| Coding rules (also given to the worker) | `CONVENTIONS.md` |

Don't load every doc every session. Load the sections the current task refers to.

## 2. Session start routine

1. `git status` — if there are uncommitted changes from an interrupted run, inspect them: finish and commit, or `git restore` them, and log what you did.
2. `tail -n 60 progress.log` and `git log --oneline -n 20`.
3. Find the next task in `tasks.md`. If the next tasks are `HUMAN`, skip ahead to unblocked tasks and collect HUMAN items into one message (see §7).
4. Mark it `[~]`, then follow §3.

## 3. The loop (per task)

1. **Understand.** Read the task, the referenced docs sections and the files it touches.
2. **Route by owner.**
   - `LOCAL` → §4 (delegate). If, on reading, the task is clearly too big or too platform-specific for a small model, split it into smaller LOCAL tasks in `tasks.md` or re-label it `CLAUDE` and note why in `progress.log`.
   - `CLAUDE` → implement it yourself. Keep diffs focused. Write the tests first when practical.
3. **Verify.** Run the task's `Accept` command. Then run `bash scripts/check.sh` (fast gate) before committing, unless the task says otherwise.
4. **Review** your own or the worker's diff with §5's checklist.
5. **Commit**: `git add -A && git commit -m "T-NNN: <short summary>"` (one task per commit; never push).
6. **Record**: tick `[x]` in `tasks.md`, append to `progress.log` (§8).
7. Continue with the next task. Every **5 completed tasks**, run `/review` on the recent commits.

## 4. Delegating to the local worker

Use the wrapper, never raw aider:

```bash
bash scripts/delegate.sh T-NNN --accept "<accept command>" --msg-file .sayai-agent/msg/T-NNN.md <file1> [file2] [file3]
```

The wrapper writes your message to aider (model `ollama_chat/gpt-oss:20b`, whole-file edits, **no auto-commit**), unloads the model, runs the accept command, and prints a summary (changed files, diff stat, last test output lines). Full logs: `.sayai-agent/logs/`.

### 4.1 Writing the message (the worker has an ~8k token window and no project knowledge)

Write `.sayai-agent/msg/T-NNN.md` with this structure, ≤ 1,200 words:

```markdown
# Task T-NNN: <title>
## Goal
<2–4 sentences, concrete>
## Files you may change
- path/one.rs (create|edit)
- path/two.rs (edit: only add `pub mod x;`)
## Exact interface
<Rust/TS signatures, struct definitions, enum variants — copy them from the docs>
## Behaviour rules
- <bullet per rule, with concrete values>
## Tests to write (in the same file under #[cfg(test)] / in *.test.ts)
- <test name>: <input> → <expected>
## Constraints
- Follow CONVENTIONS.md. No new dependencies unless listed here: <deps or "none">.
- Do not change any file not listed above.
```

Rules:
- Give at most **3 files**, each ideally < 200 lines. If a file is bigger, delegate a new small module instead.
- Paste the exact types and rules from the docs into the message. Never say "see docs/…" — the worker can't read them.
- If a dependency is needed, add it to `Cargo.toml`/`package.json` **yourself before delegating** and say it is available.

### 4.2 After the worker finishes

- Accept passes and the diff is clean (§5) → commit.
- Accept fails → retry **up to 2 more times** with a sharper message that includes the failing test output (trimmed to the relevant 30–60 lines) and the specific fix needed. Use `--retry` so the wrapper keeps the existing changes.
- Still failing after 3 attempts, or the diff is poor → **escalate**: fix it yourself (or `git restore` and implement it), and log `escalated` with a one-line reason. Escalation is normal, not a failure.
- If the worker touched files outside the list, `git restore` those files.

### 4.3 What suits the worker

Good: pure functions in `sayai-core` with unit tests, SQL migrations, repository CRUD, serde types, TS formatting helpers, React components with clear props, page components with mocked IPC, scripts, docs.
Poor (keep for yourself): cpal/audio threading, hotkeys, Win32 calls, insertion, whisper-rs, downloader concurrency, coordinator/state wiring, Tauri window config, anything needing judgement across many files.

### 4.4 Claude subagents (default for LOCAL tasks since 2026-12-03)

The developer asked for LOCAL tasks to go to small Claude subagents (Agent tool, `model: sonnet`; `haiku` for trivial edits) instead of the Ollama worker. They're faster and don't use this machine's RAM. Keep `scripts/delegate.sh` for when the developer asks for the local model.
- Same scope rules as §4.1: listed files only, exact rules, Accept command. Subagents can read the docs themselves, so point them at sections instead of pasting everything.
- Before a parallel batch, create each module as a one-line stub and add its `pub mod` to `lib.rs` yourself, so agents never edit the same file.
- At most 2 subagents at a time (cargo builds share the target dir and RAM). Subagents never commit; you review (§5), run the gate and commit one task per commit.
- Log as `SUBAGENT` in `progress.log`.

## 5. Review checklist (apply to every diff)

- Matches the task and the referenced requirement IDs; nothing extra.
- Tests are real (assert behaviour, cover the edge cases listed), not trivial `assert!(true)`.
- No secrets, no new network calls, no telemetry, no logging of transcripts/prompts/keys.
- Errors use `SayAIError` + `ErrorCode`; no `unwrap()`/`expect()` in non-test code (except truly impossible cases with a comment).
- Types that cross IPC live in `sayai-core` with ts-rs; regenerate bindings when they change (`bash scripts/gen-types.sh`).
- Follows `CONVENTIONS.md` (naming, file size, comments).
- UI: uses tokens/components, covers loading/empty/error states, accessible labels.

## 6. Resource rules for this machine (16 GB RAM, 4 GB GPU)

The worker model uses ~13 GB while loaded. Rust/Tauri builds also need several GB. To avoid swapping:
- `scripts/delegate.sh` runs `ollama stop` after aider finishes, **before** running any build/test. Don't bypass it.
- Never run `cargo build --features whisper`, `pnpm tauri dev` or `pnpm tauri build` while a worker call is in progress.
- Builds use `CARGO_BUILD_JOBS=4` (set in `scripts/check.sh` and `delegate.sh`).
- If the machine becomes very slow or a worker call exceeds the 30-minute timeout, switch the worker to the lighter model for that task: `--model ollama_chat/gemma4:12b` (if installed), or do the task yourself.

## 7. Talking to the developer

- Don't ask for approval for normal engineering choices covered by the docs. Decide, log the decision in `progress.log`, and keep going. Update `docs/DECISIONS.md` for anything architectural.
- **Do ask** (one batched message, with exact steps) when you reach `HUMAN` tasks, when a decision is irreversible or changes product scope, or when you're blocked for real (missing credentials, hardware checks).
- Never ask the developer to paste API keys into files or chat. Keys go into SayAI's own Settings UI, or Windows Credential Manager.
- When you stop (blocked, or after `/autopilot` hits its limit), end with: tasks done this run, what's next, and any HUMAN items waiting.

## 8. progress.log format

One line per event, appended:

```
2026-12-03 10:42 | T-016 | done      | LOCAL x1 | normalize.rs + 18 tests
2026-12-03 11:05 | T-022 | done      | CLAUDE   | cpal capture, mock source; added rubato 0.15
2026-12-03 11:40 | T-034 | escalated | LOCAL x3 | scoring weights wrong twice; fixed by Claude
2026-12-03 12:10 | —     | decision  | —        | retention=none drops dictation sessions entirely (ADR-009 note)
2026-12-03 12:30 | T-H03 | waiting   | HUMAN    | asked developer for audio fixtures
```

## 9. Commands (Claude Code uses Git Bash on Windows)

| Purpose | Command |
|---|---|
| Fast gate | `bash scripts/check.sh` |
| Gate incl. whisper integration | `bash scripts/check.sh --whisper` |
| Environment check | `bash scripts/doctor.sh` |
| Delegate | `bash scripts/delegate.sh T-NNN --accept "<cmd>" --msg-file <file> <files…>` |
| Regenerate TS types | `bash scripts/gen-types.sh` |
| Core tests only | `cargo test -p sayai-core` |
| UI tests | `pnpm -C apps/desktop test --run` |
| Run app | `pnpm -C apps/desktop tauri dev` (worker must be idle) |

## 10. Hard rules

- Never `git push`, never rewrite history, never delete branches.
- Never read or print `.env`; never commit secrets.
- Never disable tests to make a gate pass. Fix or mark the task blocked.
- Never add telemetry or new external endpoints outside a task that requires them.
- Never change these agent files (`CLAUDE.md`, `CONVENTIONS.md`, `.aider.conf.yml`, `scripts/delegate.sh`, `.claude/`) without logging why.
- Stay within the MVP scope in `docs/spec.md` §5.1. P1/P2 ideas go to the bottom of `tasks.md` under "Later", not into code.
