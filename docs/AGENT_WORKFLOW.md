# Agent workflow — building SayAI with Claude Code + a local model

This is the guide for **you, the developer**. It explains how the build runs with as little of your time as possible.

## 1. Who does what

| Role | Tool | Does |
|---|---|---|
| Lead engineer | **Claude Code** (your Claude subscription) | Reads the docs, picks tasks, writes precise instructions for the worker, reviews every diff, runs tests, commits, does the hard platform work, keeps `tasks.md` and `progress.log` up to date |
| Worker | **gpt-oss:20b in Ollama, driven by aider** (free, on your laptop) | Small, well-specified tasks: pure Rust functions with tests, SQL, repositories, React components, scripts |
| You | — | One-time setup, Figma sign-in, recording 4 short audio clips, trying the app in real apps, entering optional API keys in the app |

Claude Code calls aider through `scripts/delegate.sh`, like any other command-line tool. Aider only talks to your local Ollama, so no Anthropic API key is needed, and your subscription is used only by Claude Code itself.

```
tasks.md ──► Claude Code ──(LOCAL task)──► scripts/delegate.sh ──► aider ──► Ollama (gpt-oss:20b)
                 ▲  │                                  │
                 │  └──(CLAUDE task: does it itself)   ▼
                 │                          accept test (cargo/pnpm)
                 └──── reviews diff, commits, logs ◄───┘
```

## 2. One-time setup (about an hour, mostly downloads)

1. **Unzip** this pack to `D:\projects\sayai` (any folder without spaces is fine).
2. **Run the setup script** in PowerShell from that folder:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
   ```
   It checks and offers to install: VS 2022 C++ Build Tools, Git, CMake, LLVM, Vulkan SDK (optional), Rust, Node + pnpm, Ollama, aider. It sets `OLLAMA_CONTEXT_LENGTH=8192`, `OLLAMA_KEEP_ALIVE=2m`, `LIBCLANG_PATH`, `SAYAI_TEST_MODEL_DIR`; downloads two small whisper test models to `D:\models\sayai\whisper`; pulls `gpt-oss:20b` if missing; and makes the first git commit. Add `-Yes` to accept everything.
3. **Close and reopen** your terminal, and **restart Ollama** (tray icon → Quit, then start it again).
4. **Connect Figma** (one-time sign-in):
   ```powershell
   cd D:\projects\sayai
   claude mcp add --transport http figma https://mcp.figma.com/mcp
   claude
   ```
   In Claude Code type `/mcp`, choose **figma → Authenticate**, allow access in the browser. If Claude later says it can't read the community file, open it in Figma, click **Duplicate to your drafts**, and paste the new link into the chat.
5. **Record the 4 audio clips** listed in `tasks.md` T-H03 (Audacity: Project rate 16000 Hz, mono, export WAV 16-bit) into `tests\fixtures\`. You can do this later; Claude will remind you when a task needs them.

## 3. Running the build

Open the project and start Claude Code:

```powershell
cd D:\projects\sayai
claude
```

Then use these commands:

| Command | What happens |
|---|---|
| `/status` | Where things stand, what's next, what's waiting for you |
| `/autopilot` | Works through tasks on its own (default 8 tasks per run; `/autopilot 15` for more), then reports |
| `/next-task` | Exactly one task, then stops |
| `/review` | Quality review of the last 5 commits |
| `/figma-sync` | Re-reads Figma and updates tokens/screen map |

The first time Claude runs a new kind of command, Claude Code may ask for permission. The common ones are pre-approved in `.claude/settings.json` (tests, builds, git add/commit, delegate script); `git push`, `git reset --hard`, `rm -rf` and reading `.env` are blocked.

**Typical rhythm:** start `/autopilot` in the morning or evening, let it run, read its report, do any HUMAN items it lists, run `/autopilot` again.

## 4. What to expect

- **Speed.** A LOCAL task takes about 3–15 minutes (worker writes code at a few words per second, then tests compile). A CLAUDE task varies. Expect roughly 5–15 tasks per `/autopilot` run.
- **Escalations.** Some LOCAL tasks will fail 3 times and Claude will finish them itself. That's by design. `/status` shows the ratio; if escalations exceed ~40%, tell Claude to re-label more tasks as CLAUDE or split them smaller.
- **Your laptop.** While the worker runs, RAM is nearly full (gpt-oss:20b uses ~13 GB). Close Chrome and other heavy apps; plug in; use a cooling pad for long runs. The delegate script unloads the model before compiling, so builds don't fight the model for memory.
- **Subscription usage.** Claude Code uses your plan's limits for planning, reviewing and CLAUDE tasks. If you hit a limit, the run pauses; everything is saved in git, `tasks.md` and `progress.log`, so the next session continues where it stopped.

## 5. Stepping in

- To change priorities, just tell Claude in the chat ("do T-060 next", "skip notes for now").
- To see what the worker did: `.sayai-agent/logs/T-NNN-attemptN-aider.log`.
- To undo the last task: `git revert HEAD` (safe), then tell Claude.
- If the laptop is too slow with the worker: ask Claude to use `--model ollama_chat/gemma4:12b` (pull it first: `ollama pull gemma4:12b`) or to treat more tasks as CLAUDE.
- If a RAM upgrade to 32 GB happens: pull a stronger mixture-of-experts coding model and change `model:` in `.aider.conf.yml` and the default in `scripts/delegate.sh`; you can also raise `num_ctx` to 16384 in `.aider.model.settings.yml`.

## 6. Your HUMAN tasks at a glance

| ID | When | What |
|---|---|---|
| T-H01 | Now | Run `scripts\setup-windows.ps1` |
| T-H02 | Now | Figma sign-in in Claude Code |
| T-H03 | Before Phase 2 ends | Record 4 short WAV clips |
| T-H04 | Phase 2 and 5 | Try dictation in Notepad, VS Code, Chrome, Word, Slack/Teams, elevated Notepad; note results |
| T-H05 | Optional, Phase 5 | Create a Groq/OpenAI key and enter it **in SayAI's Settings**, never in a file |
| T-H06 | Optional, Phase 7 | Enter a Claude API key in SayAI's Settings (for the app's AI features; separate from your Claude Code subscription) |

## 7. Troubleshooting

| Problem | Fix |
|---|---|
| `delegate.sh`: "Ollama is not reachable" | Start the Ollama app; check `ollama list` |
| aider edits wrong files | Claude restores them automatically; if it keeps happening, the message lists too many files — tasks get split |
| Worker timeouts (30 min) | Model too slow for that task: Claude escalates. Check nothing else is using RAM |
| `cargo` fails building whisper-rs: libclang not found | `setx LIBCLANG_PATH "C:\Program Files\LLVM\bin"`, reopen terminal |
| whisper Vulkan build fails | Install the Vulkan SDK, reopen terminal; or stay on CPU for now (ADR-011) |
| Tauri build: WebView2 missing | Windows 11 has it; on Windows 10 install the Evergreen WebView2 runtime |
| Claude says Figma file not accessible | Duplicate the community file to your drafts and give Claude the new link |
