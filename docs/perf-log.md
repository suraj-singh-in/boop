# Performance & manual test log

Append entries; newest at the bottom. Machine unless stated: Windows 11, Ryzen 7 4800H, 16 GB RAM, RTX 3050 Laptop 4 GB.

## Template

### YYYY-MM-DD · Task T-NNN · <what was measured>
| Item | Value |
|---|---|
| Build / commit | |
| Model / backend | |
| Audio length | |
| Load time | |
| Process time / RTF | |
| Key release → inserted (p50 / p90) | |
| Peak RAM | |
| Notes | |

### 2026-12-03 · Task T-005 · whisper-rs CPU vs Vulkan (spike)
| Item | Value |
|---|---|
| Build / commit | spikes/e2e, whisper-rs 0.16 (whisper-rs-sys 0.15), release; Vulkan via `build-vulkan.bat` (Ninja + vcvars64, target dir C:\sxt) |
| Model / backend | ggml-tiny.en, ggml-base.en · CPU (8 threads) and Vulkan0 |
| Audio | fixtures: hello 3.16 s, bench 11.58 s, note 24.0 s (48 kHz stereo / 8 kHz mono → 16 kHz mono, linear resampler) |
| Load time | CPU 150–300 ms · Vulkan 330–420 ms warm (first run ~2 s: shader compile) |
| Process time / RTF | see table below |
| Key release → inserted | not measured (no mic/paste run; see T-H07) |
| Peak RAM | not measured |
| Notes | CPU cost is ~constant per call (30 s encoder window), so short clips are slow on CPU; consider `audio_ctx` tuning for CPU fallback. "SayAI" is heard as "CGI"/"C-E-I": needs initial prompt/vocabulary (dictionary, later). |

| Model | Clip | CPU ms (RTF) | Vulkan ms (RTF) |
|---|---|---|---|
| tiny.en | 3.16 s | 2803 (0.89) | — (first run 1747 incl. warm-up) |
| tiny.en | 11.58 s | 3130 (0.27) | 363 (0.03) |
| tiny.en | 24.0 s | — | 582 (0.02) |
| base.en | 3.16 s | 6479 (2.05) | 490 (0.16) |
| base.en | 11.58 s | 6808 (0.59) | 577 (0.05) |
| base.en | 24.0 s | — | 883 (0.04) |

## App provider latency (T-058, 2026-12-04)

`WhisperLocalProvider` in a release build with `--features vulkan`, measured with
`scripts\vulkan-env.bat cargo run -p sayai-stt --features vulkan --release --example stt_bench -- <model>`
on the dev laptop (Ryzen 7 4800H, RTX 3050 Laptop 4 GB), fixture `hello_en_3s.wav` (3.16 s).

| Model | Backend | Cold (load + 1st) | Warm p50 | Warm p90 | RTF p50 | Text |
|---|---|---|---|---|---|---|
| base.en | Vulkan — RTX 3050 (dedicated, after fix) | 6899 ms | 255 ms | 257 ms | 0.081 | "Hello, this is the CGI test." |
| base.en | Vulkan — Radeon iGPU (whisper.cpp default) | 3263 ms | 463 ms | 472 ms | 0.147 | same |
| base.en | CPU (debug test build) | 1185 ms | — | — | — | same |

whisper.cpp counts integrated GPUs too and picks device 0, which on this laptop is the
Radeon iGPU. `WhisperLocalProvider` now passes `gpu_device` for the dedicated GPU with
the most memory (`pick_gpu`): warm latency 463 → 255 ms. The larger cold time on the RTX
is the NVIDIA driver compiling shaders on first use; startup warm-up absorbs it.

Notes:
- "Cold" is paid once: the app now loads the active model in the background at startup
  (warm-up), so the first Caps Lock dictation already gets the warm latency.
- "SayAI" is heard as "CGI": the custom-vocabulary prompt (P1 dictionary) is the fix.
- Not measured yet: `large-v3-turbo-q5_0` (not downloaded) and live microphone
  dictation end to end (needs a person speaking; T-H04).

## Insertion compatibility (T-H04)

| App | Paste | Typing fallback | Notes |
|---|---|---|---|
| Notepad | | | |
| VS Code | | | |
| Chrome — Gmail compose | | | |
| Chrome — Google Docs | | | |
| Microsoft Word | | | |
| Slack desktop | | | |
| Teams | | | |
| Windows Terminal | | | |
| Notepad (Run as administrator) | | | expected: copy-only fallback |

## Benchmark clip per backend (T-074)

`tests/fixtures/bench_en_10s.wav` (11.58 s, the clip the in-app speed test uses), `whisper-base-en`, release build with Vulkan, this laptop (Ryzen 7 5800H, RTX 3050 Laptop 4 GB). Measured with `stt_bench <model> bench_en_10s.wav <runs> [auto|cpu]`; the app's `run_benchmark` uses the same two-pass method (first run = load + process, second = warm).

| Date | Model | Backend | Cold (load + first) | Warm | RTF (warm) |
|---|---|---|---|---|---|
| 2026-12-04 | base.en | Vulkan (RTX 3050) | 2536 ms | 263 ms (p50 of 3) | 0.023 |
| 2026-12-04 | base.en | CPU (8 threads) | 2711 ms | 1250 ms (p50 of 2) | 0.108 |

Both are far below the 0.5 RTF dictation threshold; the GPU is ~4.7× faster warm.

## Crash and edge recovery (T-093)

Automated (regression tests):

| Case | Expected | Test |
|---|---|---|
| Mic unplugged mid-dictation (CAP-03) | Session `failed` / `INPUT_DEVICE_UNAVAILABLE`, nothing pasted or saved, next session starts | `cap_03_unplugged_mid_dictation_fails_cleanly_and_the_app_stays_usable` |
| Mic unplugged mid-note | Note saved up to that point, notice shown | `unplugged_mid_note_keeps_what_was_recorded` (fix in this task: notes used to lose everything) |
| Ollama quits mid-answer | Partial text kept, retryable "Ollama stopped while answering" error | `openai_chat_server_dying_mid_answer_is_a_clear_error` (new message in this task) |
| Ollama not running | "Ollama isn't running. Start it, then try again." | `openai_chat_ollama_not_running_says_start_it` |
| Polish timeout / failure | Original text inserted + notice | `polish_timeout_*`, `polish_failure_*` |

Manual, on the laptop (developer, pending):

| Case | Steps | Expected | Result |
|---|---|---|---|
| Unplug USB mic while holding Caps Lock | Use a USB/Bluetooth headset mic, start dictating, unplug | Pill shows "Microphone disconnected" with Open SayAI; next dictation works after choosing another mic | |
| Unplug during a note | Notes → Record, unplug after ~30 s | Note saved with what was said; toast explains | |
| Sleep / resume | Close the lid (or Start → Sleep) with SayAI running, wake | Caps Lock dictation still works; no stuck pill | |
| Sleep during a dictation | Hold Caps Lock, sleep the PC, wake | Session ends as failed or cancelled; next dictation works | |
| Disk full during download | Point the model folder at a nearly full USB stick, download Large v3 Turbo | Download stops with "There isn't enough free space…"; Resume after freeing space continues | |
| Ollama stopped mid-summary | Run Summarize on a long note, quit Ollama from the tray mid-stream | Partial text stays, error says Ollama stopped, Retry works after restarting | |

## Performance pass (T-094)

`tests/perf.rs` (`--features vulkan --release --test perf -- --ignored`, `SAYAI_PERF_MODEL` = base.en): 20 dictations of `hello_en_3s.wav` through the real coordinator, real Whisper on the RTX 3050, mock inserter. Debug timing logs (`SAYAI_LOG=perf=debug`) mark released → loop ended → stream closed → audio finalized → transcribed → inserted.

| Date | Model | Key release → text inserted (warm) | First dictation | Notes |
|---|---|---|---|---|
| 2026-12-05 | base.en (Vulkan) | p50 553–596 ms, p90 ~600 ms | 280 ms when pre-warmed at start-up, 6.7 s cold | App overhead ≈ 20 ms; the rest is transcription |

Findings:
- App path (stop → stream closed → audio finalized → inserted) costs about 20 ms. Transcription itself is 250 ms back-to-back but 340–600 ms after a few seconds idle: the laptop GPU clocks down between dictations. A "wake the GPU while speaking" ping was tried and reverted (results inconsistent; it sometimes delayed the real request).
- Fixed: English-only models (`*.en`) no longer run language detection when the language is "auto" or unset (`effective_language`), which cost an extra pass.
- Start-up warm-up (T-058) already keeps the first dictation fast; the model stays loaded for `unloadAfterIdleMinutes` (10).
- IPC event rates are bounded: audio levels 15/s, capture clock 1/s, AI deltas per token.
- 30-minute note (accelerated): chunks never exceed ~32 s of audio; memory stays flat (T-088 test).

## Phase 9 feature checklist (T-120, 2026-12-05)

Features expected of a best-in-class dictation app, and where SayAI stands.

| # | Feature | SayAI | Where |
|---|---|---|---|
| 1 | Automatic updates (signed) | ✓ built; turns on when the signing key and release URL are set (HUMAN T-H08) | T-117, docs/RELEASING.md |
| 2 | macOS / Linux | ✗ deferred — Phase 10 (T-130…T-137) | tasks.md |
| 3 | Neural VAD (Silero) + "mic sends only silence" | ✓ Earshot neural gate (≈ Silero accuracy, 100× faster) + notices | T-102, T-103, ADR-018 |
| 4 | Start/stop sounds, custom sounds | ✓ original cues, volume, preview; custom WAV paths in settings (picker UI later) | T-104 |
| 5 | Custom words | ✓ up to 200, passed as Whisper prompt | T-101 |
| 6 | Filler-word removal | ✓ local, on by default | T-100 |
| 7 | Parakeet / Moonshine engines | ✗ deferred — needs an ONNX engine spike (T-108) | tasks.md |
| 8 | Custom model files | ✓ any ggml .bin in the model folder, "Unverified" | T-107 |
| 9 | GPU selection | ✓ Automatic / CPU / each GPU (ggml device order) | T-109 |
| 10 | Keep audio + playback | ✓ opt-in, deleted with history | T-105 |
| 11 | Transcribe audio files | ✓ WAV/MP3/M4A/AAC/OGG/FLAC (no Opus yet) → new note | T-106 |
| 12 | Paste method/delays | ✓ Ctrl+V / Shift+Insert / type, delays, clipboard restore | T-110 |
| 13 | Overlay position / off | ✓ 6 positions + hidden | T-111 |
| 14 | Tray language/model switch | ✓ | T-112 |
| 15 | Command line control | ✓ --toggle/--start/--stop/--cancel/--note/--start-hidden | T-113 |
| 16 | Post-processing hook | ✓ opt-in program, 10 s, falls back | T-114 |
| 17 | Translated interface | ✓ English + Hindi (Hindi text by local model, review pending) | T-115, T-116 |
| 18 | winget / Homebrew | ✓ winget manifests (submission HUMAN); Homebrew needs macOS | T-119 |
| + | Debug mode | ✓ Ctrl+Shift+D diagnostics | T-118 |

SayAI-only: notes with live transcript, AI actions (Ollama/Claude), History search/edit/versions/
export, model recommendations + speed test, Hinglish (Roman script), Local-only policy gate with
privacy test suite, cloud disclosure.

## CPU engine trial: Parakeet TDT 0.6B v3 int8 via sherpa-onnx (T-108, 2026-12-05)

`spikes/parakeet` (sherpa-rs 0.6.8, sherpa-onnx 1.12.9 CPU, int8 model 670 MB on disk, i7 laptop).

| Clip | Parakeet CPU (6 threads) | Whisper base.en CPU (same machine) | Text |
|---|---|---|---|
| hello_en 3.16 s | 295–334 ms (RTF ≈ 0.10) | ≈ 1,160–1,440 ms | "Hello, this is a CA Test." (Whisper base: "CGI test") |
| en.wav 3.85 s | 405 ms (RTF 0.105) | — | word-perfect with punctuation |
| de.wav 2.75 s | 292 ms (RTF 0.106) | — | word-perfect |

Load: 8–10 s (once; warm-up at start-up). Threads 4 vs 7: no real difference.
Languages: 25 European languages incl. English — **no Hindi**, so Hindi/Hinglish stay on Whisper.

## CPU Whisper: build optimisation and sized window (2026-12-06)

Machine: Ryzen 7 4800H, Whisper base.en, CPU only, 7 threads, `cpu_window_bench` example.

| Clip | VS-generator build (no /O2), full window | Ninja build (/O2), full window | Ninja build, sized window (`audio_ctx`) |
|---|---|---|---|
| hello_en_3s (3.2 s) | 8290 ms | 1090 ms | **296 ms** (384 frames) |
| bench_en_10s (11.6 s) | 8745 ms | 1204 ms | **582 ms** (704 frames) |
| note_en_20s (24 s) | 9424 ms | 1460 ms | 1516 ms (full window kept) |

- **Build:** cmake-rs with the Visual Studio generator leaves `CMAKE_C_FLAGS_RELEASE` without `/O2`, so whisper.cpp is compiled unoptimised. Local release builds use Ninja (`scripts/vulkan-env.bat`) and get `/O2`. The CI Windows release used the VS generator, so GitHub installers shipped unoptimised whisper (and no Vulkan).
- **Sized window:** `sayai_stt::tuning::audio_ctx_for`, used on CPU only: 3.7× faster on 3 s clips, 2× on 12 s. Text is the same or better ("say AI" was "CDI" with the full window). Clips of 24 s or more keep the full window.
