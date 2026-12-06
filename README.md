# Boop

**Speak, and it types. Private, on-device dictation for your desktop.**

Hold a hotkey, speak, let go, and clean text appears wherever your cursor is: email, chat, code editor, any app. Speech recognition runs **on your computer** by default. Boop checks your hardware, recommends a speech model that fits, and downloads it to a folder you choose. Online providers and AI features are optional, and always clearly labelled when anything leaves your machine.

[![Watch the 20-second Boop launch video](docs/media/boop-launch.jpg)](docs/media/boop-launch.mp4)

<p align="center"><a href="docs/media/boop-launch.mp4"><b>▶ Watch the 20-second video</b></a> · <a href="https://github.com/suraj-singh-in/boop/releases/latest"><b>⬇ Download for Windows / macOS</b></a></p>

> **Status:** v0.1.0. Windows 10/11 is the main platform. macOS support is written but not yet tested on real hardware (see [Platforms](#platforms)).

---

## What it does

- **Dictate anywhere.** Hold a hotkey (Caps Lock by default) or press to toggle; the text is pasted into the app you were using, and your clipboard is restored.
- **Mini bar.** A small, translucent bar stays on screen. Hover it to start a dictation or a note with the mouse; a Stop button ends it.
- **Notes.** Record a longer stretch of speech into a note. When it's ready, Boop opens it for you (can be turned off).
- **History.** Every transcript is saved locally and searchable, with audio playback and segments.
- **Fast local speech engines.**
  - Whisper (whisper.cpp) with GPU acceleration through Vulkan on Windows and Metal on Apple Silicon.
  - Parakeet TDT 0.6B on the CPU, about 4× faster than Whisper Base on the CPU, for English and 24 other European languages.
  - **Hinglish:** choose Hinglish and Boop offers a 148 MB model made for Hindi-English speech ([Oriserve Whisper-Hindi2Hinglish-Swift](https://huggingface.co/Oriserve/Whisper-Hindi2Hinglish-Swift)), which writes Roman script the way you type in chats. On our test set it makes about half the mistakes of standard Whisper.
- **The right model for your PC.** A hardware scan (CPU, RAM, GPU, disk) leads to a recommended model with the reasons, a speed test, and verified, resumable downloads.
- **Cleaner text.** Filler words are removed, and custom words (names, jargon) are spelled the way you want.
- **Optional AI.** Clean up, summarize, list action items or rewrite, using a local model through **Ollama** or your own API key.
  - Setup can install Ollama for you and suggests a model sized for your PC.
  - API keys are stored in the system's credential store (Windows Credential Manager or the macOS Keychain), never in files.
- **Optional online speech.** OpenAI-compatible transcription providers (OpenAI, Groq, or a self-hosted server).
- **Privacy controls.**
  - Local-only mode blocks every online call.
  - Retention settings decide how long history is kept.
  - No telemetry.
- **English and Hindi interface**, sound cues, light and dark themes, start with Windows, and tray controls.

## Install

Every run of the **installers** workflow publishes a release with the installers that built. Get the newest from [**Releases › Latest**](https://github.com/suraj-singh-in/boop/releases/latest).

**Windows:** download `Boop_<version>_x64-setup.exe` and run it. Builds aren't code-signed yet, so Windows SmartScreen will warn you; choose **More info › Run anyway**.

**macOS:** download the `.dmg` for your Mac (`aarch64` = Apple Silicon, `x64` = Intel). It isn't signed yet, so right-click the app and choose **Open** the first time. Then allow Boop under **System Settings › Privacy & Security** for the **Microphone** and **Accessibility** (needed for the hotkey and for pasting).

On first launch, onboarding walks you through: microphone check, hardware scan, model choice and download, optional AI setup, and a practice dictation.

## Run it locally (developers)

Prerequisites: Rust (stable), Node 22+, pnpm, and on Windows the VS 2022 Build Tools, CMake, LLVM and the Vulkan SDK. `scripts/setup-windows.ps1` installs them.

```powershell
pnpm install

# UI only, in a browser, with a mock backend: http://localhost:1420
pnpm -C apps/desktop dev

# The desktop app in dev mode (dictation uses a fixed test sentence)
pnpm -C apps/desktop tauri dev

# Real speech recognition on the CPU
pnpm -C apps/desktop tauri dev -- --features whisper

# Release build with GPU (Vulkan) + Parakeet, no installer
scripts\vulkan-env.bat pnpm -C apps/desktop tauri build --features vulkan --no-bundle
```

Tests and lint (the same gate CI and the agents use):

```bash
bash scripts/check.sh
```

## Build installers

| Platform | Command | Output |
|---|---|---|
| Windows (.exe + .msi) | `scripts\build-installer.bat` | `<target>\release\bundle\nsis\` and `…\msi\` |
| macOS (.dmg), on a Mac | `bash scripts/build-mac.sh` (add `universal` for Intel + Apple Silicon) | `target/<target>/release/bundle/dmg/` |
| Both, on GitHub | Actions › **installers** › Run workflow, or push a `v*` tag | A GitHub Release (published even if one platform fails) |

Signing, notarisation, the updater and winget are covered in [`docs/RELEASING.md`](docs/RELEASING.md).

## Platforms

| | Windows 10/11 | macOS 11+ | Linux |
|---|---|---|---|
| Dictation, hotkeys, pasting | ✅ | Implemented, untested on hardware | Planned |
| GPU speech | Vulkan | Metal | Planned |
| Installer | NSIS / MSI | DMG | Planned |

Details and the remaining Mac checks: [`docs/PLATFORM.md`](docs/PLATFORM.md).

## How it's built

- **Desktop shell:** Tauri 2 + Rust.
- **UI:** React 19 + TypeScript + Vite + Tailwind, with English and Hindi text in a typed dictionary.
- **Speech:**
  - whisper.cpp through `whisper-rs`.
  - Parakeet through sherpa-onnx.
  - An OpenAI-compatible adapter for online providers.
  - A neural voice-activity gate (Earshot) that skips clips with no speech.
- **Audio:** `cpal` capture, `rubato` resampling.
- **Storage:** SQLite with FTS5 search and numbered migrations; secrets go to the OS credential store.
- **Workspace crates:** `sayai-core` (pure domain logic), `sayai-audio`, `sayai-stt`, `sayai-ai`, `sayai-models`, `sayai-store`, `sayai-platform`, plus the app in `apps/desktop`.

### Documentation

| File | Purpose |
|---|---|
| [`docs/spec.md`](docs/spec.md) | Product and functional specification |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | System design, crates, data flows |
| [`docs/MODEL_STRATEGY.md`](docs/MODEL_STRATEGY.md) | Hardware profiling, model catalogue, recommendations |
| [`docs/SECURITY_PRIVACY.md`](docs/SECURITY_PRIVACY.md) | Threat model, secrets, Local-only enforcement |
| [`docs/DECISIONS.md`](docs/DECISIONS.md) | Architecture decision records |
| [`docs/PLATFORM.md`](docs/PLATFORM.md) | Windows/macOS platform differences |
| [`docs/RELEASING.md`](docs/RELEASING.md) | Installers, signing, updates |
| [`docs/user/`](docs/user/) | User guide, privacy, troubleshooting |
| [`tasks.md`](tasks.md) · [`docs/AGENT_WORKFLOW.md`](docs/AGENT_WORKFLOW.md) | Build backlog and the Claude Code workflow used to build it |

## Privacy in one paragraph

Audio is recorded only while you hold the hotkey or run a note. It is transcribed on your machine unless you choose an online provider, and every online provider is labelled as such and blocked entirely in Local-only mode. Transcripts stay in a local database. No analytics or telemetry are collected. See [`docs/user/privacy.md`](docs/user/privacy.md).
