# SayAI build backlog

How to read this file:
- Heading format: `### [ ] T-NNN · OWNER · title`. Tick `[x]` when the acceptance command passes and the change is committed. Use `[~]` for in progress and `[!]` for blocked (write why under the task).
- **OWNER**
  - `LOCAL` — delegate to the local model with `bash scripts/delegate.sh T-NNN "<message>" <files…>` (see `CLAUDE.md` §4). Claude writes the message, reviews the diff and runs the acceptance check.
  - `CLAUDE` — Claude Code implements directly (platform-heavy, cross-cutting or judgement-heavy work).
  - `HUMAN` — needs the developer (sign-ins, physical devices, real-app checks). Claude prepares everything and asks once, in a batch.
- **Accept** is the command (or manual check) that decides "done". Tests decide, not opinions.
- Work top to bottom unless `Depends` says otherwise. Keep tasks small; split any task that grows beyond ~150 changed lines.

Requirement IDs (P0-xx, FR-xx, CAP-xx…) refer to `docs/spec.md` and `docs/TEST_PLAN.md`.

---

## HUMAN checklist (batch these — Claude asks for them together)

### [x] T-H01 · HUMAN · Run prerequisites script
`powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1` and fix anything it reports. Accept: script ends with "All checks passed".

### [ ] T-H02 · HUMAN · Connect Figma to Claude Code
In the repo: `claude mcp add --transport http figma https://mcp.figma.com/mcp`, start a new Claude Code session, run `/mcp` → figma → Authenticate → Allow access. If the community file can't be read, open it in Figma and **Duplicate to your drafts**, then give Claude the new link. Accept: `claude mcp list` shows figma Connected.
_2026-12-03: file opens in Chrome (signed in, duplicated to Drafts); Figma MCP is added but not yet authenticated. T-002 uses the MCP if authenticated, else reads the file via Chrome._

### [x] T-H03 · HUMAN · Record audio fixtures (CC0)
Record with any recorder at 16 kHz mono WAV (Audacity works) and save in `tests/fixtures/`:
`hello_en_3s.wav` ("Hello, this is a SayAI test."), `bench_en_10s.wav` (any 10 s paragraph), `silence_2s.wav`, `note_en_90s.wav` (90 s of natural speech with pauses). Accept: files exist; `bash scripts/check-fixtures.sh` passes (created in T-007).
_2026-12-03: provided as 48 kHz stereo WAV (hello/bench/silence), `note_en_20s.wav` (8 kHz mono, 24 s) and `sample-speech-1m.mp3`. Originals are kept; T-007 derives 16 kHz mono copies (see T-007)._

### [x] T-H08 · HUMAN · Hold-key trigger + paste check (after T-024)
Run `cargo run -p sayai-platform --example hold_listen` and, within 30 s: hold Caps Lock ~1 s and release (expect one `Start` then one `Stop`, and the Caps Lock light must NOT change); tap Caps Lock quickly (expect "(tap …)" and the light toggles as normal; tap again to turn it back); press Caps Lock+A quickly (expect nothing). Optional: `… --example hold_listen -- Ctrl` checks the Ctrl variant. Then run `cargo run -p sayai-platform --example paste_demo` and click into Notepad within 5 s: expect "Hello from SayAI." to appear and your previous clipboard text to be back afterwards. Reply with the printed lines.

### [ ] T-H04 · HUMAN · Real dictation + insertion check (after T-058)
Run the real build `D:\sxv\release\sayai-desktop.exe` (rebuild with `scripts\vulkan-env.bat pnpm -C apps/desktop tauri build --features vulkan --no-bundle`; it transcribes on the RTX 3050 with `whisper-base-en` from `D:\SayAI\models`). Turn Wi-Fi off once and dictate into Notepad to confirm offline use. Hold Caps Lock, say a sentence, release, in each of: Notepad, VS Code, Chrome (Gmail), Word, Slack/Teams, an elevated Notepad (expect "Copied — press Ctrl+V"). Check the dark pill appears bottom-centre while holding and that typing continues in the target app afterwards (overlay must not steal focus, T-025). Also record one real 10-minute note (Notes → New note → Record; talk, pause once, Stop) and check the transcript and an AI Summarize result (T-088). Note results in `docs/perf-log.md`. Accept: table filled in.

### [ ] T-H05 · HUMAN · Optional online provider key (after T-055)
Create a Groq or OpenAI API key, enter it in SayAI Settings → Speech (not in any file). Accept: "Test connection" succeeds.

### [ ] T-H06 · HUMAN · Optional Claude API key (after T-083)
Enter a Claude API key in Settings → AI (from console.anthropic.com; billed separately from a Claude subscription). Accept: test action succeeds.

### [x] T-H07 · HUMAN · Spike mic + paste check (after T-005)
In the repo, open Notepad, then run `/c/sxt/release/sayai-spike-e2e.exe --model D:/models/sayai/whisper/ggml-base.en.bin --mic 4 --paste` from Git Bash, speak for 4 s, and click into Notepad within 3 s after recording ends. The spike pastes only if Notepad is the foreground window. Accept: your words appear in Notepad; add the result to `docs/perf-log.md` T-005 entry.

---

## Phase 0 — Foundations (T-000 – T-009)

### [x] T-000 · CLAUDE · Verify environment
Run `bash scripts/doctor.sh` (already in the repo: checks Rust, Node, pnpm, Git, CMake, LLVM/libclang, Vulkan SDK, Ollama + worker model, aider, Claude Code, test model folder). Record versions in `progress.log`.
Accept: doctor prints all OK, or missing items are listed for T-H01.

### [x] T-001 · CLAUDE · Scaffold the monorepo
Cargo workspace (`crates/*`, `apps/desktop/src-tauri`), pnpm workspace, Tauri 2 + React + TS + Vite app in `apps/desktop` (use `pnpm create tauri-app` options: React, TypeScript, pnpm, then move into place). Add empty crates: `sayai-core`, `sayai-audio`, `sayai-stt`, `sayai-ai`, `sayai-models`, `sayai-store`, `sayai-platform`, each with `lib.rs` and one passing test. Tauri identifier `app.sayai.desktop`, product name `SayAI`, Rust package name of `src-tauri` = `sayai-desktop` (scripts and Accept commands rely on this name). Add `ts-rs` and `serde` to `sayai-core` now so LOCAL tasks don't need to add dependencies.
Accept: `cargo test --workspace --exclude sayai-desktop` and `pnpm -C apps/desktop build` succeed.

### [x] T-002 · CLAUDE · Figma sync (needs T-H02)
Run `/figma-sync`. Read the file starting at node `7002:5433`; list frames; fill `docs/UI_SPEC.md` §3 mapping; extract colours/type/spacing/radius/shadows into §4 and `apps/desktop/src/styles/tokens.css` (light + dark); choose SayAI's own primary colour (ADR-014); export icons that are generic (mic, pause, stop, check, warning, cloud) as SVG into `apps/desktop/src/assets/icons/` only if license allows; record license in `docs/CREDITS.md`.
Accept: UI_SPEC §3 has no `_tbd_` rows for screens that exist in Figma; tokens.css has both themes; `pnpm -C apps/desktop build` passes.

### [x] T-003 · CLAUDE · Tooling and fast gate
Add: rustfmt + clippy config, ESLint (typescript-eslint, react-hooks), Prettier, Vitest + Testing Library + jsdom, Tailwind (reading tokens.css variables), path alias `@/`. Create `scripts/check.sh` (already drafted) wiring: `cargo fmt --check`, `cargo clippy -D warnings` (workspace minus desktop), `cargo test` (minus desktop, minus whisper), `pnpm lint`, `pnpm typecheck`, `pnpm test --run`.
Accept: `bash scripts/check.sh` passes on the scaffold.

### [x] T-004 · LOCAL · Formatting helpers (TS)
Create `apps/desktop/src/lib/format/{bytes,duration,date}.ts` with tests: `formatBytes(547_000_000) → "547 MB"` (SI units, 0–1 decimals), `formatDuration(754_000) → "12:34"`, `formatEta(seconds)`, `formatRelativeDate(iso, now)`.
Accept: `pnpm -C apps/desktop test --run src/lib/format`.

### [x] T-005 · CLAUDE · Spike: mic → whisper → paste (throwaway)
In `spikes/e2e` (excluded from workspace): cpal record 3 s → resample to 16 kHz → whisper-rs (`ggml-base.en.bin` from `D:\models\sayai\whisper`) → arboard + enigo paste into Notepad after 3 s delay. Try CPU, then `vulkan` feature; record build steps, timings and RTF in `docs/perf-log.md`. Confirm or reject ADR-011.
Accept: text appears in Notepad; perf-log entry written; ADR-011 status updated.

### [x] T-006 · LOCAL · Catalogue JSON schema validator (Rust, pure)
In `sayai-core/src/catalogue.rs`: serde structs matching `docs/MODEL_STRATEGY.md` §4.2; `fn parse_catalogue(json: &str) -> Result<Catalogue, SayAIError>` that rejects: duplicate IDs, bad file names (regex `^[A-Za-z0-9._-]{1,128}$`), non-https URLs, `size_bytes == 0` when `sha256` is set. Tests for each rule.
Accept: `cargo test -p sayai-core catalogue`.
Depends: T-010.

### [x] T-007 · LOCAL · Fixture checker script
`scripts/check-fixtures.sh`: verifies each required WAV in `tests/fixtures/` exists and is RIFF/WAVE PCM 16-bit (walk chunks; files contain `JUNK` before `fmt `), and prints rate/channels/duration. Any rate/channel count is accepted (the audio pipeline resamples); the 16 kHz mono derivatives in `tests/fixtures/16k/` (generated by a small Rust example in `sayai-audio`, T-022) are checked for 16 kHz mono. No extra deps.
Accept: script passes with T-H03 files; fails with a clear message when one is missing.

---

## Phase 1 — Core domain (T-010 – T-019)

### [x] T-010 · LOCAL · Error codes and SayAIError
`sayai-core/src/error.rs`: `enum ErrorCode` (all codes in `docs/ARCHITECTURE.md` §12, `SCREAMING_SNAKE_CASE` serde), `struct SayAIError { code, message, retryable, action: Option<ErrorAction>, details: BTreeMap<String, serde_json::Value> }`, constructors `SayAIError::new(code, msg)`, `.retryable()`, `.with_action()`. Derive `ts_rs::TS` with export.
Accept: `cargo test -p sayai-core error` (serde round-trip + JSON shape test).

### [x] T-011 · LOCAL · Domain types
`sayai-core/src/domain.rs`: `CaptureMode`, `CaptureStatus`, `ProcessingLocation`, `AudioFormat`, `TranscriptSegment`, `TranscriptDocument`, `display_text()` rule (edited > polished > normalized). ts-rs export.
Accept: `cargo test -p sayai-core domain`.

### [x] T-012 · CLAUDE · ts-rs export pipeline
Configure ts-rs to export into `apps/desktop/src/lib/ipc/generated/`; add `scripts/gen-types.sh` (`cargo test -p sayai-core export_bindings`); add a check in `check.sh` that fails if generated files are stale (`git diff --exit-code` on that folder after generation).
Accept: `bash scripts/gen-types.sh && git status --porcelain apps/desktop/src/lib/ipc/generated` is clean after commit.

### [x] T-013 · LOCAL · Settings struct + validation
`sayai-core/src/settings.rs`: `AppSettings` per `docs/API_CONTRACTS.md` §7 with `Default` (hotkey `Ctrl` hold-key with `holdMs` 300 — ADR-015, mode hold, paste method, restore on, delay 400, retention forever, keepAudio false, autoPolish off, unload 10 min) and `validate()` (absolute model root, delay 100–2000, known enum values, hotkey parse via T-014).
Accept: `cargo test -p sayai-core settings`.

### [x] T-014 · LOCAL · Hotkey string parser
`sayai-core/src/hotkey.rs`: parse/format strings like `CommandOrControl+Shift+Space`, `Ctrl+Alt+D`, `F9`; reject duplicates and unknown keys. Also parse **hold-keys** (ADR-015): a single modifier `Ctrl`, `LCtrl`, `RCtrl`, `Alt`, `LAlt`, `RAlt`, `Shift`, `LShift`, `RShift`, `Win` → `HotkeyBinding::HoldKey { key, side: Any|Left|Right }`; combos → `HotkeyBinding::Chord`. Modifier-only combos of 2+ modifiers stay rejected. Returns a normalized struct.
Accept: `cargo test -p sayai-core hotkey`.

### [x] T-015 · LOCAL · Capture state machine (pure)
`sayai-core/src/capture_fsm.rs`: transitions for statuses in API_CONTRACTS §1; events `Start, KeyRepeat, Stop, Cancel, Pause, Resume, AudioDone, TranscribeOk, TranscribeErr, InsertDone, Tick(ms)`. Rules: KeyRepeat while capturing is ignored; Stop within 300 ms of Start → Cancelled with `CAPTURE_TOO_SHORT`; dictation auto-Stop at 120 s; Stop/Cancel idempotent; Pause only in note mode. Table-driven tests incl. CAP-02, CAP-05, CAP-06, CAP-07.
Accept: `cargo test -p sayai-core capture_fsm`.

### [x] T-016 · LOCAL · Text normalization
`sayai-core/src/normalize.rs`: trim, collapse whitespace, remove whisper artefacts (`[BLANK_AUDIO]`, `(music)`, `[ Silence ]`, leading `- `), capitalize first letter, ensure single space after `.?!`. Never change words. Tests with 15+ cases.
Accept: `cargo test -p sayai-core normalize`.

### [x] T-017 · LOCAL · Exporters
`sayai-core/src/export.rs`: `to_txt`, `to_markdown(title, meta, segments)`, `to_json`, `to_srt(segments)`, `to_vtt(segments)` with correct timestamp formats (`HH:MM:SS,mmm` / `HH:MM:SS.mmm`). Segments without times → SRT returns error `INVALID_EXPORT`.
Accept: `cargo test -p sayai-core export` (HIST-02).

### [x] T-018 · LOCAL · Log redaction
`sayai-core/src/redact.rs`: `redact(&str) -> Cow<str>` masking `sk-ant-…`, `sk-…`, `gsk_…`, `Bearer …`, `x-api-key: …` (keep last 4). Tests incl. multiple keys per line and no false positives on normal words.
Accept: `cargo test -p sayai-core redact`.

### [x] T-019 · LOCAL · Endpoint classification + path guard
`sayai-core/src/policy.rs`: `classify_endpoint(url) -> ProcessingLocation` (only literal `localhost`, `127.0.0.0/8`, `::1` are Local; PRIV-07 cases). `sayai-core/src/paths.rs`: `safe_join(root, file_name) -> Result<PathBuf>` (regex, reserved Windows names, no separators/`..`) (MOD-05).
Accept: `cargo test -p sayai-core policy paths`.

---

## Phase 2 — Capture and platform, Windows (T-020 – T-029)

### [x] T-020 · LOCAL · Ring buffer (pure)
`sayai-core/src/ringbuf.rs` (or use `ringbuf` crate wrapper in `sayai-audio`): bounded SPSC f32 buffer with `push_slice` that drops oldest on overflow and returns dropped count; `drain_into(&mut Vec<f32>)`. Tests incl. CAP-08.
Accept: `cargo test -p sayai-core ringbuf`.

### [x] T-021 · LOCAL · Level meter + energy VAD (pure)
`sayai-core/src/vad.rs`: `rms`, `peak`; `EnergyVad { threshold_db, hang_ms, min_speech_ms }` with `process(frame) -> VadEvent {SpeechStart, SpeechEnd, None}`; `trim_silence(samples, rate, pad_ms=200)`. Tests with synthetic sine + silence.
Accept: `cargo test -p sayai-core vad`.

### [x] T-022 · CLAUDE · cpal capture in sayai-audio
Device enumeration (name, id, default flag), open stream at native config, mix to mono f32, push to ring buffer from the callback without allocation; capture pump task (resample with `rubato` to 16 kHz, levels at 15 Hz, VAD); device-lost error → `INPUT_DEVICE_UNAVAILABLE`. Include `MockAudioSource` reading a WAV for tests.
Accept: `cargo test -p sayai-audio` (mock source) + `cargo run -p sayai-audio --example record_5s` writes a playable WAV.

### [x] T-023A · LOCAL · HoldKeyDetector (pure)
`sayai-core/src/hold_key.rs`: detector for ADR-015 hold-keys fed by key down/up/tick with timestamps; table-driven tests.
Accept: `cargo test -p sayai-core hold_key`.

### [x] T-023 · CLAUDE · Global hotkey hold/toggle
In src-tauri: Chords: register with `tauri-plugin-global-shortcut`. Hold-keys (ADR-015, default Ctrl held 300 ms): `sayai-platform` Windows low-level keyboard hook (`WH_KEYBOARD_LL`) on its own thread; pure `HoldKeyDetector` in `sayai-core` (press → arm timer; any other key down before `holdMs` → disarm (Ctrl+C etc. unaffected); timer fires → Pressed; key up → Released; ignore injected events incl. our own Ctrl+V). Table-driven tests for the detector. Map Pressed/Released to FSM events (Pressed repeats → KeyRepeat), toggle mode support, re-register on settings change, error if already taken by another app (show message).
Accept: manual: hold/release logs one Start + one Stop; unit test for event mapping.

### [x] T-024 · CLAUDE · Text insertion (Windows)
`sayai-platform/src/insertion/windows.rs`: foreground window check (skip own process), clipboard snapshot/restore with `arboard`, Ctrl+V with `enigo`, typing fallback, copy-only fallback, idempotency token set. Trait + `MockInserter` + fake clipboard for tests (INS-02, INS-03).
Accept: `cargo test -p sayai-platform insertion` + manual paste into Notepad.

### [x] T-025 · CLAUDE · Overlay window
Second Tauri window `overlay` (transparent, no decorations, always on top, skip taskbar, not focusable; apply `WS_EX_NOACTIVATE` if needed), positioned bottom-centre of the monitor with the cursor; show/hide driven by `capture_state_changed`. React entry `src/overlay/main.tsx` with placeholder UI.
Accept: manual: overlay appears on hold without stealing focus from Notepad (typing continues in Notepad after release).

### [x] T-026 · CLAUDE · Session coordinator v1 (mock STT)
`src-tauri/src/session/coordinator.rs`: wires FSM + audio + MockSttProvider + inserter + events. Commands `start_capture`, `stop_capture`, `cancel_capture`, `get_capture_state`. Integration test with `MockAudioSource` and `MockInserter` (CAP-01, CAP-05, STT-03).
Accept: `cargo test -p sayai-desktop coordinator` + manual hold-to-dictate inserts mock text into Notepad. Then ask for T-H04 (partial, mock text).

### [x] T-027 · LOCAL · Tray icon states (TS/Rust glue)
Tray with menu (Open SayAI, New note, Local-only toggle, Quit) and icon swap on capture state (idle/recording/processing/error icons from `src-tauri/icons/tray-*.png`, placeholders ok).
Accept: `pnpm -C apps/desktop typecheck` + manual check.

### [x] T-028 · LOCAL · IPC wrappers (TS)
`src/lib/ipc/commands.ts` (one typed function per command in ARCHITECTURE §11, initially those that exist) and `events.ts` (`onEvent(name, handler)` returning unlisten). Errors converted to `SayAIErrorException`. Vitest with mocked `@tauri-apps/api/core`.
Accept: `pnpm -C apps/desktop test --run src/lib/ipc`.

### [x] T-029 · LOCAL · Mic test command + level meter component
Rust commands `list_input_devices`, `set_input_device`, `start_mic_test`, `stop_mic_test` (emit `audio_level`; Claude reviews the Rust part). React `LevelMeter` component (bars from rms/peak, reduced-motion static).
Accept: component test + manual meter moves when speaking.

---

## Phase 3 — Models (T-030 – T-039)

### [x] T-030 · LOCAL · Seed catalogue test
`model-catalogue/catalogue.v1.json` already holds the 8 seed artifacts (sizes 0, sha256 null until T-031). Add a test in `sayai-core` that loads the real file with the T-006 parser and checks 8 artifacts, unique IDs, and that every `.en` artifact has `languages == ["en"]`.
Accept: `cargo test -p sayai-core catalogue_seed` (test loads the real file with T-006 parser).

### [x] T-031 · LOCAL · Catalogue hash filler script
`scripts/fill-catalogue-hashes.mjs` (Node 20, no deps): GET `https://huggingface.co/api/models/ggerganov/whisper.cpp/tree/main`, match `path` to `file_name`, write `size_bytes = size` and `sha256 = lfs.oid`, verify sha1 cross-check only if available, print a table; `--check` mode exits 1 if anything differs.
Accept: `node scripts/fill-catalogue-hashes.mjs` updates the file; `--check` passes; commit the filled catalogue.

### [x] T-032 · LOCAL · Hardware profile types (pure)
`sayai-core/src/hardware.rs`: `Fact<T>`, `HardwareProfile`, `GpuInfo` per MODEL_STRATEGY §3, `confidence()` computation, fixture JSONs in `tests/fixtures/hardware/` (5 profiles listed in TEST_PLAN §2).
Accept: `cargo test -p sayai-core hardware`.

### [x] T-033 · CLAUDE · Hardware probe (Windows)
`sayai-platform/src/hardware/`: sysinfo (CPU, cores, RAM), DXGI adapters (name, vendor ID → vendor, dedicated memory, skip software adapter), optional NVML, free disk via `GetDiskFreeSpaceExW` for the model root, runtime capabilities from the stt crate. Command `get_hardware_profile`, `rescan_hardware`.
Accept: manual on the laptop shows Ryzen 7 4800H / 16 GB / RTX 3050 4 GB; unit tests for vendor mapping.

### [x] T-034 · LOCAL · Recommendation engine (pure)
`sayai-core/src/recommend.rs`: implement MODEL_STRATEGY §5 (feasibility, scoring, labels, reasons/warnings text, `suggest_online`). `RecommendationPolicy` holds weights. Snapshot tests per fixture profile (`insta` crate) incl. REC-01, REC-02 and the worked example.
Accept: `cargo test -p sayai-core recommend`.

### [x] T-035 · LOCAL · Disk preflight + model root validation
`sayai-core/src/models_preflight.rs` (pure given inputs): required space rule (size × 1.1 + 200 MB), root must be absolute, existing dir check result passed in. `sayai-models` adds the I/O wrapper (write-test file, free space).
Accept: `cargo test -p sayai-core models_preflight` + `cargo test -p sayai-models preflight`.

### [x] T-036 · CLAUDE · Downloader with resume + verification
`sayai-models/src/download.rs`: reqwest streaming, redirects, Range resume with ETag, streaming SHA-256, progress throttled 250 ms, cancellation token, atomic rename, error mapping. wiremock tests: MOD-02 (interrupt + resume), MOD-03 (mismatch), 404, slow server cancel.
Accept: `cargo test -p sayai-models download`.

### [x] T-037A · CLAUDE · Model folder: suggested default + configurable (developer request)
Pure `suggest_model_root(drives, system_drive, local_app_data)` in sayai-core (non-system fixed drive with most free space ≥ 10 GB → `X:SayAImodels`, else `%LOCALAPPDATA%SayAImodels`); drive listing in sayai-platform; commands `get_model_root` (current + suggested + free space) and `set_model_root` (validated with preflight check_root; persisted with settings once T-046 lands). ADR-016.
Accept: `cargo test -p sayai-core model_root` + this PC suggests `D:SayAImodels`.

### [x] T-037 · CLAUDE · Model manager commands
`download_model`, `cancel_model_download`, `list_installed_models`, `activate_model`, `delete_model` (refuse active), `get_model_root`, `set_model_root`, startup re-verification (missing files → `missing`), persistence via `sayai-store` (T-042). Events `model_download_progress/state`.
Accept: integration test with wiremock + temp dir; manual download of `whisper-base-en` to `D:\models\sayai`.
Depends: T-042.

### [x] T-038 · LOCAL · Benchmark calculation (pure)
`sayai-core/src/benchmark.rs`: `BenchmarkResult { audio_ms, load_ms, process_ms, rtf, backend }`, `latency_fit_from_rtf(rtf)` per MODEL_STRATEGY §5, human text "About 0.15× real time — a 10-second dictation takes about 1.5 s".
Accept: `cargo test -p sayai-core benchmark`.

### [x] T-039 · LOCAL · Recommendation command glue
Command `get_model_recommendations(request)` combining the probe, catalogue, installed models and benchmarks; returns `RecommendationResult`. Claude reviews.
Accept: `cargo test -p sayai-desktop recommendations_cmd` with fixture profile.

---

## Phase 4 — Persistence (T-040 – T-049)

### [x] T-040 · LOCAL · Migration runner
`sayai-store/src/migrate.rs`: embed `migrations/*.sql` (`include_str!`), apply in order in transactions, record in `schema_migrations`, refuse newer DB versions. Tests on temp DB.
Accept: `cargo test -p sayai-store migrate`.

### [x] T-041 · LOCAL · Migrations 0001–0005
Write SQL from `docs/DATA_MODEL.md` exactly (tables, CHECKs, indexes, FTS5). Decision for retention `none`: don't persist dictation sessions at all (record in DECISIONS if changed).
Accept: `cargo test -p sayai-store schema` (asserts tables/indexes exist; FTS5 available).

### [x] T-042 · LOCAL · Repositories: settings, providers, models, jobs
`sayai-store/src/repo/{settings,providers,models,jobs}.rs` with CRUD + tests. Providers repo must reject a `config_json` containing keys named `api_key`, `key`, `token`, `secret` (defence in depth).
Accept: `cargo test -p sayai-store repo`.

### [x] T-043 · LOCAL · Repositories: sessions, transcripts, segments
Insert session + transcript + segments in one transaction; update edited text; delete cascade + FTS removal; list with pagination.
Accept: `cargo test -p sayai-store history`.

### [x] T-044 · LOCAL · Repositories: notes, ai_results, search
Notes CRUD, ai_results insert/list/delete-by-source, `search(query, filters, page)` using FTS5 `MATCH` with prefix terms and bm25 (HIST-01). Escape user query safely (quote terms).
Accept: `cargo test -p sayai-store notes search`.

### [x] T-045 · LOCAL · Retention cleanup
`sayai-store/src/retention.rs`: delete dictation sessions older than policy (notes excluded), remove FTS rows and retained audio paths (return paths for the caller to delete). Tests with fake clock.
Accept: `cargo test -p sayai-store retention`.

### [x] T-046 · CLAUDE · DB wiring in app
Open DB in app data dir with pragmas, run migrations at startup (error screen if refused), `spawn_blocking` access pattern, startup retention task + every 6 h, interrupted download jobs handling.
Accept: app starts twice with the same DB; integration test for startup.

### [x] T-047 · LOCAL · History commands
`search_history`, `get_transcript`, `update_transcript_text`, `delete_transcript`, `delete_all_history`, `export_transcript` (uses T-017; writes via save dialog path given by UI).
Accept: `cargo test -p sayai-desktop history_cmd`.

### [x] T-048 · LOCAL · Notes commands
`list_notes`, `get_note`, `create_note`, `update_note`, `delete_note`, `export_note`.
Accept: `cargo test -p sayai-desktop notes_cmd`.

### [x] T-049 · CLAUDE · Settings commands + secrets
`get_settings`, `update_settings` (validate, persist, emit `settings_changed`, re-register hotkey), `set_secret`/`delete_secret`/`has_secret` with `keyring` (service `SayAI`), mask metadata. Test PRIV-04 (DB dump + log scan for the fake key).
Accept: `cargo test -p sayai-desktop settings_cmd secrets`.

---

## Phase 5 — Speech providers + session engine (T-050 – T-059)

### [x] T-050 · CLAUDE · SpeechProvider trait, registry, contract tests
`sayai-stt`: trait per API_CONTRACTS §2.1, registry (by id), `contract_tests.rs` macro every provider runs (empty audio → empty result not error; cancellation honoured; error mapping), `MockSttProvider`. (Trait and `MockSttProvider` landed early with T-026; `session_id` is a `String`, not `Uuid`. Remaining: registry + contract-test macro.)
Accept: `cargo test -p sayai-stt`.

### [x] T-051 · LOCAL · WAV encoder (pure)
`sayai-core/src/wav.rs`: f32 mono → 16-bit PCM WAV bytes (RIFF header), resample not included. Round-trip test with a reader.
Accept: `cargo test -p sayai-core wav`.

### [x] T-052 · LOCAL · OpenAI-compatible STT adapter
`sayai-stt/src/openai_compat.rs`: multipart request per API_CONTRACTS §2.2, presets table (data), verbose_json/json mapping with offset, error mapping (STT-04, STT-05), 24 MB guard, timeout. wiremock tests. Claude reviews.
Accept: `cargo test -p sayai-stt openai_compat`.

### [x] T-053 · CLAUDE · Whisper local provider (feature `whisper`)
`sayai-stt/src/whisper_local.rs`: load model lazily on a dedicated thread, keep warm, unload after idle, backend selection with CPU fallback, params per ARCHITECTURE §6.1, segments with timestamps, cancellation via abort callback. Integration test behind feature using `ggml-tiny.en.bin` from `SAYAI_TEST_MODEL_DIR`.
Accept: `bash scripts/check.sh --whisper` transcribes `hello_en_3s.wav` containing "test".

### [x] T-054 · CLAUDE · PolicyGate + Local-only enforcement
`src-tauri/src/policy.rs` per ARCHITECTURE §6.3; every provider invocation and AI call goes through it; tests PRIV-01 with mock call counters (cloud mocks = 0 calls; loopback mock works).
Accept: `cargo test -p sayai-desktop policy`.

### [x] T-055 · LOCAL · Speech provider commands
`list_speech_providers`, `save_speech_provider` (secret stored via T-049, config without key), `delete_speech_provider`, `test_speech_provider` (sends `silence_2s.wav`; empty result = OK). Connection tests (wiremock): 200 → ok; 401/403 → `CLOUD_PROVIDER_AUTH_FAILED`; 404 model → `STT_PROVIDER_REJECTED`; 429 → `CLOUD_PROVIDER_RATE_LIMITED` (retryable); timeout → `STT_PROVIDER_TIMEOUT`; connection refused → `STT_PROVIDER_UNAVAILABLE`; key never appears in error/log text, `select_speech_provider`.
Accept: `cargo test -p sayai-desktop speech_providers_cmd`.

### [x] T-056 · CLAUDE · Coordinator v2 (real providers, persistence, notes chunking)
Replace mock with registry; persist sessions/transcripts (respect retention); note mode: VAD/30 s chunking, offsets, pause/resume (NOTE-02), segments appended and emitted; dictation 120 s limit; model-missing errors (STT-01/02). Integration tests with MockAudioSource + MockSttProvider.
Accept: `cargo test -p sayai-desktop coordinator` all scenarios.

### [x] T-057 · LOCAL · Auto-polish step (pure orchestration helper)
`sayai-core/src/polish.rs`: decide whether to polish given settings, policy result and provider location; returns `PolishDecision { Run(provider) | Skip(reason) }`; tests incl. AI-04.
Accept: `cargo test -p sayai-core polish`.

### [x] T-058 · CLAUDE · Real end-to-end dictation
Wire T-053 into the running app; manual: offline (Wi-Fi off) dictation into Notepad with `whisper-base-en`, then `large-v3-turbo-q5_0` on Vulkan; log latency p50/p90 in perf-log.
Accept: manual + perf-log entry. Then ask for T-H04 (real text).

### [x] T-059 · LOCAL · Cloud disclosure record
Store per-provider "disclosure accepted" flag in provider config; command `accept_provider_disclosure`; coordinator refuses cloud provider use until accepted (`CLOUD_DISCLOSURE_REQUIRED` → add code).
Accept: `cargo test -p sayai-desktop disclosure`.

---

## Phase 6 — UI (T-060 – T-079)
Every UI task: use tokens/components, handle all states (UI_SPEC §10), keyboard + aria, Vitest test per component/page with mocked IPC.

### [x] T-060 · CLAUDE · App shell, routing, theming, logo placeholder
React Router routes from UI_SPEC §2, Sidebar, PageHeader, theme switch (system/light/dark via `data-theme`), Toast system, Zustand store skeleton, TanStack Query client, placeholder SayAI logo SVG.
Accept: `pnpm -C apps/desktop test --run` + app shows all empty routes.

### [x] T-061 · LOCAL · UI primitives batch 1
Button, IconButton, Input, PasswordInput, Select, Switch, Checkbox (one file each in `components/ui`, with tests).
Accept: `pnpm -C apps/desktop test --run src/components/ui`.

### [x] T-062 · LOCAL · UI primitives batch 2
Card, Badge (local/cloud/status variants), Chip, Tooltip, Dialog, Drawer, ProgressBar, Spinner, Skeleton, EmptyState.
Accept: same as T-061.

### [x] T-063 · LOCAL · UI primitives batch 3
KeyCap, HotkeyRecorder (captures a combo, shows conflicts), Waveform, Table (sortable, virtualised via `@tanstack/react-virtual`), PathField (shows path in mono + Change button calling dialog plugin), StatTile.
Accept: same as T-061.

### [x] T-064 · LOCAL · Overlay UI
`src/overlay/Overlay.tsx` implementing UI_SPEC §6 states from `capture_state_changed`, `audio_level`, `insertion_result`; provider badge; Esc cancels.
Accept: component tests for every state.

### [x] T-065 · LOCAL · Onboarding S1–S2
Welcome/privacy copy; mic selection + LevelMeter + 3 s test.
Accept: page tests.

### [x] T-066 · LOCAL · Onboarding S3 hardware cards
Cards per UI_SPEC §7 S3 incl. unknown states and source tooltips.
Accept: page tests with fixture profiles (known + unknown).

### [x] T-067 · CLAUDE · Onboarding S4 model choice + download
Recommendation card, alternatives, online option, folder picker with validation, D3 confirm, inline progress/resume.
Accept: page tests with mocked events; manual run on laptop.

### [x] T-068 · LOCAL · Onboarding S5 try-it
Hotkey KeyCap, result box filled from `transcript_completed`, success state, toggle-mode link; onboarding completion flag in settings.
Accept: page tests.

### [x] T-069 · LOCAL · Home S6
Stats tiles (computed in a pure TS helper with tests), recent list, New note button, provider card.
Accept: page tests.

### [x] T-069a · CLAUDE · Move hand-typed IPC types into sayai-core (review T-065..T-069)
`commands.ts` hand-types `Note`, `NoteListItem`, `HistoryEntry`, `SpeechProviderInput`, `SpeechProviderInfo` and the page argument, mirroring structs in the desktop crate. Move these structs to `sayai-core` with `#[derive(TS)] #[ts(export)]` (CLAUDE.md §5), use them from the desktop commands, import the generated types in `commands.ts` and delete the hand-written copies.
Accept: `bash scripts/check.sh`; no `interface` mirroring a Rust struct remains in `commands.ts`.

### [x] T-070 · LOCAL · History S7
Search with debounce (200 ms), filters, virtualised list, row actions, empty state, delete all with typed confirmation.
Accept: page tests.

### [x] T-071 · LOCAL · Transcript detail S8
Editable text with save, version toggle (raw/polished/edited), metadata, segments, export menu, delete.
Accept: page tests.

### [x] T-072 · LOCAL · Notes list S9 + editor S10 (without AI panel)
Live transcript pane from events, typed notes textarea with autosave (1 s debounce), record/pause/stop controls, title edit.
Accept: page tests.

### [x] T-073 · CLAUDE · Models page S11
Sections per UI_SPEC §7 S11; activate/delete flows; folder change with explanation that existing models stay where they are.
Accept: page tests + manual.

### [x] T-074 · CLAUDE · Benchmark command + UI
`run_benchmark(artifactId)` using `bench_en_10s.wav`, stores `model_benchmarks`, feeds recommendations; button + result text on Models page.
Accept: manual on laptop; perf-log entry with RTF per backend.

### [x] T-075 · LOCAL · Settings S12 General + S13 Audio
Hotkey recorder, mode, language, launch at login (autostart plugin), theme, close to tray; audio device select + meter + test.
Accept: page tests.

### [x] T-076 · LOCAL · Settings S14 Speech providers
Provider list, add/edit form with presets, password field, test connection, D1 disclosure on first save, set default.
Accept: page tests.

### [x] T-077 · LOCAL · Settings S16 Privacy
Local-only switch with explanation, retention select, keep audio, record app name, delete all.
Accept: page tests.

### [x] T-078 · LOCAL · Error and offline states sweep
Map every `ErrorCode` to user copy + action in `src/lib/errors.ts` (single table); ensure each page shows it consistently.
Accept: test that every ErrorCode from generated types has an entry.

### [x] T-079 · CLAUDE · UI review against Figma
Compare each implemented screen with its Figma frame (Figma MCP screenshots/specs); fix spacing/typography/token mismatches; update UI_SPEC deviations column.
Accept: deviations documented; `bash scripts/check.sh` passes.

---

## Phase 7 — AI and Notes (T-080 – T-089)

### [x] T-080 · CLAUDE · AiProvider trait, registry, contract tests, mock
Per API_CONTRACTS §3.1; streaming via mpsc; cancellation.
Accept: `cargo test -p sayai-ai`.

### [x] T-081 · LOCAL · Prompt templates (pure)
`sayai-core/src/prompts.rs`: templates per API_CONTRACTS §3.3 with id@version, delimiter wrapping, builder functions; tests that transcript text is always inside delimiters.
Accept: `cargo test -p sayai-core prompts`.

### [x] T-082 · LOCAL · OpenAI-compatible chat adapter (Ollama)
`sayai-ai/src/openai_chat.rs`: `/chat/completions` streaming SSE parsing (`data:` lines, `[DONE]`), `/models` listing, error mapping (AI-03). wiremock tests.
Accept: `cargo test -p sayai-ai openai_chat`.

### [x] T-083 · CLAUDE · Anthropic adapter
`sayai-ai/src/anthropic.rs`: Messages API with streaming (`message_start`, `content_block_delta`, `message_delta` usage, `message_stop`, `error`), headers, model IDs from config, error mapping (AI-01/02). wiremock tests.
Accept: `cargo test -p sayai-ai anthropic`.

### [x] T-084 · LOCAL · AI commands
`list_ai_providers`, `save_ai_provider`, `delete_ai_provider`, `test_ai_provider`, `list_ai_models`, `run_text_action` (returns requestId, emits deltas, stores `ai_results`), `cancel_text_action`. All through PolicyGate.
Accept: `cargo test -p sayai-desktop ai_cmd`.

### [x] T-085 · CLAUDE · Auto-polish in coordinator
Use T-057 decision; run cleanup with timeout (default 8 s; on timeout insert normalized text and notify); store `polished_text`.
Accept: integration tests incl. AI-04 + timeout path.

### [x] T-086 · LOCAL · AI panel component
UI_SPEC §8: action chips, provider/model select, streaming output (Markdown render without raw HTML), Copy/Insert/Replace (diff preview)/Discard, previous results.
Accept: component tests with mocked events.

### [x] T-087 · LOCAL · Settings S15 AI
Ollama detection (`test_ai_provider`), model dropdown, Claude key field with mask, model ID fields, defaults, Auto-polish toggle with cloud warning.
Accept: page tests.

### [x] T-088 · CLAUDE · Notes end-to-end
Notes hotkey (optional), AI panel in note editor, insert results into note body; 30-min accelerated test (NOTE-01) for memory bounds.
Accept: integration test + manual 10-minute real note.

### [x] T-089 · LOCAL · Export notes with AI results
Markdown export includes title, metadata, transcript with timestamps, typed notes, and selected AI results as sections.
Accept: `cargo test -p sayai-core export_note`.

---

## Phase 8 — Hardening and release (T-090 – T-099)

### [x] T-090 · CLAUDE · Logging setup
`tracing` with rolling files in app log dir, redaction layer (T-018), no transcript/prompt logging (enforced by a test that runs a dictation with a marker phrase and scans logs).
Accept: `cargo test -p sayai-desktop logging_privacy`.

### [x] T-091 · LOCAL · Privacy test suite
Automate PRIV-01..07 where possible in `src-tauri/tests/privacy.rs`.
Accept: `cargo test -p sayai-desktop privacy`.

### [x] T-092 · LOCAL · Accessibility pass
axe checks in Vitest (`vitest-axe`) for every page; fix violations; keyboard navigation order.
Accept: `pnpm -C apps/desktop test --run a11y`.

### [x] T-093 · CLAUDE · Crash/edge recovery
Device unplug during dictation and note (CAP-03), sleep/resume, Ollama stopped mid-stream, disk full during download. Fix what breaks.
Accept: manual checklist in perf-log + regression tests where possible.

### [x] T-094 · CLAUDE · Performance pass
Measure TEST_PLAN §5 metrics; fix hot spots (model warm-keeping, IPC event rates).
Accept: perf-log entries; no regression vs Phase 5 baseline.

### [~] T-095 · CLAUDE · Windows installer
Tauri bundle NSIS + MSI, icons, app metadata, autostart option, uninstall keeps models unless the user chooses to delete them. Code signing documented (certificate is a HUMAN step).
Accept: installer installs/uninstalls on a clean Windows user profile.

### [x] T-096 · LOCAL · User docs
`docs/user/getting-started.md`, `troubleshooting.md` (mic permission, hotkey conflicts, elevated apps, Vulkan issues, Ollama), `privacy.md` (plain language).
Accept: Claude review.

### [x] T-097 · CLAUDE · Release checklist
Tick `docs/spec.md` §14 and TEST_PLAN §6; write `CHANGELOG.md` v0.1.0.
Accept: all boxes ticked or explicitly deferred with reason.

---

## Phase 9 — Power features (T-100 – T-129)

Goal: complete the feature set expected of a best-in-class dictation app and keep our extras (notes, AI actions, history editing, model advice, Hinglish, Local-only). Owners: LOCAL = local Ollama worker (gemma4:12b) or a small Claude subagent (haiku/sonnet); CLAUDE = lead engineer.

### [x] T-100 · LOCAL · Local filler-word removal
`sayai-core::fillers::remove_fillers(text, lang) -> String`: drops standalone "um", "uh", "erm", "hmm", "uhh", "umm" (any case, with trailing comma) for English/Hinglish; never touches words inside other words ("umbrella", "hummus"); fixes spacing/capitalization after removal. Setting `removeFillers: bool` (default true) in AppSettings; applied after `normalize_transcript` in the coordinator.
Accept: `cargo test -p sayai-core fillers` (≥ 12 cases incl. "Umbrella", "um, so", "UH", "hmm-hmm").

### [x] T-101 · LOCAL · Custom words (vocabulary)
Setting `vocabulary: Vec<String>` (max 200 entries, each ≤ 48 chars, trimmed, deduped). Passed to Whisper as the initial prompt ("Vocabulary: SayAI, Kubernetes, …"), combined with the Hinglish prompt when both apply (≤ 800 chars total). Speech settings: "Custom words" list editor (add, remove, paste many).
Accept: core tests for prompt building/limits; UI test for add/remove; `bash scripts/check.sh`.

### [x] T-102 · CLAUDE · Silence check and "mic sends only silence" warning
Before transcribing a dictation, compute speech frames with the energy VAD; if the whole clip has < 150 ms of speech, skip transcription (no invented "Thank you."), show notice "Nothing was heard. Check your microphone." When three sessions in a row are pure digital silence (RMS < 1e-5), notice "Your microphone is sending only silence."
Accept: coordinator tests (silent clip → no provider call, no insertion; quiet speech still transcribed).

### [x] T-103 · CLAUDE · Silero VAD
Replace the energy VAD for speech detection with Silero VAD v5 (ONNX, bundled ~2 MB) behind the same trait; energy VAD stays as fallback. Used by T-102 and note chunking.
Accept: VAD tests on fixtures (speech vs silence vs noise); perf: < 1 ms per 30 ms frame.

### [x] T-104 · CLAUDE · Start/stop sound cues
Short start, stop and error sounds (bundled, < 30 KB each, original), played without blocking capture. Settings › General: "Sound cues" switch (default on), volume, custom sound files (WAV).
Accept: unit test for cue selection; manual check (HUMAN T-H07 list).

### [x] T-105 · CLAUDE · Keep audio + playback
Implement `retention.keepAudio`: save each dictation/note recording as 16 kHz mono WAV under the data folder, linked to the transcript; deleted with the transcript and by retention. TranscriptPage: play/pause, scrub, "Open file location". Privacy settings switch (S16).
Accept: store tests (save, delete cascades, retention); UI test with mocked audio.

### [x] T-106 · CLAUDE · Transcribe audio files
"Import audio…" on History and Notes: wav, mp3, m4a/aac, ogg/opus, webm, flac (symphonia), any length (chunked like notes), progress + cancel; result saved to History (or a new note).
Accept: decode tests per format fixture (short generated files); end-to-end test with mock STT.

### [x] T-107 · LOCAL · Custom model discovery
Any `ggml-*.bin` in the model folder that is not in the catalogue is listed under Installed as "Custom" (name from file, size, "Unverified"), usable and deletable.
Accept: models-crate tests with temp folder; Models page test.

### [x] T-108 · CLAUDE · Parakeet / Moonshine CPU engine
Second local engine for PCs without a good GPU (Parakeet TDT 0.6B v3, Moonshine base), via sherpa-onnx or transcribe.cpp (spike first, record ADR). Catalogue entries with hashes; recommendation prefers it on CPU-only machines.
Accept: ADR + engine contract tests + perf-log CPU numbers better than Whisper base on CPU.

### [x] T-109 · CLAUDE · GPU selection
List GPUs (DXGI + Vulkan device index); Settings › Speech: "Graphics card" (Automatic / each device / CPU only). Passed to whisper `gpu_device`.
Accept: unit tests for mapping; manual check on this laptop (iGPU + RTX 3050).

### [x] T-110 · CLAUDE · Paste options
Settings › General › Advanced: paste method (Ctrl+V, Shift+Insert, type characters), delay before paste (0–500 ms), clipboard restore delay (100–2000 ms), "Don't restore clipboard".
Accept: inserter tests for each method/timing with the mock desktop.

### [x] T-111 · LOCAL · Overlay position
Setting `overlayPosition`: bottom-center (default), top-center, bottom-left, bottom-right, top-left, top-right, hidden. Applied on show; hidden still keeps tray state + sounds.
Accept: pure position function tests (multi-monitor, taskbar); settings UI test.

### [x] T-112 · CLAUDE · Tray menu: language and model quick switch
Tray submenus "Language" (common list + current) and "Model" (installed), checkmarks on current; changes saved like Settings.
Accept: tray menu model tests.

### [x] T-113 · CLAUDE · Command line control
`sayai --toggle | --start | --stop | --cancel | --start-hidden | --note` forwarded to the running instance (single-instance args). Documented in docs/user.
Accept: arg parser tests; manual check.

### [x] T-114 · CLAUDE · Post-processing hook
Opt-in (Settings › Advanced, off by default, explicit warning): a user-chosen executable gets the transcript on stdin and its stdout is inserted; 10 s timeout, original text on failure/empty output. Works in Local-only mode (it runs on this computer). Logged by status only.
Accept: tests with a fake script (echo, timeout, non-zero exit).

### [x] T-115 · CLAUDE · Interface translations infrastructure
i18n layer (react-i18next or a tiny typed dictionary — decide, ADR); all UI strings moved to `locales/en.json`; language picker in Settings › General ("App language"); falls back to English.
Accept: tests: no hard-coded user-visible strings in pages (lint rule or test), switch language at runtime.

### [x] T-116 · LOCAL · Hindi interface
`locales/hi.json` complete; reviewed by Claude for tone (simple, everyday Hindi; keep "SayAI", "Whisper", key names in English).
Accept: key-coverage test (hi has every en key).

### [x] T-117 · CLAUDE · Automatic updates
tauri-plugin-updater with signed artifacts; check on start (daily) + Settings "Check for updates"; banner with release notes; install on restart. Public key in config, private key never in repo (HUMAN T-H08 creates it and the release endpoint).
Accept: updater config builds; UI test for banner states.

### [x] T-118 · CLAUDE · Debug panel
Ctrl+Shift+D opens a debug panel: versions, GPU/backend, model, last 20 timing lines (perf target), log folder button, "Copy diagnostics" (no transcript text).
Accept: test that diagnostics contain no user text.

### [x] T-119 · CLAUDE · Distribution
winget manifest (`manifests/` template), release workflow doc, checksums file in release.
Accept: `winget validate` passes (HUMAN submits).

### [ ] T-120 · CLAUDE · Phase 9 review and feature checklist
Re-check every Phase 9 feature; perf-log; docs/user updated; CHANGELOG 0.2.0.
Accept: parity table in docs/perf-log.md all ✓ or deferred with reason.

### [ ] T-H07 · HUMAN · Listen to sound cues; test import of your own audio files

### [ ] T-H08 · HUMAN · Update signing key and release hosting
Run `pnpm -C apps/desktop tauri signer generate`, keep the private key in a password manager, give Claude the public key and the URL where releases will be hosted (e.g. GitHub Releases).

### [x] T-121 · SUBAGENT · AI setup step: Ollama check/install, suggested model for this PC, API keys (onboarding + Settings › AI)
### [x] T-122 · CLAUDE · Developer feedback: sidebar without engine chip/hotkey hint; note times; audible sound cues
### [x] T-123 · CLAUDE · Rename the product to Boop (user-visible everywhere; storage names kept — see progress.log)
### [ ] T-124 · CLAUDE · Installers: Windows NSIS/MSI built locally; macOS dmg via CI/build-mac.sh

---

## Phase 10 — macOS and Linux (T-130 – T-149)

### [x] T-130 · CLAUDE · Platform abstraction audit
List every Windows-only path (hotkey hook, insertion, hardware probe, credential store, autostart, tray icon format, overlay focus); define traits in sayai-platform with Windows impls unchanged.

### [x] T-131 · CLAUDE · macOS hotkeys (CGEventTap) + Accessibility permission onboarding step
### [x] T-132 · CLAUDE · macOS text insertion (CGEvent paste, clipboard restore)
### [x] T-133 · CLAUDE · macOS Metal Whisper build + hardware probe (sysctl, Metal devices)
### [x] T-134 · CLAUDE · macOS bundle (dmg, notarization documented — HUMAN Apple ID)
### [ ] T-135 · CLAUDE · Linux X11 (xdotool/enigo) + Wayland (wtype/ydotool) insertion, global hotkeys via evdev/portal
### [ ] T-136 · CLAUDE · Linux packages (deb, rpm, AppImage) + Vulkan/CPU
### [~] T-137 · CLAUDE · Cross-platform CI matrix (installers workflow done; test matrix pending)

---

## Later (P1/P2 — not MVP)

- Dictation: skip transcription when the energy VAD finds no speech in the whole clip, so room noise never turns into an invented "Thank you." (needs tuning with real voices; digital silence already yields nothing).
- CPU fallback speed: try `audio_ctx` sized to the clip for short dictations (CPU ~1.2 s for 3 s of audio on base.en).

- Privacy: "Keep audio recordings" (+ folder) — `retention.keepAudio` exists in settings but nothing writes audio files yet; add capture-side saving, then the S16 switch.
- Privacy: "Record which app I dictated into" — needs a setting and foreground-app capture (`capture_sessions.target_app` column exists); then the S16 switch.

- Per-app writing styles (Formal / Casual / Very casual for messages, work chats, email). Figma: `Wisperflow_Styles_Responsive` frames. Spec ref: none yet.

---

## Phase 11 — Command mode (branch feature/command-mode)

### [x] T-150 · CLAUDE · Command mode: select text, hold the command hotkey (default Ctrl+Alt+Space), speak an instruction, release → AI result replaces the selection
### [ ] T-151 · HUMAN · Try Command mode in real apps (Notepad, browser text box, Word, Slack): shorten, translate to Hindi, bullets, reply
### [x] T-160 · CLAUDE · Command key = hold Ctrl (0.5 s, cancelled by any other key, even after it qualifies); selection → edit, nothing selected → voice control (ADR-020)
### [x] T-161 · SUBAGENT · Voice-control parser: phrase → ComputerAction (sayai-core::voice_control), offline, tested
### [x] T-162 · SUBAGENT · Voice-control executor: keys, typing, scroll, clicks, named shortcuts, app launch from Start menu / Applications (Windows + macOS)
### [x] T-163 · CLAUDE · AI fallback: unknown phrase → one ComputerAction (validated JSON) via the selected provider
### [ ] T-164 · LATER · "click <name>" via UI Automation / AX API
- Live dictation like Win+H (parked 2026-12-06; plan in docs/FUTURE_PLAN.md §2): experiment → live preview in the pill → "As I pause" dictation mode with Undo dictation. Not planned: a word-by-word input method.

---

## Phase 12 — Hinglish done right (branch feature/hinglish; plan in docs/HINGLISH_PLAN.md)

Decided 2026-12-06 (developer), from the benchmark: **one Hinglish model, Swift**, used as it comes
(its own spelling, no prompt, no extra processing). Stock Base in today's Hinglish mode: 86.7% WER;
Swift: 49.1% (loose 41.7%), Roman only, 12.5× real time on GPU, 148 MB.

### [x] T-170 · CLAUDE · Hinglish test set: 150 code-mixed clips (16 min, 24 speakers) sampled from the MUCS 2021 Hindi-English test split (OpenSLR 104, CC BY-SA 4.0) into D:/boop-testdata/mucs-hinglish (manifest.json; not committed). Roman references by local gemma4:12b, spot-checked.
### [x] T-171 · CLAUDE · Benchmark: sayai-core::asr_score (strict + loose Roman WER, Devanagari WER) + sayai-stt example hinglish_bench. Results in progress.log.
### [ ] T-172 · HUMAN · Upload the converted Swift model to a GitHub release in suraj-singh-in/boop (e.g. tag `models-1`): file `D:/boop-testdata/models/swift-ggml/ggml-swift-hinglish-f16.bin` renamed `ggml-hinglish-swift.bin`, 147,951,465 bytes, SHA-256 4e9caa5f4b0416824d7cbeec22a37ef78a05e4b0189864eed65cd56d81c6b0a8. Tell Claude the asset URL.
### [ ] T-173 · CLAUDE · Catalogue entry "Hinglish (Swift)": Whisper GGML, 148 MB, the release URL + checksum, language hinglish only, licence Apache-2.0 with credit to Oriserve (About + docs/THIRD_PARTY). Accept: catalogue tests; download + checksum verified in the app.
### [ ] T-174 · CLAUDE · Switching the language to Hinglish (Settings, tray, onboarding) tells the user: "Hinglish uses the Swift model (148 MB), made for Hindi-English speech. Download it now?" → downloads it and uses it for Hinglish sessions. Until it's downloaded (declined, offline, failed), Hinglish keeps today's behaviour. Accept: UI tests for the notice and both answers; Rust test that a Hinglish session picks Swift when installed.
### [ ] T-175 · CLAUDE · No prompt for Swift: Hinglish sessions on Swift send neither the Hinglish example nor Custom words (any prompt makes Swift output "reason"); the Custom words page notes they don't apply to Hinglish. Accept: provider test (no prompt for Swift), UI test for the note; bench confirms 49.1% on 150 clips.
### [ ] T-176 · HUMAN · Dictate Hinglish with Swift in real apps (WhatsApp Web, Notepad); try Auto-polish on and off and report whether polish keeps Hinglish or turns it into English.
### [ ] T-177 · CLAUDE · Phase 12 review, docs (ADR-021: Hinglish = Swift, no prompt), README language section, progress.log.
- Dropped by the developer (2026-12-06): Apex, spelling normaliser/rules, Devanagari output, per-app script switching, Custom words as find-and-replace for Hinglish.
- Later: opt-in online Hinglish provider (e.g. Sarvam) with the user's own key — new external endpoint, own task.
