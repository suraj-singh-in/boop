# Test Plan & Release Gates

**Version:** 1.1 · 2026-12-03

## 1. Test layers

| Layer | Where | Tooling | Runs in `scripts/check.sh` |
|---|---|---|---|
| Unit (pure logic) | `crates/sayai-core` | `cargo test` | Yes |
| Unit (adapters with fakes) | other crates | `cargo test`, `wiremock` for HTTP | Yes (whisper feature excluded) |
| Contract | `sayai-stt`, `sayai-ai` | Shared test suite every provider must pass (`contract_tests.rs`) run against mocks | Yes |
| Persistence | `sayai-store` | In-memory / temp-file SQLite | Yes |
| UI components | `apps/desktop/src` | Vitest + Testing Library; IPC mocked | Yes |
| Integration (no hardware) | `apps/desktop/src-tauri/tests` | Coordinator with mock audio source + mock providers + temp DB | Yes |
| Whisper integration | `sayai-stt` with `--features whisper` | Transcribe `tests/fixtures/hello_en_3s.wav` with `ggml-tiny.en.bin` | No — `scripts/check.sh --whisper` |
| Platform (real devices) | Manual checklist + small Rust example binaries | Windows laptop | No — manual |
| Performance | Benchmark command + long-session script | | No — manual per phase |

Fast gate (`bash scripts/check.sh`) must stay under ~3 minutes on the developer laptop, so the local model loop stays responsive.

## 2. Mocks and fixtures

- `MockAudioSource`: feeds a WAV file through the capture pipeline at real-time or accelerated speed.
- `MockSttProvider`: returns configured text; can delay, fail with any `ErrorCode`, or count calls.
- `MockAiProvider`: streams configured deltas; counts calls.
- `MockInserter`: records inserted texts and tokens.
- `wiremock` servers emulate OpenAI-compatible `/audio/transcriptions` and `/chat/completions` (incl. SSE) and Anthropic `/v1/messages` SSE.
- Fixture hardware profiles (`tests/fixtures/hardware/*.json`): `laptop_rtx3050_16gb.json`, `office_cpu_8gb.json`, `unknown_gpu.json`, `apple_m2_16gb.json`, `low_disk.json`.
- Audio fixtures: short CC0 clips recorded by the developer (`hello_en_3s.wav`, `bench_en_10s.wav`, `silence_2s.wav`, `note_en_90s.wav`).

## 3. Critical scenarios

| ID | Scenario | Expected result | Automated? |
|---|---|---|---|
| CAP-01 | Hold/release push-to-talk | One session, one insertion | Integration (mock) + manual |
| CAP-02 | Repeated Pressed events while holding | Ignored; no second session | Unit (state machine) |
| CAP-03 | Mic unplugged mid-session | Session `failed` with `INPUT_DEVICE_UNAVAILABLE`; app usable | Manual + unit on error mapping |
| CAP-04 | Mic permission denied (Windows privacy setting) | Clear steps to enable; no crash | Manual |
| CAP-05 | Cancel while capturing | Nothing inserted or saved | Integration |
| CAP-06 | Tap shorter than 300 ms | Cancelled as accidental (`CAPTURE_TOO_SHORT`, silent) | Unit |
| CAP-07 | Dictation reaches 120 s | Auto-finalizes and inserts | Integration |
| CAP-08 | Ring buffer overflow | Oldest dropped, `audio_overflow` emitted, memory bounded | Unit |
| STT-01 | No model installed | Prompt to install or choose online provider | Integration |
| STT-02 | Model file deleted outside app | Status `missing`; prompt to re-download | Integration |
| STT-03 | Cancel during inference | No late insertion | Integration |
| STT-04 | OpenAI-compatible 401 / 429 / 500 / timeout | Correct error codes; retry offered | Unit (wiremock) |
| STT-05 | verbose_json segments → offsets correct | Segment times shifted by chunk offset | Unit |
| MOD-01 | Insufficient disk | Blocked before writing | Unit |
| MOD-02 | Interrupted download | Resume with matching ETag, restart otherwise; never registered early | Integration (wiremock with Range) |
| MOD-03 | Checksum mismatch | Rejected; partial deleted | Integration |
| MOD-04 | Model root changed | Existing installs keep working (absolute paths) or move is explicit | Integration |
| MOD-05 | Traversal file name `..\\evil.bin` | Rejected `INVALID_PATH` | Unit |
| REC-01 | Fixture profiles → expected recommendations | Stable, explained output | Unit (snapshot) |
| REC-02 | Unknown RAM/GPU | Confidence low, warnings present, no invented numbers | Unit |
| INS-01 | Target app rejects input (elevated window) | Copy-only fallback + explanation | Manual |
| INS-02 | Clipboard changed during restore delay | Newer clipboard kept | Unit (fake clipboard) |
| INS-03 | SayAI window focused | `skipped_self_focused` | Unit |
| AI-01 | Invalid Claude key | `CLOUD_PROVIDER_AUTH_FAILED`; key not logged | Unit (wiremock) + log scan |
| AI-02 | Anthropic SSE stream | Deltas joined correctly; usage captured | Unit |
| AI-03 | Ollama not running | `AI_PROVIDER_UNAVAILABLE` with "Start Ollama" hint | Unit |
| AI-04 | Auto-polish on + Local-only + Claude selected | Polish skipped with notice; raw text inserted | Integration |
| NOTE-01 | 30-minute note (accelerated fixture) | Segments ordered, timestamps monotonic, memory bounded | Integration |
| NOTE-02 | Pause/resume | No audio captured while paused; timestamps continue correctly | Integration |
| HIST-01 | Search with prefix terms | FTS results ranked | Unit |
| HIST-02 | Export SRT | Valid SRT (index, `HH:MM:SS,mmm --> ...`) | Unit |
| PRIV-01–07 | See `SECURITY_PRIVACY.md` §11 | | Mostly automated |

## 4. Platform matrix (MVP)

| Machine | Required |
|---|---|
| Developer laptop: Windows 11, Ryzen 7 4800H, 16 GB, RTX 3050 4 GB | Full manual pass every phase |
| Windows 10/11 CPU-only, 8 GB (VM or second PC) | Before release |
| Windows with Intel/AMD iGPU only | Before release (Vulkan path) |
| macOS / Linux | Build only in MVP |

Target apps for insertion: Notepad, VS Code, Chrome (Gmail compose, Google Docs), Edge, Microsoft Word, Slack desktop, Teams, Windows Terminal (expect paste confirmation behaviour), an elevated Notepad (expect fallback).

## 5. Performance metrics (recorded per phase in `docs/perf-log.md`)

- Cold/warm app start.
- Model load time per artifact/backend.
- RTF per artifact/backend.
- Key release → text inserted (p50/p90 over 20 dictations of ~5 s).
- Peak RSS during dictation and during a 30-minute note.
- Download throughput and verification time.

Numeric release thresholds are set after the Phase 5 baseline, not before.

## 6. Release gates

- [x] No failing automated test; no critical privacy/security finding. _(check.sh green 2026-12-05)_
- [x] No data corruption in interrupted-download and restart tests. _(T-036, T-046)_
- [x] No duplicate insertion in CAP-01/02/STT-03. _(coordinator tests; single-instance guard)_
- [x] Local-only verified with mock-provider call counts. _(PRIV-01)_
- [x] Every catalogue entry has verified size, SHA-256, source and license. _(T-030 test)_
- [x] Supported platform list published honestly (Windows only for MVP). _(CHANGELOG, docs/user)_
- [x] All user-facing errors reviewed for clarity and recovery action. _(T-078 error copy table)_
