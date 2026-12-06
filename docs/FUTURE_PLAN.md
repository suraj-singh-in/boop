# Boop future plan

Where Boop goes after the Phase 9 power features (tasks.md) and macOS/Linux (Phase 10). Goal: the best
open-source dictation app — private by default, as smart as the paid cloud tools (Wispr Flow,
Superwhisper, Aqua), and great for Indian languages. Ideas here are not commitments; each becomes
a task with an Accept line when we pick it up.

## 1. Write like you meant to (Wispr Flow-class smarts, on-device first)

- **Context-aware formatting.** Detect the focused app (Slack, Gmail, VS Code, Word, terminal) and
  format to match: casual in chat, full sentences and paragraphs in email, code-friendly in IDEs
  (no auto-capitals, `snake_case` on request), no trailing period in search boxes. Per-app
  overrides in Settings.
- **Styles.** "Formal", "Casual", "Very casual", "Excited" per app category, applied by the polish
  model, previewed in Settings.
- **Spoken edits and backtracking.** "Actually, make that Thursday", "scratch that", "new
  paragraph", "bullet point", "all caps that" — understood in-line, not typed literally.
- **Lists and numbers.** Spoken lists become real lists; "three hundred rupees" → ₹300;
  dates/times/phone numbers formatted for the locale.
- **Personal dictionary that learns.** When you correct an inserted word (detected via History
  edits or a quick "fix last word" hotkey), offer to add it to Custom words automatically.
- **Snippets / voice shortcuts.** Say "my address", "calendar link", "standard sign-off" → expands
  to saved text.
- **Whisper mode.** Accurate transcription of very quiet speech (open office, late night), via a
  gain/AGC path and a model prompt tuned for low volume.

## 2. Speed

- **Streaming transcription.** Show words in the overlay while you speak (whisper streaming /
  Parakeet streaming); insert instantly on release because most of the work is already done.
  Target: < 200 ms release → text for 10 s dictations on a mid-range GPU.
- **Live dictation like Win+H (investigated 2026-12-06; parked by the developer).**
  - **Why Win+H feels better:**
    - It's an input method that types straight into the field and revises provisional words.
    - By default it uses Microsoft's cloud models.
    - Boop pastes once, after release.
  - **Boop already has the parts:**
    - Notes cut at pauses (≥ 700 ms after ≥ 1 s) and transcribe while recording.
    - A 3 s clip now takes about 0.3 s on CPU (sized Whisper window), less on GPU or Parakeet.
  - **Plan, in order:**
    1. A half-day experiment: measure live-preview update speed on Base, Small and Parakeet, on GPU and CPU.
    2. **Live preview:** the pill shows the words while you speak, re-decoding the growing buffer about twice a second. Insertion stays at release, so it carries no risk to the user's text. Preview updates less often on slow CPUs.
    3. **Dictation mode "As I pause"** (next to today's "When I let go"):
       - Each phrase is typed into the app at a pause; the current phrase shows live in the pill.
       - The previous text goes to the model as context, for accuracy.
       - Typing instead of paste avoids clipboard churn.
       - Add "Undo dictation", since Esc can't take back typed phrases.
       - Clean-up runs per phrase.
       - Command mode stays "When I let go".
  - **Not planned:** true word-by-word typing with corrections needs a platform input method (Windows TSF, macOS InputMethodKit). That's large and fragile. Faking it with backspaces garbles many apps.
  - **Accuracy:** matching Microsoft's cloud English needs bigger local models (Small, or Turbo on a GPU), or an online provider, which Boop already supports.
- **Speculative polish.** Start Auto-polish on the partial transcript before release.
- **Model keep-warm policy.** Learn the user's dictation rhythm; keep GPU clocks up only around
  expected use (battery-aware).
- **NPU support.** DirectML / Qualcomm / Intel NPU backends on Copilot+ PCs.

## 3. Languages (our edge in India)

- **Hinglish done right.** Fine-tuned or prompted model for Roman-script Hinglish; automatic switch
  between Devanagari and Roman per app (WhatsApp Web → Roman, Word document → Devanagari).
- **More Indian languages.** Tamil, Telugu, Bengali, Marathi, Gujarati, Kannada, Malayalam,
  Punjabi with IndicConformer / AI4Bharat models; Indian-English accent-tuned Whisper.
- **Translate while dictating.** Speak Hindi, insert English (or the other way round).
- **Code-switch detection.** Per-sentence language detection for multilingual speakers.

## 4. Notes and meetings

- **Meeting mode.** Record system audio + mic (WASAPI loopback), speaker labels (diarization),
  live notes, summary and action items at the end — all local.
- **Auto titles and tags** for notes; search across notes and dictations by meaning (local
  embeddings with nomic-embed via Ollama).
- **Ask your notes.** Local RAG: "what did I decide about pricing last week?"
- **Export targets.** Notion, Obsidian (vault folder), Google Docs, Markdown folder sync.

## 5. Command mode and hands-free

Command mode shipped in Phase 11: hold Ctrl and speak. With text selected it edits the selection
("make this shorter", "translate to Hindi"); with nothing selected it runs simple commands ("open
Chrome", "press Enter", "scroll down"). Next:

- **Full desktop control by voice, commands only.** Grow voice control into a proper way to run
  the computer without keyboard or mouse:
  - Windows and tabs: switch, close, minimise, snap, "next tab", "go back".
  - Click things by name ("click Send", "open the File menu") using the accessibility tree
    (Windows UI Automation, macOS Accessibility).
  - Numbered labels over clickable items ("show numbers", "click 7") when a name isn't enough.
  - Multi-step commands ("open Gmail and start a new email").
  - Files and settings: "open Downloads", "turn up the volume".
  - Same safety rules as today: no Run box or power menu, confirmation for anything destructive.
- **Hands-free mode** (a setting, off by default). Boop listens without holding Ctrl: a wake word
  ("Hey Boop") with on-device keyword spotting starts a command or a dictation, and it stops by
  itself on silence. A clear on-screen and sound cue shows when Boop is listening, and a hotkey
  or "stop listening" turns it off. Nothing leaves the machine.
- **Read back (TTS)** of selected text or the last dictation, with local voices (Piper).

## 6. Developers and power users

- **Local HTTP/WebSocket API** (opt-in, localhost only) so other apps can request transcription.
- **MCP server** so Claude/agents can use Boop's transcription and history (with consent).
- **Plugin/hook marketplace** built on the post-processing hook (Phase 9 T-114).
- **IDE extensions** (VS Code) for code dictation with symbol awareness.
- **Portable mode** (run from USB, data next to the exe).

## 7. Trust and community

- **Reproducible builds** and signed releases; SBOM published.
- **Opt-in, local-first usage stats** that never leave the machine unless the user exports them.
- **Public benchmark page:** accuracy (WER) and latency vs other dictation apps and Windows Voice Typing
  on a published test set, including Hindi/Hinglish.
- **Contributor docs**, good-first-issue labels, translations via a community platform.
- **Team / self-hosted sync** (end-to-end encrypted) for dictionaries and snippets across devices.

## 8. Mobile

- **Android keyboard** (IME) with on-device Whisper/Parakeet and the same dictionary.
- **iOS keyboard** later.
