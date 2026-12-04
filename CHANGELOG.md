# Changelog

All notable changes to SayAI. Dates are in UTC.

## [0.1.0] — 2026-12-05

First release. Windows 10/11 (64-bit) only.

### Dictation
- Hold **Caps Lock** (or any key or chord you choose), speak, release: the text is typed into
  whichever app has the cursor. Hold-to-talk or press-to-start.
- Text is inserted through the clipboard; your clipboard is restored afterwards. Apps running
  as administrator get the text on the clipboard with a "press Ctrl+V" notice.
- An overlay at the bottom of the screen shows the recording state and a live waveform. It
  never takes focus. Esc cancels.
- Key release → text inserted in about 0.55 s (Whisper Base English on an RTX 3050 laptop GPU).
- Only one SayAI runs at a time.

### Speech recognition
- On-device Whisper (whisper.cpp) with GPU acceleration through Vulkan, falling back to the CPU.
- Model catalogue: Tiny, Base, Small, Large v3 Turbo and Large v3, English-only and multilingual,
  each with verified size, SHA-256, source and licence. Downloads resume after interruption and
  are verified before use.
- Model recommendations from a hardware scan; a speed test per model.
- Languages: English, Hindi, **Hinglish (Roman script)**, Spanish, French, German, Portuguese,
  Italian, Dutch, Japanese, Chinese, or automatic detection.
- Optional online speech providers (OpenAI-compatible), shown with a disclosure before first use.

### Notes
- Long recordings in the note editor, transcribed in chunks while you speak (tested to
  30 minutes with flat memory). A microphone that disconnects stops and saves the note.
- Optional global Notes hotkey. Export to Markdown or plain text, with AI results.

### AI actions
- Clean up, Summarize, Action items, Rewrite, Outline and Custom, streamed as you watch.
- Ollama on this computer by default; Claude (Anthropic) optional with your own key.
- Auto-polish: clean filler words before insertion, with an 8-second fallback to the original.

### History
- Every dictation with full-text search, filters, editing with versions, copy, export and delete.
- Retention setting and "Delete all history".

### Privacy
- No account, no telemetry. Audio is never kept.
- Local-only mode blocks every online provider; enforced in one policy gate and covered by
  the PRIV-01…07 test suite.
- API keys live in Windows Credential Manager, never in files, exports or logs. Logs never
  contain what you said.

### Accessibility
- Every screen checked for names, labels, headings and repeated button names in automated tests.

### Known limitations
- Code signing certificate not yet applied: Windows SmartScreen may warn on first install.
- Without a Vulkan-capable GPU driver, transcription runs on the CPU and is several times slower.
- Hindi and Hinglish accuracy depends on the model; Whisper Small (Multilingual) or larger is
  recommended.
