# SayAI

**Local-first voice-to-text and AI desktop assistant.**
Product and engineering blueprint · v1.1 · 3 December 2026

SayAI is a desktop app for system-wide dictation, notes, transcription and AI-assisted writing. You hold a hotkey, speak, let go, and clean text appears wherever your cursor is. Speech recognition runs **on your machine** by default. SayAI looks at your hardware, recommends a speech model that fits, and downloads it to a folder you choose. If you'd rather use an online service, you can connect one through a single common provider layer. AI features (clean-up, summaries, action items, rewrites) are optional and work with a local model through Ollama or with your own Claude API key.

> **Status:** specification + agent build kit. No application code exists yet. Building starts from [`tasks.md`](tasks.md).

---

## What's in this repository

| File | Purpose |
|---|---|
| [`docs/spec.md`](docs/spec.md) | Full product and functional specification |
| [`docs/PRD.md`](docs/PRD.md) | MVP scope, personas, user stories, acceptance criteria |
| [`docs/UI_SPEC.md`](docs/UI_SPEC.md) | Screens, states, components and how to sync them from Figma |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | System design, crates, processes, data flows |
| [`docs/MODEL_STRATEGY.md`](docs/MODEL_STRATEGY.md) | Hardware profiling, model catalogue, recommendation algorithm |
| [`docs/API_CONTRACTS.md`](docs/API_CONTRACTS.md) | TypeScript + Rust contracts, IPC commands and events |
| [`docs/DATA_MODEL.md`](docs/DATA_MODEL.md) | SQLite schema, migrations, retention |
| [`docs/SECURITY_PRIVACY.md`](docs/SECURITY_PRIVACY.md) | Threat model, secrets, Local-only enforcement |
| [`docs/ROADMAP.md`](docs/ROADMAP.md) | Phased delivery plan |
| [`docs/TEST_PLAN.md`](docs/TEST_PLAN.md) | Test strategy and release gates |
| [`docs/DECISIONS.md`](docs/DECISIONS.md) | Architecture decision records |
| [`docs/AGENT_WORKFLOW.md`](docs/AGENT_WORKFLOW.md) | **How to run the Claude Code + aider build loop (start here)** |
| [`tasks.md`](tasks.md) | The build backlog: small tasks, owner, files, acceptance test |
| [`CLAUDE.md`](CLAUDE.md) | Instructions Claude Code reads automatically (planner/reviewer role) |
| [`CONVENTIONS.md`](CONVENTIONS.md) | Coding rules the local model (via aider) must follow |
| [`.aider.conf.yml`](.aider.conf.yml) | aider configured for the local worker model (gpt-oss:20b via Ollama) |
| [`.claude/`](.claude/) | Claude Code permissions and slash commands (`/next-task`, `/review`, `/figma-sync`, `/status`) |
| [`scripts/`](scripts/) | `setup-windows.ps1` (prerequisites), `delegate.sh` (hand a task to the local model), `check.sh` (all tests) |
| [`model-catalogue/catalogue.v1.json`](model-catalogue/catalogue.v1.json) | Seed speech-model catalogue (hashes filled by a script task) |

## Product principles

1. **Local-first, not local-only.** Local processing is the default whenever a suitable model is installed. Cloud providers are opt-in and always visibly labelled.
2. **One capture pipeline.** Dictation, notes, captions and voice commands share the same audio capture, buffering, VAD and session engine.
3. **Provider-neutral contracts.** UI features use normalized interfaces, never provider SDKs directly.
4. **User control.** Users choose models, storage locations, retention, hotkeys and whether audio may leave the device.
5. **Useful before magical.** Reliable capture, insertion and recovery come before a broad agent feature set.

## MVP in one paragraph

A user installs SayAI on Windows, sees what hardware they have and which speech model is recommended (and why), picks a download folder such as `D:\models\sayai`, downloads and verifies the model, picks a microphone, holds a hotkey to dictate into any app, and finds every transcript in a searchable history. They can start a **Note** session that records a longer stretch of speech into a timestamped note. They can optionally switch speech recognition to an online provider through the **OpenAI-compatible speech layer** (OpenAI, Groq or a self-hosted server), and run AI actions (clean up, summarize, action items, rewrite, outline) on any transcript with a **local Ollama model** or **their own Claude API key**.

## Stack

- **Desktop shell:** Tauri 2 + Rust (Windows 10/11 first; macOS and Linux kept buildable).
- **UI:** React + TypeScript + Vite + Tailwind CSS, design tokens taken from Figma.
- **Local speech-to-text:** whisper.cpp through the `whisper-rs` crate (CPU + Vulkan; CUDA optional).
- **Online speech-to-text:** one adapter for OpenAI-compatible `/v1/audio/transcriptions` endpoints, with presets.
- **AI text actions:** Anthropic Messages API (user's key) and OpenAI-compatible chat endpoints (Ollama, LM Studio, llama.cpp server).
- **Storage:** SQLite (+ FTS5 for search) with numbered migrations; API keys in Windows Credential Manager via the `keyring` crate.
- **Audio:** `cpal` capture, `rubato` resampling, bounded ring buffer, energy-based VAD (Silero VAD later).
- **Packaging:** Tauri bundler (NSIS/MSI on Windows).

## Developer quick start (Windows)

```powershell
# 1. Prerequisites (Rust, Node, pnpm, LLVM, CMake, Vulkan SDK, Git, Ollama, aider)
powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1

# 2. Start Claude Code in the repo and let it drive the build
claude
> /status
> /next-task
```

The full procedure, including Figma access and how the local model is used, is in [`docs/AGENT_WORKFLOW.md`](docs/AGENT_WORKFLOW.md).

## Non-goals for the MVP

No always-on recording, no silent audio upload, no autonomous shell or app control, no meeting bot, no account or cloud sync, no model fine-tuning, and no promise of insertion into protected or elevated windows. See [`docs/PRD.md`](docs/PRD.md).
