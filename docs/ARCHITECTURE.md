# Architecture & Technical Design

**Version:** 1.1 · 2026-12-03

## 1. High-level design

A thin React UI, a Rust/Tauri application core, and pure-logic Rust crates that can be built and tested without Tauri, audio devices or whisper.cpp. Platform integration and model execution sit behind narrow traits.

```text
┌───────────────────────────── React UI (Vite, Tailwind) ─────────────────────────────┐
│ Onboarding · Home · History · Notes · Models · Settings · Capture overlay window     │
│ src/lib/ipc  (typed wrappers; types generated from Rust by ts-rs)                    │
└──────────────────────────────┬───────────────────────────────────────────────────────┘
                               │ Tauri commands (request/response) + events (streams)
┌──────────────────────────────▼──────────── apps/desktop/src-tauri ───────────────────┐
│ commands/*   AppState   SessionCoordinator   PolicyGate (Local-only)   event bridge  │
└───┬─────────────┬───────────────┬──────────────┬───────────────┬────────────────┬────┘
    │             │               │              │               │                │
 sayai-audio   sayai-stt       sayai-ai      sayai-models     sayai-store    sayai-platform
 cpal capture  SpeechProvider  AIProvider    catalogue load   SQLite +       hardware probe
 ring buffer   ├ whisper(feat) ├ anthropic   download mgr     migrations     hotkeys (hold)
 resample      ├ openai-compat ├ openai-     verify/install   FTS5 search    text insertion
 VAD, levels   └ mock          │  compat     path guard       repositories   credential vault
                               └ mock                                         overlay helpers
                     └──────────── all depend on ────────────┘
                                 sayai-core (pure)
      domain types · errors · state machines · recommendation · normalization ·
      exporters · redaction · path validation · prompt templates
```

## 2. Technology choices

| Concern | Choice | Notes |
|---|---|---|
| Desktop shell | Tauri 2 (Rust ≥ 1.80) | Windows first; macOS/Linux buildable |
| UI | React 18+, TypeScript (strict), Vite, Tailwind CSS | Design tokens from Figma in `tailwind.config.ts` + `tokens.css` |
| UI state | Zustand for app state; TanStack Query for command results | Keep it small |
| UI tests | Vitest + Testing Library | Mock IPC layer |
| IPC types | `ts-rs` derives in `sayai-core`, exported to `apps/desktop/src/lib/ipc/generated/` | Single source of truth in Rust |
| Async | tokio (Tauri's runtime) | Audio callback thread is NOT async |
| Audio capture | `cpal` | WASAPI on Windows |
| Resampling | `rubato` | Device rate → 16 kHz mono f32 |
| VAD | Energy + zero-crossing VAD in `sayai-core` (MVP); Silero VAD later | Endpointing and note chunking |
| Local STT | whisper.cpp via `whisper-rs`, behind cargo feature `whisper` | Features `vulkan` (GPU) and later `cuda` |
| HTTP | `reqwest` (rustls, stream) | Downloads, online STT, AI |
| SQLite | `rusqlite` (bundled, FTS5) + in-house forward-only migration runner | WAL mode |
| Hardware | `sysinfo`; Windows DXGI via `windows` crate; optional `nvml-wrapper` | Unknowns preserved |
| Hotkeys | `tauri-plugin-global-shortcut` (Pressed/Released events) | Modifier-only hold keys (e.g. Ctrl+Win) via a low-level keyboard hook in P1 |
| Clipboard | `arboard` | Text + image snapshot/restore |
| Key simulation | `enigo` | Ctrl+V and typing fallback |
| Secrets | `keyring` (Windows Credential Manager) | macOS Keychain / Secret Service later |
| Logging | `tracing` + `tracing-appender` (rolling files) + redaction layer | No transcripts/keys/audio by default |
| Packaging | Tauri bundler (NSIS + MSI) | Code signing in Phase 6 |

Pin every crate/npm version in lockfiles. Re-check APIs against the pinned version when implementing; these libraries move.

## 3. Repository layout

```text
sayai/
├── apps/desktop/
│   ├── src/                          # React UI
│   │   ├── app/                      # routes, providers, layout shell
│   │   ├── components/ui/            # design-system primitives (Button, Card, Badge, ...)
│   │   ├── features/
│   │   │   ├── onboarding/  capture/  history/  notes/  models/  settings/  ai/
│   │   ├── lib/ipc/                  # invoke/listen wrappers + generated/ types
│   │   ├── lib/format/               # bytes, durations, dates
│   │   ├── styles/tokens.css         # from Figma
│   │   └── overlay/                  # capture overlay window entry
│   ├── src-tauri/
│   │   ├── src/
│   │   │   ├── main.rs  lib.rs  state.rs  events.rs  policy.rs
│   │   │   ├── commands/{hardware,models,capture,history,notes,settings,ai,providers}.rs
│   │   │   └── session/coordinator.rs
│   │   ├── capabilities/             # Tauri v2 permission files
│   │   └── tauri.conf.json
│   └── package.json
├── crates/
│   ├── sayai-core/       # pure logic only. No I/O, no OS calls, no network.
│   ├── sayai-audio/
│   ├── sayai-stt/        # feature "whisper" pulls whisper-rs
│   ├── sayai-ai/
│   ├── sayai-models/
│   ├── sayai-store/      # migrations/*.sql lives here
│   └── sayai-platform/   # cfg(windows) modules + stubs for other OSs
├── model-catalogue/catalogue.v1.json
├── scripts/              # setup, delegate, check, catalogue hash filler
├── tests/fixtures/       # short license-clear WAV clips, mock server data
├── docs/
├── Cargo.toml            # workspace
└── pnpm-workspace.yaml
```

**Rule:** anything that can be pure goes in `sayai-core`. It compiles in seconds and is where most unit tests live. This also makes it the main place the local worker model can contribute safely.

## 4. Process and thread model

| Thread / task | Owns | Must never |
|---|---|---|
| Main (Tauri) | Windows, tray, plugin setup, command dispatch | Block on inference or I/O |
| Audio callback (cpal) | Copy samples into the ring buffer | Allocate, lock a contended mutex, log, call IPC |
| Capture pump (tokio task) | Drain ring buffer, resample, VAD, levels, forward to provider | Hold DB transactions |
| Inference worker (dedicated OS thread) | Loaded whisper context; runs `full()` | Touch UI or DB |
| Download tasks (tokio) | HTTP stream to `.partial`, hashing | Write outside the model root |
| DB (single connection behind a mutex, `spawn_blocking`) | All SQLite access | Run on the audio thread |

One whisper model is loaded at a time. It loads on first use and stays warm; it unloads after a configurable idle time (default 10 min) to free RAM on 16 GB machines.

A subprocess for inference is **not** used in the MVP. Revisit if whisper.cpp crashes take down the app in testing (ADR-004).

## 5. Shared capture/session mechanism

Every experience creates a `CaptureSession { id, mode, provider, language, started_at }`. Modes:

| Mode | Trigger | Output | Chunking |
|---|---|---|---|
| `dictation` | Hold/toggle hotkey | One final text → insertion + history | Whole utterance (max 120 s, then auto-finalize) |
| `note` | New note / notes hotkey | Timestamped segments → note | VAD pause ≥ 700 ms or 30 s max per chunk |
| `caption` (P1) | Captions window | Partial/final segments → caption window | Rolling 5–10 s windows |
| `command` (P2) | Command hotkey | Intent routed through allowlist | Whole utterance |

Pipeline:

1. Resolve input device (selected or default).
2. Open stream at native format; callback writes `f32` mono-mixed frames into a lock-free SPSC ring buffer (`rtrb`, capacity = 2 s of audio; if the pump stalls that long the callback drops the newest samples — an SPSC producer cannot evict the oldest — and the pump emits `audio_overflow` with the count).
3. Capture pump drains every ~20 ms: computes RMS level (emitted ~15×/s as `audio_level`), runs VAD, appends to the session buffer (bounded: `dictation` 120 s, `note` chunk 30 s).
4. On finalize (key release / VAD chunk end), the chunk is resampled to 16 kHz mono and sent to the STT provider through the registry, after the **PolicyGate** check.
5. Provider returns normalized `TranscriptSegment`s.
6. Coordinator applies normalization (and Auto-polish if enabled and allowed), persists, and emits `transcript_final` / `transcript_completed`.
7. Dictation: insertion adapter delivers the text with the session's idempotency token. Note: segment appended to the note document.

Internal audio format is explicit: `AudioFormat { sample_rate_hz, channels, sample_format: F32 }`. Providers declare what they need; conversion happens at the provider boundary.

## 6. Provider boundaries

### 6.1 Speech-to-text (`sayai-stt`)

Responsible for: initialization, transcription, provider-specific encoding (e.g. WAV for HTTP providers), cancellation, normalized errors. Not responsible for: history, UI, policy.

Implementations:
- `WhisperLocalProvider` (feature `whisper`): wraps `whisper-rs`; params: language (or auto), translate=false, `no_context=true`, `single_segment=false`, thread count = physical cores − 1 (min 1), optional `initial_prompt` (P1 dictionary).
- `OpenAICompatibleSttProvider`: the **common online layer**. One adapter, many services. Config `{ preset, base_url, model, api_key_ref, extra_headers? }`. Presets: `openai` (`https://api.openai.com/v1`, model user-selectable), `groq` (`https://api.groq.com/openai/v1`), `custom`. Presets are data in the app, so adding a compatible provider is a config change, not new code. Verify each preset's current base URL and model names when implementing.
- `MockSttProvider`: deterministic output for tests (returns fixture text, can simulate delay/errors).

### 6.2 AI text (`sayai-ai`)

Responsible for: chat/text generation, streaming deltas, model listing, token usage, normalized errors. Receives text only.

Implementations:
- `AnthropicProvider`: `POST https://api.anthropic.com/v1/messages`, headers `x-api-key`, `anthropic-version: 2023-06-01`, `content-type: application/json`; SSE streaming (`content_block_delta` events). Model IDs configurable.
- `OpenAICompatibleChatProvider`: `POST {base_url}/chat/completions` with `stream: true`; `GET {base_url}/models`. Default base URL `http://127.0.0.1:11434/v1` (Ollama). Also works with LM Studio and llama.cpp server.
- `MockAIProvider` for tests.

### 6.3 PolicyGate

`policy.rs` exposes `fn check(&self, op: NetworkOp) -> Result<(), SayAIError>`, where `NetworkOp` is `SttCloud{provider}`, `AiCloud{provider}`, `ModelDownload{host}`, `CatalogueUpdate`. Local-only mode returns `LOCAL_ONLY_POLICY_BLOCKED` for cloud STT/AI. An OpenAI-compatible endpoint on `localhost`/`127.0.0.1`/`::1` counts as **local** (so Ollama works in Local-only). Model downloads are allowed in Local-only only when the user starts them explicitly (they carry no user data); "Strict offline" (P1) blocks those too.

Every provider call goes through the coordinator, which calls the gate first. Providers themselves never decide policy. Tests assert mock cloud providers receive zero calls in Local-only mode.

### 6.4 Runtime vs model asset

A runtime is code (whisper.cpp compiled into the app). A model asset is data (a `ggml-*.bin` file). The model manager tracks assets; runtimes are compiled-in and reported as capabilities (`cpu`, `vulkan`, `cuda`). Catalogue entries reference a `runtime_id` and never contain executable instructions.

## 7. Hardware profiling (`sayai-platform::hardware`)

Collect:
- OS family/version/arch; CPU brand, logical and physical cores (`sysinfo`).
- Total and available RAM.
- GPUs: on Windows via DXGI `EnumAdapters1` → `Description`, `VendorId`, `DedicatedVideoMemory` (skip software adapters, flag integrated GPUs whose dedicated memory is small); NVIDIA via NVML when available (driver version, total memory).
- Runtime capabilities: `cpu` always; `vulkan` if the build has it and a Vulkan device initializes (whisper.cpp reports devices at init); `cuda` only if compiled in.
- Free disk at the selected model root.

Each field is `Known(value, source)` or `Unknown(reason)`. VRAM is never guessed from a GPU name.

## 8. Model manager (`sayai-models`)

Lifecycle: `queued → checking_space → downloading → verifying → installing → ready`, with terminal `cancelled` or `failed`.

- Root folder chosen by user (onboarding and Settings, `set_model_root`). Suggested default (ADR-016): `X:\SayAI\models` on the non-system fixed drive with the most free space (≥ 10 GB), else `%LOCALAPPDATA%\SayAI\models`.
- Paths: `<root>/.partial/<artifact_id>.partial` → `<root>/whisper/<file_name>`. File names come from the catalogue but are validated against `^[A-Za-z0-9._-]{1,128}$` and canonicalized under the root (no traversal, no absolute paths, no reserved Windows names).
- Preflight: writable, free space ≥ size × 1.1 + 200 MB.
- HTTP: follow redirects (Hugging Face uses them), Range resume when `Accept-Ranges: bytes` and the ETag matches the saved one; otherwise restart.
- Streaming SHA-256 while downloading; re-verify fully if resumed.
- Mismatch → delete partial, state `failed` with `MODEL_CHECKSUM_MISMATCH`.
- Rename atomically (same volume) → insert `model_installs` row in a transaction → emit `model_download_state: ready`.
- Progress events at most every 250 ms.
- Max 1 concurrent download in MVP.

## 9. Text insertion (`sayai-platform::insertion`)

`trait TextInserter { fn insert(&self, text: &str, token: InsertToken) -> Result<InsertOutcome, SayAIError>; }`

Windows implementation, in order:
1. If the foreground window belongs to SayAI → return `Skipped(SelfFocused)`; the UI shows the text instead.
2. **Paste method (default):** snapshot clipboard (text and image if present; other formats noted as not restorable) → write text → `enigo` Ctrl+V → wait `paste_restore_delay_ms` (default 400) → if clipboard still equals our text, restore snapshot; else leave it (user copied something newer).
3. **Type method** (setting, or fallback when paste fails, max 2,000 chars): `enigo` text typing.
4. **Copy-only fallback:** leave text on the clipboard and show "Copied — press Ctrl+V".

Idempotency: the coordinator keeps a set of used `InsertToken`s (session ID) for the app lifetime; a second insert with the same token is a no-op.

Elevated (admin) windows cannot receive input from a non-elevated SayAI; detect `ERROR_ACCESS_DENIED`-style failures and fall back to copy-only with an explanation.

## 10. Windows and overlay

- **Main window:** normal decorated window (or custom title bar per Figma), hidden to tray on close (configurable).
- **Overlay window (`overlay`):** separate Tauri window, transparent, no decorations, always on top, skip taskbar, does not take focus (`focused: false`; if the window still activates, apply `WS_EX_NOACTIVATE` via the `windows` crate). Positioned bottom-centre of the active monitor (configurable). Shown on capture start, hidden ~1.5 s after completion.
- **Tray:** icon variants for idle / recording / processing / error; menu: Start note, Open SayAI, Local-only toggle, Quit.

## 11. IPC design

Commands (request/response, snake_case in Rust, typed wrappers in `src/lib/ipc`):

`get_hardware_profile`, `rescan_hardware`, `get_model_catalogue`, `get_model_recommendations`, `get_model_root`, `set_model_root`, `download_model`, `cancel_model_download`, `list_installed_models`, `activate_model`, `delete_model`, `run_benchmark`,
`list_input_devices`, `set_input_device`, `start_mic_test`, `stop_mic_test`,
`start_capture`, `stop_capture`, `cancel_capture`, `pause_capture`, `resume_capture`, `get_capture_state`,
`list_speech_providers`, `save_speech_provider`, `delete_speech_provider`, `test_speech_provider`, `select_speech_provider`,
`list_ai_providers`, `save_ai_provider`, `delete_ai_provider`, `test_ai_provider`, `list_ai_models`, `run_text_action`, `cancel_text_action`,
`set_secret`, `delete_secret`, `has_secret`,
`search_history`, `get_transcript`, `update_transcript_text`, `delete_transcript`, `delete_all_history`, `export_transcript`,
`list_notes`, `get_note`, `create_note`, `update_note`, `delete_note`, `export_note`,
`get_settings`, `update_settings`, `set_hotkey`.

Events (streams/progress): `capture_state_changed`, `audio_level`, `audio_overflow`, `transcript_partial`, `transcript_final`, `transcript_completed`, `insertion_result`, `model_download_progress`, `model_download_state`, `ai_text_delta`, `ai_text_completed`, `provider_error`, `hardware_profile_updated`, `settings_changed`.

Audio frames never cross IPC. Secrets cross IPC only inbound (`set_secret`); no command ever returns a secret.

## 12. Error model

Stable codes (enum `ErrorCode` in `sayai-core`, exported to TS):

`MIC_PERMISSION_DENIED`, `INPUT_DEVICE_UNAVAILABLE`, `AUDIO_STREAM_FAILED`, `AUDIO_BUFFER_OVERFLOW`, `CAPTURE_ALREADY_ACTIVE`, `CAPTURE_TOO_SHORT`, `MODEL_NOT_INSTALLED`, `MODEL_INCOMPATIBLE`, `MODEL_LOAD_FAILED`, `MODEL_FILE_MISSING`, `INSUFFICIENT_DISK_SPACE`, `MODEL_ROOT_NOT_WRITABLE`, `INVALID_PATH`, `MODEL_DOWNLOAD_FAILED`, `MODEL_CHECKSUM_MISMATCH`, `CATALOGUE_INVALID`, `SETTINGS_INVALID`, `DOWNLOAD_CANCELLED`, `DOWNLOAD_INTERRUPTED`, `INVALID_EXPORT`, `CLOUD_DISCLOSURE_REQUIRED`, `STT_PROVIDER_TIMEOUT`, `STT_PROVIDER_UNAVAILABLE`, `STT_PROVIDER_REJECTED`, `TEXT_INSERTION_BLOCKED`, `TEXT_INSERTION_SELF_FOCUSED`, `CLOUD_PROVIDER_AUTH_FAILED`, `CLOUD_PROVIDER_RATE_LIMITED`, `AI_PROVIDER_UNAVAILABLE`, `AI_PROVIDER_TIMEOUT`, `SECRET_STORE_UNAVAILABLE`, `LOCAL_ONLY_POLICY_BLOCKED`, `DB_ERROR`, `INTERNAL`.

User-facing messages are short and include a recovery action. Logs may include diagnostic context but never secrets, audio or transcript content by default.

## 13. Build and test commands

| Command | What it does |
|---|---|
| `cargo test -p sayai-core` | Fast pure-logic tests (seconds) |
| `cargo test --workspace --exclude sayai-desktop` | All crate tests without the Tauri app; whisper excluded unless `--features sayai-stt/whisper` |
| `pnpm -C apps/desktop test` | Vitest UI tests |
| `pnpm -C apps/desktop lint` / `typecheck` | ESLint + `tsc --noEmit` |
| `pnpm -C apps/desktop tauri dev` | Run the app |
| `bash scripts/check.sh` | Everything above that is fast (used as the acceptance gate) |

On a 16 GB machine, do not compile the whisper feature while a large local LLM is loaded; see `CLAUDE.md` §6.
