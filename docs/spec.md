# SayAI — Product Specification

**Version:** 1.1
**Date:** 2026-12-03
**Status:** Baseline for MVP implementation
**Category:** Local-first desktop voice interface and AI assistant

**Changes from v1.0:** Windows is the first target platform. Notes mode, one online speech-to-text adapter (OpenAI-compatible), a local AI provider (OpenAI-compatible chat, e.g. Ollama) and optional "Auto-polish" moved into the MVP. Requirements now have IDs that `tasks.md` refers to.

---

## 1. Summary

SayAI turns speech into text and useful work. The core experience is system-wide dictation: the user holds a hotkey, speaks, releases, and SayAI transcribes the audio and inserts clean text at the cursor in whatever app is focused. The same capture mechanism powers **notes** (longer recordings turned into timestamped notes), later **live captions**, and later **voice commands**.

SayAI stands out through:

- **Hardware-aware model recommendations** that explain themselves.
- **A model manager** that downloads to a folder the user chooses and verifies every file.
- **Local inference by default**, with online speech providers available through one common, provider-neutral layer.
- **AI actions that are separate from speech recognition**, using a local model or the user's own Claude key.

**Product promise:** speak naturally; choose where your audio is processed; keep control of your models, data and workflow.

## 2. Goals and success criteria

### 2.1 Product goals

- G1. Dictation as convenient as a keyboard shortcut, across common desktop apps.
- G2. Local speech recognition that non-ML users can set up in minutes.
- G3. Model recommendations based on measured device capability, not marketing labels.
- G4. Install, switch, update and remove models without reinstalling SayAI.
- G5. Online transcription as an explicit alternative, through one stable interface.
- G6. One capture/session mechanism for dictation, notes and (later) captions and commands.
- G7. AI processing that is optional and independent of speech recognition.

### 2.2 MVP success metrics

| ID | Metric | Target |
|---|---|---|
| M1 | Time from fresh install to first successful local dictation on a supported machine | ≤ 10 minutes, excluding model download time |
| M2 | Capture-to-insertion success across the supported-app test matrix | ≥ 95% |
| M3 | Network calls made by STT/AI providers while Local-only mode is on | 0 (verified by test instrumentation) |
| M4 | Model downloads that end in a corrupt "installed" state after interruption | 0 |
| M5 | Recovery from mic disconnect, inference failure, interrupted download | App stays usable, actionable message shown |
| M6 | Latency | Measured and reported per hardware tier; no universal promise before benchmarking |

## 3. Target users

1. **Knowledge worker:** writes emails, documents, chat messages and notes; wants fast hands-free dictation.
2. **Developer / technical user:** wants to choose models, use a custom model folder and configure API providers. (This includes the project's own developer, whose laptop is the first reference machine: Ryzen 7 4800H, 16 GB RAM, RTX 3050 Laptop 4 GB.)
3. **Privacy-conscious user:** wants offline transcription and clear control over retention and network access.
4. **Student / researcher:** records thoughts and lectures and turns transcripts into structured notes.
5. **Accessibility-driven user:** relies on speech input and configurable interaction.

## 4. Product principles

- Local-first by default; cloud is opt-in and always visible.
- One capture engine; many destinations and workflows.
- Speech-to-text and language-model processing are separate capabilities.
- A recommendation must explain its trade-offs and confidence.
- No destructive or networked action without user intent and confirmation.
- The user must always know when the microphone is active.
- Degrade gracefully: if the preferred model or provider is unavailable, explain why and offer alternatives.

## 5. Scope

### 5.1 P0 — MVP (required)

| ID | Capability |
|---|---|
| P0-01 | Onboarding: local vs online explained in plain language; microphone permission and test |
| P0-02 | Hardware inspection: OS, CPU, cores, RAM (total/available), GPU name/vendor/VRAM where discoverable, acceleration backends, free disk at model folder |
| P0-03 | Curated, versioned model catalogue with size, languages, license, source, runtime, resource class, checksum |
| P0-04 | Recommendation engine: feasibility filter, ranking, reasons, warnings, confidence, user override |
| P0-05 | Model manager: custom folder, disk preflight, download progress, cancel, retry/resume, SHA-256 verification, activate, delete (with confirmation) |
| P0-06 | Local STT provider using whisper.cpp (CPU; Vulkan GPU where available) |
| P0-07 | Common SpeechProvider interface + registry, so online providers plug in without UI/capture changes |
| P0-08 | **Online STT adapter for OpenAI-compatible transcription APIs**, with presets (OpenAI, Groq, Custom URL) and a clear cloud indicator |
| P0-09 | Microphone selection, live input meter, test recording |
| P0-10 | Global push-to-talk hotkey (hold-to-talk) and toggle mode; configurable binding |
| P0-11 | Capture lifecycle: idle → starting → capturing → finalizing → processing → inserting/saved → completed / cancelled / failed |
| P0-12 | Text insertion into the focused app: clipboard-paste with snapshot/restore, typing fallback, "Copy instead" fallback; no duplicate insertion |
| P0-13 | Basic local text normalization (trim, spacing, capitalization of first letter); raw transcript always preserved |
| P0-14 | **Auto-polish (off by default):** after transcription, run the selected AI provider's "cleanup" action before insertion; respects Local-only |
| P0-15 | History: list, full-text search, view, edit, copy, delete one, delete all; export TXT / Markdown / JSON / SRT |
| P0-16 | **Notes mode:** start/stop a long capture; audio chunked by VAD/time windows; timestamped transcript saved as a note; user can add a title and typed notes |
| P0-17 | AI providers: Anthropic Claude (user's API key) and OpenAI-compatible chat (Ollama default URL); keys in OS credential vault |
| P0-18 | AI actions on any transcript or note: Clean up, Summarize, Action items, Rewrite (with instruction), Outline, Custom prompt; result shown beside source, never silently replaces it |
| P0-19 | Settings: privacy (Local-only, retention), hotkeys, audio device, language, default STT provider/model, default AI provider/model, model folder |
| P0-20 | Local-only mode enforced in the Rust service layer |
| P0-21 | Compact capture overlay window, visible while recording even when the main window is hidden; system tray icon with state |

### 5.2 P1 — next, after MVP is stable

- Live captions window (partial/final segments, always-on-top option).
- "Ask SayAI": hold a second hotkey, ask a question by voice, get an AI answer in a panel.
- Audio file import and batch transcription.
- Personal dictionary / custom vocabulary (used as the whisper initial prompt and in Auto-polish).
- Snippets (voice shortcuts that expand to saved text) and per-app writing styles.
- Silero VAD; speaker labels if a suitable runtime is validated.
- Additional online STT adapters with native streaming (e.g. Deepgram, AssemblyAI) after legal/pricing review.
- macOS and Linux polish and installers.

### 5.3 P2 — later

- Voice command router with allowlisted intents and confirmation gates.
- Meeting mode with explicit consent indicators and system-audio source selection.
- Context-aware actions (selected text in the active app as input).
- Plugin/tool system with permission scopes.
- Cross-device sync, only if privacy and encryption design justify it.

## 6. Explicit non-goals for the MVP

- No hidden or automatic recording.
- No automatic upload of microphone audio.
- No autonomous computer control or shell execution.
- No meeting bot.
- No account, cloud sync or hosted transcript service.
- No promise of insertion into protected, elevated (admin), secure or sandboxed fields.
- No training or fine-tuning on user data.
- No model weights bundled in the installer.

## 7. Core user journeys

### 7.1 First launch and model setup

1. User installs and opens SayAI. No account is requested.
2. Onboarding screen 1: what SayAI does; "Your voice stays on this computer unless you choose an online provider."
3. Screen 2: microphone permission and selection, with a live level meter and 3-second test.
4. Screen 3: SayAI scans hardware (locally, nothing uploaded) and shows a summary: CPU, RAM, GPU + VRAM, free disk, with "unknown" where detection failed.
5. Screen 4: recommendation card: one recommended model plus alternatives labelled **Faster**, **More accurate**, **Smaller**, **English-only**. Each shows size, resource class, "why recommended" and warnings. A secondary option, "Use an online provider instead", is always available.
6. User picks a destination folder (suggested default: `X:\SayAI\models` on the roomiest non-system drive, e.g. `D:\SayAI\models`, else `%LOCALAPPDATA%\SayAI\models` — ADR-016; changeable any time in Settings). SayAI checks that it is writable and has enough space.
7. User reviews size, source host, license and checksum status, then starts the download.
8. Progress shows percentage, speed, remaining size, cancel. Interrupted downloads resume when the server supports it.
9. After verification, the model is activated and a test dictation is offered ("Hold Caps Lock and say: 'SayAI is ready'").
10. Screen 5: hotkey confirmation and a short tip on hold-to-talk vs toggle.

### 7.2 Push-to-talk dictation

1. User focuses a text field in another app.
2. User holds the hotkey. The overlay appears with recording state, level meter, elapsed time and provider badge (**Local** or **Cloud · Groq**, for example).
3. User speaks and releases the key.
4. Audio is finalized; VAD trims leading/trailing silence with padding so speech is not cut.
5. The selected STT provider transcribes.
6. Local normalization runs. If Auto-polish is on, the cleanup action runs through the selected AI provider (and is skipped with a notice if Local-only blocks a cloud AI provider).
7. SayAI inserts the text into the focused app and saves the transcript to history.
8. The overlay briefly shows "Inserted" with Undo-friendly hint, "Copy" and "Open in history".

Hold time under 300 ms is treated as an accidental tap and cancelled. Toggle mode (press once to start, again to stop) is available in Settings.

### 7.3 Online speech provider

1. User opens Settings → Speech → Providers → Add online provider.
2. User picks a preset (OpenAI, Groq, Custom) and enters an API key and, for Custom, a base URL and model name.
3. SayAI shows exactly what is sent (the recorded audio of each session), to whom, and links the provider's policy.
4. User runs a connection test (a short silent or sample clip).
5. User chooses the provider as default or per-session from the overlay/provider picker.
6. All UI shows a cloud badge while that provider is in use.
7. If the provider fails, SayAI offers Retry or "Transcribe locally instead". It never switches silently in either direction.

### 7.4 Notes

1. User clicks **New note** (or presses the Notes hotkey). The overlay shows "Note · recording".
2. Audio is cut into segments at pauses (VAD) or every 30 s at most, and each segment is transcribed as it completes. Segments appear in the note with timestamps.
3. User can type their own notes alongside, and pause/resume.
4. On Stop, the note is saved with title (editable; default "Note — 3 Dec 2026, 09:14").
5. User runs AI actions (Summarize, Action items, Outline…). Results appear in a side panel and can be inserted into the note or copied.
6. Only transcript text is sent to an AI provider, never audio.

### 7.5 AI actions

1. From a history item or note, user picks an action.
2. If no AI provider is configured, an inline setup offers Ollama (auto-detects `http://127.0.0.1:11434`) or Claude (API key).
3. The result streams into a panel beside the original. Buttons: Copy, Replace edited text (with preview), Insert into note, Discard.
4. Each result records provider, model and token usage (when returned).

## 8. Functional requirements

### FR-01 Hardware inspection
- Collect hardware facts through OS APIs, with best-effort GPU detection (DXGI on Windows for adapter name and dedicated video memory; NVML when an NVIDIA driver is present).
- Distinguish **unknown** from zero/unavailable. Never serialize unknown as `0`.
- Record scan time and the evidence/source for each fact.
- GPU detection failure is not proof that no GPU exists.
- Show users which facts influenced the recommendation.

### FR-02 Model catalogue
- Each entry: stable ID, display name, runtime, task, languages, artifact variants, quantization, download URL, exact size in bytes, SHA-256, license, source URL, resource class, minimum RAM/VRAM estimates, caveats.
- Catalogue is versioned separately from the app and bundled with it; remote updates (P1) must be signature-verified.

### FR-03 Recommendation
- Rank by feasibility first, then quality/latency fit and user preference.
- Never recommend a model needing more memory or disk than available without a clear warning.
- Show at least one safe recommendation and alternatives when available.
- Allow override. Explain every recommendation in plain language.

### FR-04 Model lifecycle
- User-selected model root; validate existence, permissions, free space.
- Download to `<root>/.partial/<artifact>.partial`, verify SHA-256, then atomically rename into `<root>/<runtime>/<artifact-file>`.
- Resume with HTTP Range only when the server supports it and the ETag matches.
- Prevent deleting the active model. Track states: available, queued, downloading, verifying, installed, failed, missing (file removed outside the app), incompatible.
- On startup, re-check that installed files still exist (missing → prompt to re-download or relocate).

### FR-05 Audio capture
- Enumerate input devices; follow default-device changes.
- Capture at the device's native rate; resample to 16 kHz mono f32 for whisper.cpp at the provider boundary.
- Bounded buffers with explicit overflow behaviour (drop oldest + warning event). Never unbounded growth.
- Handle unplug, permission revocation, sleep/resume and stream errors.

### FR-06 Session engine
- start, pause (notes only), stop, cancel, status. Stop and cancel are idempotent.
- Session ID (UUID v7) and monotonic timestamps.
- Publishes partial/final transcript events and state changes.
- Independent of any specific provider.

### FR-07 Speech providers
- Registry + common interface. Capabilities declare streaming, partial results, timestamps, language detection, diarization, offline, cancellation.
- Local provider: whisper.cpp via `whisper-rs`, one model loaded at a time, loaded lazily and kept warm (configurable unload after idle).
- **OpenAI-compatible provider:** `POST {baseUrl}/audio/transcriptions` (multipart: `file` as 16 kHz mono WAV, `model`, optional `language`, `prompt`, `response_format=verbose_json` when supported, falling back to `json`). Presets fill base URL and default model; Custom allows any compatible server.
- Provider failures map to normalized error codes.

### FR-08 Text insertion
- Insert only after finalization (streaming insertion is P2).
- Default method: clipboard snapshot → set text → send Ctrl+V → wait → restore the snapshot only if the clipboard still holds SayAI's text.
- Fallback: simulated typing (for short texts) when paste is unsupported; final fallback: "Copied — press Ctrl+V".
- Idempotency token per session prevents double insertion on retry or repeated hotkey events.
- Detect when the focused window belongs to SayAI itself and do not insert there.

### FR-09 History and notes
- Store transcript text, segments, language, provider/model, processing location, timestamps and edited text.
- Store audio only when the user explicitly enables audio retention.
- Full-text search (SQLite FTS5) over transcripts and notes.
- Delete one, delete all, retention policies (keep forever / 30 days / 7 days / don't keep history).
- Export TXT, Markdown, JSON; SRT/VTT when timestamps exist.

### FR-10 AI providers and actions
- AIProvider interface separate from SpeechProvider.
- Anthropic adapter: Messages API, streaming, user-supplied key, configurable model ID (defaults: `claude-haiku-5-5` for Clean up/Auto-polish, `claude-sonnet-5-5` for the rest; editable).
- OpenAI-compatible chat adapter: `POST {baseUrl}/chat/completions` with streaming; default base URL `http://127.0.0.1:11434/v1` (Ollama); model list from `GET {baseUrl}/models`.
- Text-only input. Preview before replacing. Record provider, model, token usage.
- Action prompts are versioned templates in the app, not user-invisible magic; Custom prompt lets the user write their own.

## 9. UX specification (summary)

Full details in [`UI_SPEC.md`](UI_SPEC.md). Main surfaces:

- **Capture overlay** (small always-on-top pill): state, level, timer, provider badge, cancel hint.
- **Main window** with sidebar: Home (recent + quick start), History, Notes, Models, Settings.
- **Onboarding** wizard (5 steps).
- **Model setup / Models page:** recommendation card, catalogue list, installed models, download queue.
- **Transcript / Note editor** with AI action panel.
- **Tray icon** reflecting idle/recording/processing/error.

Every async surface defines loading, empty, success, warning, error and offline states. Recording state never relies on colour alone (icon + text + animation).

### Accessibility
- Full keyboard navigation; visible focus; screen-reader labels.
- Configurable shortcuts.
- Respect OS reduced-motion and high-contrast settings.
- Minimum text contrast WCAG 2.2 AA.

## 10. Model recommendation policy (summary)

Two stages: **feasibility** (OS/runtime/arch, disk with margin, conservative memory budget) then **ranking** (language fit, latency fit, quality prior, headroom, user preference). Unknown hardware lowers confidence; it never produces invented numbers. After install, an optional benchmark measures real-time factor locally and refines future suggestions. Details in [`MODEL_STRATEGY.md`](MODEL_STRATEGY.md).

## 11. Privacy and trust

- Local-only mode blocks online STT and online AI at the Rust service boundary (not just the UI).
- Each online request results from an explicit provider selection and is disclosed in the UI.
- API keys live in Windows Credential Manager (macOS Keychain / Linux Secret Service later); never in SQLite, logs, config files or exports.
- Dictation audio retention is off by default.
- Logs exclude raw audio, transcripts, prompts and keys by default.
- Each session records which provider processed it and where.
- Downloads show source, license and checksum status.

Details in [`SECURITY_PRIVACY.md`](SECURITY_PRIVACY.md).

## 12. Reliability and performance

- The capture thread never blocks on inference, disk or IPC.
- Bounded queues with defined overflow behaviour.
- Inference off the UI thread, cancellable where the runtime permits.
- Crash during download never registers a corrupt model; crash during transcription never corrupts history (SQLite WAL + transactions).
- Measured: time to final text, real-time factor, model load time, peak memory, insertion success.

## 13. Platforms

| Platform | MVP status |
|---|---|
| Windows 10/11 x64 | **Primary.** Full test matrix, installer |
| macOS (Apple Silicon) | Keep code buildable; platform adapters stubbed behind traits; polished in P1 |
| Linux x64 | Keep code buildable; X11 first; Wayland insertion limitations documented |

Mic capture, global hotkeys, accessibility permissions and insertion differ per OS and live behind platform traits from day one.

## 14. MVP release checklist

- [x] Fresh install and onboarding work without an account. _(onboarding T-065..T-068, no account anywhere; installer run on a clean profile is HUMAN (T-095))_
- [x] Hardware scan completes or degrades with clear unknowns. _(T-032/T-033/T-066)_
- [x] Custom model folder works (including a different drive such as `D:`). _(in daily use at D:\SayAI\models)_
- [x] Download is verified and survives interruption. _(T-036 resume + SHA-256 tests; PRIV-05)_
- [x] Local transcription works with the network disabled. _(PRIV-01 suite; Wi-Fi-off manual run is T-H04)_
- [~] Push-to-talk inserts into Notepad, VS Code, Chrome (Gmail/Docs text areas), Word, Slack/Teams desktop. _(deferred to HUMAN T-H04: Notepad/Chrome used by the developer; Word and Slack/Teams not yet checked)_
- [x] Recording state is always visible. _(PRIV-06)_
- [x] Notes mode records ≥ 30 minutes without memory growth beyond the bound. _(T-088 accelerated 30-min test)_
- [x] Online STT adapter works with at least one preset and is blocked in Local-only mode. _(T-052 contract tests against a mock server; PRIV-01. No live key used)_
- [x] Claude and Ollama AI actions work; keys are stored only in the credential vault. _(Ollama verified live 2026-12-05 (gemma2:2b clean-up); Claude by T-083 mock-server tests; PRIV-04)_
- [x] History search, edit, export and delete work. _(T-070/T-071 tests; verified in the app)_
- [x] Automated tests cover duplicate hotkeys, device loss, provider timeout, partial download and Local-only blocking. _(settings/hotkey tests, T-093, T-085, T-036, PRIV-01)_
