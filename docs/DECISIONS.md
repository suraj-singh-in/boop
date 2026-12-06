# Architecture Decision Records

Status values: **Accepted**, **Proposed** (to confirm during a spike), **Superseded**.

## ADR-001: Local-first, cloud-optional — Accepted
**Decision:** Local inference is the default whenever a model is installed; cloud use is opt-in and disclosed.
**Reason:** Privacy and control are the main differentiators; cloud helps weak hardware.
**Consequence:** Local-only is enforced below the UI (PolicyGate); provider identity and location are stored per session.

## ADR-002: One capture/session engine — Accepted
**Decision:** Dictation, notes, captions and commands share one capture and session subsystem.
**Reason:** Separate recorders would duplicate device handling, VAD, buffering, permissions and recovery.
**Consequence:** Modes consume session events; they never own the microphone.

## ADR-003: Tauri 2 + Rust + React — Accepted
**Decision:** Tauri 2 shell, Rust core, React/TypeScript UI.
**Reason:** Small native app, strong native boundary, fast UI iteration.
**Trade-off:** Audio, hotkeys and insertion are platform-specific and proven early (Phase 0 spike). Electron stays a fallback only if native integration blocks the schedule.

## ADR-004: whisper.cpp via whisper-rs, in-process — Accepted
**Decision:** First local runtime is whisper.cpp through the `whisper-rs` crate, running in-process on a dedicated thread.
**Reason:** Cross-platform, CPU + GPU backends, quantized models, active project.
**Trade-off:** A native crash would take down the app. Revisit a worker subprocess if crashes appear in testing.

## ADR-005: Separate STT and AI providers — Accepted
**Decision:** `SpeechProvider` and `AiProvider` are separate traits and registries.
**Reason:** Different inputs, privacy implications, latency and cost. Claude is a text provider in this design, not speech recognition.
**Consequence:** Any STT can combine with any AI provider (or none).

## ADR-006: SQLite + OS credential vault — Accepted
**Decision:** SQLite (WAL, FTS5) for metadata/history; `keyring` crate for secrets.
**Consequence:** Secrets never touch the DB; vault unavailability blocks saving keys rather than falling back to plaintext.

## ADR-007: Explainable heuristics + local benchmark — Accepted
**Decision:** Feasibility filter → weighted ranking → optional benchmark refinement.
**Reason:** Hardware labels don't predict performance reliably.
**Consequence:** Confidence and unknowns are shown; no fake precision.

## ADR-008: OpenAI-compatible APIs as the "common layer" for online STT and local/remote chat — Accepted
**Decision:** The MVP's online speech provider is a single adapter for OpenAI-compatible `/audio/transcriptions` endpoints with presets (OpenAI, Groq, Custom). The local/self-hosted AI provider is a single adapter for OpenAI-compatible `/chat/completions` (Ollama by default).
**Reason:** Many services and local servers implement these shapes, so one adapter covers many providers, and adding one is configuration, not code.
**Trade-off:** Provider-specific features (native streaming, diarization) need dedicated adapters later. Presets must be re-verified as providers change.

## ADR-009: Notes mode, online STT and local AI in the MVP — Accepted
**Decision:** Moved from P1 to P0.
**Reason:** The product owner's MVP explicitly includes "connect with online model" and "take notes". With ADR-008 they are each one adapter on existing infrastructure.
**Consequence:** Live captions stay P1; the MVP still ships one capture engine.

## ADR-010: Windows first — Accepted
**Decision:** Windows 10/11 x64 is the only fully supported MVP platform; macOS/Linux stay buildable behind platform traits.
**Reason:** The developer's machine is Windows; one platform done well beats three done badly.

## ADR-011: Vulkan as the default GPU backend on Windows — Accepted (T-005, 2026-12-03)
**Decision:** Build whisper.cpp with Vulkan for GPU acceleration; CPU always available; CUDA optional later.
**Reason:** Works on NVIDIA, AMD and Intel without shipping CUDA runtimes.
**To confirm (T-005):** Vulkan build works with `whisper-rs` on the dev laptop and gives a meaningful speed-up over CPU for large-v3-turbo-q5_0. If not, ship CPU-only for MVP and evaluate CUDA.
**Result (T-005):** Vulkan build works with whisper-rs 0.16 and is ~13× faster than CPU for base.en on short clips (3 s clip: 0.49 s vs 6.5 s; RTF 0.04–0.16). large-v3-turbo not yet measured (model not downloaded); re-measure in T-074. **Build constraints:** whisper.cpp builds its Vulkan shader generator as a nested CMake project, which (a) cannot find MSVC under the Visual Studio generator → build with `CMAKE_GENERATOR=Ninja` inside `vcvars64`, and (b) fails with C1083 on long paths → use a short `CARGO_TARGET_DIR` (e.g. `C:sxt`). See `spikes/e2e/build-vulkan.bat`. T-053 must bake this into `scripts/` (and the installer build in T-095). The machine reports 2 Vulkan devices; device selection belongs in T-053.

## ADR-012: Types generated from Rust with ts-rs — Accepted
**Decision:** Domain/IPC types are defined once in `sayai-core` and exported to TypeScript.
**Reason:** Prevents drift between Rust and the UI, especially with several agents writing code.

## ADR-013: Agent-driven development workflow — Accepted
**Decision:** Claude Code (subscription) plans, reviews and implements platform-heavy tasks; a local model (gpt-oss:20b via aider, called from Claude Code) implements small, test-backed tasks. Tests are the acceptance gate. Memory lives in files (`tasks.md`, `progress.log`, git).
**Reason:** Keeps subscription usage focused on judgement-heavy work; the local model handles routine code.
**Consequence:** Tasks must be small and self-contained; pure logic is concentrated in `sayai-core` where the local model is most reliable. See `AGENT_WORKFLOW.md`.

## ADR-014: UI based on the Figma reference, with Boop's own identity — Accepted
**Decision:** Layouts and flows follow the referenced Figma community file; name, logo, colours and illustrations are Boop's own.
**Reason:** Matching a proven interaction model is fine; copying another product's brand is not.
**Consequence:** `UI_SPEC.md` records which Figma frames map to which screens, and the design tokens actually used.

## ADR-016: Model folder — suggested on the roomiest non-system drive, user-configurable — Accepted (2026-12-04)
**Decision:** Models are stored in a user-chosen folder (`settings.modelRoot`, `set_model_root`). The suggested default is `X:\SayAI\models` on the local fixed, non-Windows drive with the most free space (at least 10 GB); if there is none, `%LOCALAPPDATA%\SayAI\models`. On the developer's laptop this is `D:\SayAI\models` (D: 120 GB free vs C: 13.5 GB).
**Reason:** Product owner asked for models on D: with a configurable path. Picking by free space instead of hard-coding D: gives the same result here and a sensible default on other PCs (single-drive laptops, D: as a DVD drive, etc.).
**Consequence:** A new folder is checked (absolute, a folder, writable; created if missing) before it is accepted; free space is checked per download (T-035). Changing the folder affects future downloads only — installed models keep their absolute paths (MOD-04); moving them is an explicit action (P1).

## ADR-015a: Default trigger changed to holding Caps Lock — Accepted (2026-12-04)
**Decision:** The default dictation trigger is holding **Caps Lock** for 300 ms (product owner's request). Ctrl, Alt, Shift, Win and chords stay available as settings (`dictate: "CapsLock" | "Ctrl" | "RAlt" | "Ctrl+Shift+Space" | …`). `CapsLock` is a hold-key only; it can't be part of a chord.
**How Caps Lock keeps working:** while Caps Lock is the trigger, the keyboard hook blocks physical Caps Lock events (only that key, only then), so holding it never toggles capitals. A quick tap (released before 300 ms with no other key) is replayed as a synthetic Caps Lock press, so the normal toggle still works. Caps Lock + another key before 300 ms cancels the hold and does not toggle. When the listener stops, blocking stops immediately.
**Trade-off:** a tap toggles Caps Lock on release instead of on press (~the tap length later). If the app crashes, Windows removes the hook, so Caps Lock is never left blocked.

## ADR-015: Default dictation trigger is a long-press of Ctrl — Superseded by ADR-015a (default only)
**Decision:** The default dictation trigger is holding Ctrl (either side) for 300 ms; release stops. It stays configurable: any chord (e.g. `Ctrl+Shift+Space`) or a single hold-key (`LCtrl`, `RCtrl`, `Alt`, `RAlt`, …) with `holdMs` 150–1000.
**Reason:** Product owner's choice (2026-12-03), like Wispr Flow's modifier-hold. Alt was considered first and rejected for the default because a bare Alt tap opens menu bars and Right Alt is AltGr on many layouts.
**Consequence:** Single-modifier triggers can't use RegisterHotKey / tauri-plugin-global-shortcut, so Windows needs a low-level keyboard hook (`WH_KEYBOARD_LL`) in `sayai-platform`. Pressing any other key before 300 ms cancels the hold, so Ctrl+C/Ctrl+V and other shortcuts never trigger dictation. Our own injected Ctrl+V is ignored by the detector.

## ADR-017: Interface translations use a tiny typed dictionary, no i18n library — Accepted (2026-12-05)
**Decision:** UI text lives in `apps/desktop/src/i18n/en.ts` (`as const` object, nested by screen). Other languages (`hi.ts`) are typed `Messages` (same shape, string values), so a missing or extra key fails `tsc`. `useT()` returns `t("nav.home", { name })` with `{name}` interpolation; keys are type-checked as dotted leaf paths. The language is `ui.appLanguage` (`"en" | "hi"`), mirrored into the zustand store by `SettingsSync` (and by the overlay window itself), which also sets `<html lang>`. A missing or empty entry falls back to English.
**Reason:** Two languages, no plurals or locale formatting needed yet; react-i18next adds a dependency and runtime for little gain, and a plain TS object is easy for a small local model to fill in (T-116).
**Consequence:** Moving to ICU plurals or more languages later means swapping `translate()` only. Key and placeholder parity is tested in `i18n.test.ts`. Pages migrate gradually; unmigrated screens show English in every language until T-116 finishes them.

## ADR-018 — Earshot instead of Silero for speech detection (T-103), 2026-12-05

**Context.** The transcription gate (T-102) used an energy threshold, so loud non-speech (fan,
music, keyboard) still reached Whisper, which then invents text ("Thank you."). T-103 planned
Silero VAD (ONNX), which would add the ONNX Runtime DLL (~10 MB) and a native dependency.

**Decision.** Use Earshot 2 (pure Rust, MIT/Apache, by the author of the `ort` crate): AUROC
0.93–0.94 vs Silero v6 0.94–0.95 on AISHELL-4/VoxConverse, ~100× faster, any language, no
runtime files. Gate = energy check (≥150 ms above −50 dBFS) **and** a sustained voice run
≥128 ms after the detector's 256 ms warm-up (a fresh detector flags the first ~240 ms of any
loud sound). Measured: speech 1.4 s run; white noise, steady hum, silence: 0 ms; a 300 ms word
right after the key press passes; −26 dB quiet speech passes.

**Consequences.** Tests that fed sine tones as "speech" now use the recorded fixture
(`sayai_audio::source::fixture_voice_48k`). If Earshot misses a real voice, the user sees
"Nothing was heard" — watch for reports; thresholds live in `sayai_audio::speech`.

## ADR-019 — Parakeet (sherpa-onnx) as the CPU speech engine (T-108), 2026-12-05

**Context.** Without a usable GPU, Whisper base.en takes ~1.2 s for a 3 s dictation on this CPU,
and larger Whisper models are much slower.

**Decision.** Add a second local engine: NVIDIA Parakeet TDT 0.6B v3 (int8, CC-BY-4.0) run by
sherpa-onnx through the `sherpa-rs` crate (MIT). Measured ~0.3 s for 3 s of speech on CPU
(≈ 4× faster than Whisper base, from a far larger and more accurate model), punctuated output.
It supports 25 European languages including English but not Hindi: the recommender prefers it
for English on CPU-only machines; Hindi/Hinglish keep using multilingual Whisper.

**Consequences.** New native runtime: onnxruntime.dll + sherpa-onnx DLLs (~25 MB) shipped next to
the exe (installer resources, like the VC++ runtime). Model is several files (encoder, decoder,
joiner, tokens) — the catalogue/downloader supports multi-file artifacts. Licence attribution for
the model appears on the Models page. Custom words map to sherpa-onnx hotwords where supported.

## ADR-020 — Voice control of the computer in Command mode (T-160), 2026-12-06

**Context:** The developer asked that holding Ctrl with nothing selected controls the computer by voice ("Open Chrome", "press Enter", "scroll down"), for people who can't use a keyboard, on Windows and macOS. The MVP non-goals ruled out "autonomous shell or app control"; this is a deliberate scope change by the developer.

**Decision:**
- **Trigger:** hold Ctrl alone (0.5 s; the hold is cancelled if any other key is pressed, before or after it qualifies, so Ctrl shortcuts keep working). Text selected → edit it with AI (T-150). Nothing selected → voice control.
- **Vocabulary:** a fixed set of `ComputerAction`s (`sayai_core::voice_control`): open app, press key/combination, type text, scroll, mouse click, named shortcuts (copy, new tab, switch window…). An offline rule parser handles them. An unknown phrase may go to the user's AI provider, which may only answer with one action from the same set (validated JSON); anything else is refused.
- **Safety:**
  - Apps are launched only from the OS's own app list (Start menu shortcuts on Windows, Applications folders on macOS), by exact or fuzzy name, through the shell's "open" verb. Never a command line or script.
  - Selected text is never parsed as a command.
  - Repeats and scroll amounts are capped.
  - Local-only and the online-provider disclosure apply to the AI fallback.
- **Later:** "click <button name>" through UI Automation (Windows) / AX API (macOS).

## ADR-021 — Hinglish uses Oriserve's Swift model, with no prompt (Phase 12), 2026-12-06

**Context:** "Hinglish" sent stock Whisper Hindi plus a Roman-script example prompt. On 150 code-mixed clips from the MUCS 2021 Hindi-English test set it got 86.7% of words wrong (Base) and Small mostly wrote Devanagari. Hinglish-trained Whispers from Oriserve (Apache-2.0) did far better: Swift (Base size) 49.1%, Apex q5 46.9% (docs/HINGLISH_PLAN.md).

**Decision (developer, from the benchmark):**
- One Hinglish model: **Swift**, catalogue id `whisper-hinglish-swift`, 148 MB, languages `["hinglish"]`. When the language is Hinglish and it's installed, local sessions use it whatever the active model is (chosen by catalogue language, not by id).
- **No prompt:** any initial prompt makes Swift output "reason" (72–77% WER), so the catalogue marks it `no_prompt` and sessions send neither the Hinglish example nor Custom words. Custom words don't apply to Hinglish; the Custom words page says so.
- Switching to Hinglish (Settings or tray) offers the download; until it's installed, Hinglish works as before.
- Hosting: there's no public whisper.cpp file, and 148 MB is too big for git. The release workflow converts it from pinned inputs (Oriserve revision, whisper.cpp converter commit, package versions), checks the SHA-256 and attaches it to each release; Boop downloads `releases/latest/download/ggml-hinglish-swift.bin` and verifies the same hash.
- The recommender skips a model that supports neither English, multilingual nor the requested language, so Swift never appears for English or Hindi.

**Dropped:** Apex, spelling normalisation (ham → hum), Devanagari output, per-app script switching. **Unchanged:** the model writes its own spelling ("ham karen"); the AI clean-up's handling of Hinglish is checked by hand (T-176).
