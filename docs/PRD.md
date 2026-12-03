# Product Requirements Document — SayAI MVP

**Version:** 1.1 · 2026-12-03

## 1. Problem

Desktop users want to dictate anywhere, but most tools either hide model choices, depend on cloud processing, or stop at raw transcription. Technical users want control over model, runtime and storage; everyday users want a recommendation that just works. Nobody gives both, plus a clean path to AI clean-up and notes, without sending everything to someone else's server.

## 2. Positioning

**SayAI is the configurable, local-first voice layer for your desktop.** It starts with fast, reliable dictation and grows into notes, captions and AI-assisted work on one capture engine.

Reference experience: tools like Wispr Flow set the bar for "hold a key, talk, polished text appears". SayAI matches that interaction, then adds model choice, hardware-aware recommendations, local processing and bring-your-own providers. SayAI uses its own name, logo and visual identity (see `UI_SPEC.md` §1).

## 3. Personas and jobs

| Persona | Job to be done | MVP value |
|---|---|---|
| Knowledge worker | Speak text into any editor | Global hold-to-talk + reliable insertion + optional Auto-polish |
| Privacy-conscious user | Dictate without cloud transfer | Local whisper.cpp + enforced Local-only mode |
| Power user / developer | Choose runtime, model, folder and providers | Hardware scan, explained recommendation, model manager, provider settings |
| Student / researcher | Capture longer thoughts, lectures | Notes mode, history, export, AI summaries |
| Budget-hardware user | Get good results on a modest laptop | Recommendation honours RAM/VRAM limits; online option when local is too slow |

## 4. User stories (MVP)

Each story maps to spec requirements (`spec.md` §5.1).

| ID | Story | Spec |
|---|---|---|
| US-01 | As a new user, I see which speech model is recommended for my machine and why. | P0-02, P0-04 |
| US-02 | As a user with a small C: drive, I choose where models are stored (e.g. `D:\models`). | P0-05 |
| US-03 | As a user, I can cancel, retry or resume a download without corrupting anything. | P0-05 |
| US-04 | As a user, I hold a hotkey, speak, release, and text appears in the app I'm using. | P0-10, P0-12 |
| US-05 | As a user, I always see when SayAI is listening and which provider will process my voice. | P0-21 |
| US-06 | As a user on weak hardware, I connect an online provider (OpenAI/Groq/custom) and use it only when I select it. | P0-08 |
| US-07 | As a user, I turn on Auto-polish so filler words and punctuation are fixed before insertion. | P0-14 |
| US-08 | As a user, I record a longer note and get a timestamped transcript. | P0-16 |
| US-09 | As a user, I summarize a note or extract action items with Ollama or my Claude key. | P0-17, P0-18 |
| US-10 | As a user, I search, edit, export and delete my history. | P0-15 |
| US-11 | As a privacy-conscious user, I switch on Local-only and know nothing leaves my machine. | P0-20 |

## 5. Prioritization

| Feature | Priority | MVP definition |
|---|---:|---|
| Hardware scan | P0 | CPU/RAM/GPU/VRAM/disk/OS, best effort with unknowns |
| Model catalogue | P0 | ~8 whisper.cpp artifacts across tiers with exact sizes + SHA-256 |
| Recommendation | P0 | Feasibility + explainable ranking + override |
| Model downloader | P0 | Custom folder, progress, resume, checksum, cancel |
| Local STT | P0 | whisper.cpp (CPU + Vulkan) |
| Online STT | P0 | One OpenAI-compatible adapter with presets |
| Push-to-talk + insertion | P0 | Hold/toggle hotkey, clipboard paste with restore, fallbacks |
| Capture overlay + tray | P0 | Always-visible recording state |
| History | P0 | FTS search, edit, export, delete |
| Notes mode | P0 | Long capture, chunked transcription, timestamped note |
| AI actions | P0 | Claude + OpenAI-compatible chat (Ollama), text-only |
| Auto-polish | P0 | Off by default; cleanup action before insertion |
| Live captions | P1 | Same session engine, streaming segments |
| Ask SayAI (voice Q&A) | P1 | Second hotkey → AI answer panel |
| Dictionary, snippets, styles | P1 | Vocabulary + text expansion + per-app tone |
| File import | P1 | Batch transcription of audio files |
| Voice commands / tools | P2 | Permissioned intents + confirmation |

## 6. MVP definition of done

A user goes from installation to a working local dictation session without an account, downloads a model to a custom folder, and inserts speech into a supported app. Everything local works offline after setup. The user can record a note, run AI actions on it with Ollama or Claude, and optionally use an online STT provider. Failures are recoverable and understandable. The `spec.md` §14 checklist is fully ticked.

## 7. UX requirements

- Onboarding explains local vs online in plain language before any model choice.
- The recommendation card shows size, trade-off, "why recommended", warnings and confidence.
- The download step shows destination folder and required free space before starting.
- The dictation overlay is compact, non-blocking and never steals focus.
- The active STT provider is visible before and during capture; cloud providers carry a distinct badge.
- AI results open in a separate panel by default; replacing source text requires an explicit click and shows a preview.
- Every error message says what happened and the next step.

## 8. Risks and mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Audio capture/hotkeys/insertion differ by OS | High | Windows-first; platform traits; early spike (tasks T-020–T-024) |
| Model performance varies widely | High | Conservative heuristics + local benchmark + online fallback option |
| Insertion fails in some apps (elevated, games, secure fields) | Medium | Clipboard method + typing fallback + "Copied" fallback + compatibility list |
| Large downloads fail | Medium | `.partial` files, Range resume, checksum, retry |
| GPU detection incomplete | Medium | Unknown state, CPU path always available, benchmark |
| API key leakage | Critical | Credential vault only; redaction tests; no keys in DB/logs/exports |
| User assumes audio is local when it isn't | Critical | Provider badge everywhere; Local-only enforced in Rust; no silent failover |
| whisper.cpp GPU build complexity on Windows | Medium | Vulkan backend as default GPU path; CPU build always shipped; CUDA optional later |
| Solo developer + AI agents produce inconsistent code | Medium | Small tasks, tests as acceptance, CLAUDE.md review cadence, CONVENTIONS.md |

## 9. MVP exclusions

No account, sync, team features, meeting bot, always-on recording, autonomous app actions, shell execution, fine-tuning, marketplace or bundled model weights.
