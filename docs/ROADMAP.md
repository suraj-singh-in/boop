# Roadmap

**Version:** 1.1 · 2026-12-03

Built by one developer with Claude Code as planner/reviewer and a local model (gpt-oss:20b through aider) doing small, test-backed tasks. Phases map to task ID ranges in [`../tasks.md`](../tasks.md). Estimates assume a few focused hours per day and will change after Phase 0; global hotkeys, insertion and whisper.cpp builds are the biggest schedule risks.

| Phase | Tasks | Goal | Rough duration |
|---|---|---|---|
| 0 | T-000 – T-009 | Repo, tooling, Figma tokens, end-to-end spike | 1 week |
| 1 | T-010 – T-019 | Core domain types, errors, settings, IPC types | 1 week |
| 2 | T-020 – T-029 | Audio capture, hotkeys, insertion, overlay (Windows) | 2 weeks |
| 3 | T-030 – T-039 | Catalogue, hardware profile, recommendations, downloads | 2 weeks |
| 4 | T-040 – T-049 | SQLite, migrations, history, search, export | 1 week |
| 5 | T-050 – T-059 | STT providers (whisper, OpenAI-compatible), session engine, Local-only | 2 weeks |
| 6 | T-060 – T-079 | UI: shell, onboarding, models, history, settings, overlay, benchmark | 2–3 weeks |
| 7 | T-080 – T-089 | AI providers, actions, Auto-polish, Notes mode | 2 weeks |
| 8 | T-090 – T-099 | Hardening, privacy tests, accessibility, Windows installer | 1–2 weeks |

## Phase 0 — Foundations and spike

Exit: a throwaway spike records 3 s from the default mic, transcribes it with whisper.cpp (base.en, CPU) and pastes the text into Notepad on the developer's Windows laptop. The real repo skeleton builds and `scripts/check.sh` passes.

## Phase 1 — Core

Exit: `sayai-core` holds all domain types, error codes, settings validation, capture state machine and normalization, with unit tests; TS bindings generated.

## Phase 2 — Capture and platform

Exit: hold hotkey → overlay shows level → release → mock transcription text pasted into Notepad, VS Code and Chrome. Clipboard restored. Repeated key events do not double-start. Device unplug handled.

## Phase 3 — Models

Exit: hardware panel shows the laptop's real CPU/RAM/GPU/VRAM; recommendation returns the expected result for fixture profiles; a model downloads to `D:\models\sayai`, resumes after a forced interruption, verifies SHA-256 and registers.

## Phase 4 — Persistence

Exit: sessions/transcripts/notes persist across restarts; search, edit, export and delete work through commands with tests.

## Phase 5 — Speech providers

Exit: real local dictation offline end to end; OpenAI-compatible adapter passes against a mock server and one real preset; Local-only blocks cloud with tests.

## Phase 6 — UI

Exit: all MVP screens from `UI_SPEC.md` implemented with all states; onboarding completes on a fresh profile in under 10 minutes (excluding download); benchmark runs and feeds recommendations.

## Phase 7 — AI and Notes

Exit: Ollama and Claude actions stream into the side panel; keys stored in Credential Manager; Auto-polish works and respects Local-only; a 30-minute note records with stable memory.

## Phase 8 — Release candidate

Exit: `spec.md` §14 checklist ticked; privacy tests PRIV-01–07 pass; signed NSIS installer; README + troubleshooting docs.

## Post-MVP (P1 order)

1. Live captions window (streaming segments).
2. Ask SayAI (voice question → AI answer).
3. Personal dictionary, snippets, per-app styles.
4. Modifier-only hold keys (e.g. Ctrl+Win) via low-level keyboard hook.
5. Audio file import.
6. macOS build polish + Metal; Linux X11 polish.
7. Second-generation local runtimes (faster-whisper/CTranslate2, streaming models).
8. Signed remote catalogue updates.
