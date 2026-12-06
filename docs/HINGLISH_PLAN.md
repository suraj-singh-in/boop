# Hinglish done right — plan (branch feature/hinglish, 2026-12-06)

Goal: speak Hindi-English the way Indians actually talk and get text the way they actually type
it — Roman Hinglish in chats ("kal meeting 5 baje hai, please confirm karo"), Devanagari where
that fits ("कल मीटिंग 5 बजे है") — accurately, offline, fast, and in the right script for the app
you're typing into.

## Decision (2026-12-06, after the benchmark)

Measured on 150 MUCS clips (Roman word error rate, strict / loose; GPU):

| Model | Size | Strict | Loose | Writes | Speed |
|---|---|---|---|---|---|
| Stock Base, today's Hinglish prompt | 148 MB | 86.7% | 82.5% | Roman | 15× |
| Stock Small, today's Hinglish prompt | 488 MB | 113% | 113% | 80% Devanagari | 2× |
| **Swift** (Oriserve, Hinglish-trained) | 148 MB | **49.1%** | **41.7%** | Roman | 12.5× |
| Apex q5 (Oriserve) | 574 MB | 46.9% | 38.6% | Roman | 6× |
| Apex q8 | 874 MB | 46.2% | 38.0% | Roman | 6.5× |

- Absolute numbers are pessimistic: clips are cut from longer recordings (neighbouring words
  bleed in), the references have their own slips, and the speech is technical tutorials.
- **Any initial prompt breaks Swift** (it outputs "reason"; 72–77% WER), including today's
  Hinglish example and Custom words.

The developer chose: **Swift only**, used as it comes (no spelling rules, no prompt); switching
to Hinglish offers to download it; hosted on our GitHub release; Custom words don't apply to
Hinglish. **Dropped:** Apex, spelling normaliser, Devanagari output, per-app script switching,
Hinglish-safe polish (checked by hand instead, T-176). Sections 3–5 below are kept only as the
record of what was considered. Tasks: tasks.md Phase 12.

## Where we are today

- Language setting `hinglish` = stock Whisper in Hindi mode plus an example sentence in Roman
  script as the prompt, to steer it away from Devanagari (`sayai-stt/src/provider.rs`).
- The AI polish has a "write in Hinglish, Roman script" line (`sayai-core/src/prompts.rs`).
- Parakeet refuses Hindi and Hinglish (English-only model).
- Weak spots: the prompt only *nudges* Whisper, so output flips between Devanagari, Roman and
  English translation; spellings vary (nahi / nahin / nhi); no per-app script; no way to measure
  quality.

## The approach (recommended)

Quality comes from four layers. Each is independent and testable.

### 1. Measure first: a Hinglish test set
Without numbers, "very good" is a feeling. Test set (2026-12-06): **150 clips, 16 minutes, 24
speakers**, sampled from the **MUCS 2021 Hindi-English test split** (OpenSLR 104, CC BY-SA 4.0),
keeping clips with 15–75% English words. Kept outside the repo in
`D:oop-testdatamucs-hinglish` (`manifest.json` has file, speaker and reference text).
- References are mixed script (Hindi in Devanagari, English in Latin), so they score Devanagari
  output directly; for Roman output the scorer transliterates the reference and treats spelling
  variants ("nahi" = "nahin") as equal.
- The speech is recorded tech tutorials, not casual chat; the developer judged that good enough.
- Score: word error rate; every change has to beat the previous score.

### 2. A speech model trained for Hinglish (the biggest win)
Instead of steering stock Whisper with a prompt, use a Whisper fine-tuned to *output* Roman
Hinglish. Open candidates (Apache-2.0, to be confirmed on each model card before we ship them):

| Model | Base | Size | Fit |
|---|---|---|---|
| Oriserve Whisper-Hindi2Hinglish-Swift | Whisper base | ~150 MB | CPU, low-end laptops |
| Oriserve Whisper-Hindi2Hinglish-Apex | Whisper large-v3-turbo | ~1.6 GB (≈550 MB quantised) | GPU / good CPU, best quality |
| Shunya Labs zero-stt-hinglish | Whisper medium | ~1.5 GB | compare in the test set |

They're Whisper models, so they run in our existing whisper.cpp path after a one-time GGML
conversion (a community GGML of Apex already exists; we'd convert and host our own checksums).
They join the model catalogue as "Hinglish" models, and the recommender suggests Swift or Apex
from the machine's hardware when the language is Hinglish. The prompt trick stays as the fallback
for stock models.

### 3. One script layer: Roman ⇄ Devanagari
- **Roman target:** the Hinglish model's output as is.
- **Devanagari target:** two options, chosen by the test set:
  a) decode with stock Whisper in Hindi mode (native Devanagari, very good for pure Hindi), or
  b) transliterate the Roman output to Devanagari (one model in memory, works offline, but Roman
     loses vowel length, so it needs a word list; Google's Dakshina data has Roman↔Devanagari
     pairs for this).
- **English words inside Hindi:** a setting — keep them in English ("मेरी meeting है") or write
  them in Devanagari ("मेरी मीटिंग है").
- **Spelling style:** one consistent Roman spelling (a normaliser table: nahin→nahi, kya,
  hai) that the user can override with Custom words. Later: learn from corrections.

### 4. The right script per app
- At the moment recording starts, read the focused app (process name + window title; for
  browsers, the title tells WhatsApp Web, Gmail, Docs apart).
- A Settings table "App → script": defaults WhatsApp / Telegram / Slack / Teams / Discord /
  Instagram → Roman; Word / Google Docs → follow the language setting; anything else → the
  language setting. The user can add or change rows; a tray toggle flips script for the current
  app and remembers it.
- Nothing about the app leaves the machine; only the script choice is stored.

### 5. AI polish that doesn't translate
Small local models tend to "fix" Hinglish into English. The polish prompt gets Hinglish examples
and a hard rule to keep the script and language; after polish, Boop checks the result kept the
script and most of the words, and falls back to the unpolished text if not. Tested with the
test set on the Ollama models we recommend.

### Optional, later: online
Cloud speech built for Indian code-mixing (e.g. Sarvam) as an opt-in provider with the user's
own key in Settings. It's a new external endpoint, so it's its own task, off by default.

## Order of work (tasks in tasks.md, Phase 12)

1. Test set + scoring runner; baseline today's prompt approach. (HUMAN: record clips)
2. Convert, host and add Swift + Apex to the catalogue; score them; recommender picks per hardware.
3. Spelling normaliser + Custom words in both scripts.
4. Devanagari path (option a or b, by score) + "English words in English" setting.
5. Focused-app detection (Windows, then macOS) + App → script settings + tray toggle.
6. Hinglish-safe polish with the keep-script check.
7. Review, docs, ADR.

## Risks
- Model licences: confirm Apache-2.0 on each card before hosting; credit in About.
- Download size: Apex is large; Swift is the default on CPU.
- Romanisation has no single correct spelling: the scorer normalises variants; the user's custom
  words win.
- App detection of browser tabs depends on window titles; unknown tabs follow the setting.
