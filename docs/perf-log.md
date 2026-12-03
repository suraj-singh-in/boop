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
