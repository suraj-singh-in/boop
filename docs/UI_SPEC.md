# UI Specification

**Version:** 1.1 · 2026-12-03
**Design reference (Figma):** <https://www.figma.com/design/OSyqFNSZvCaWlvOfigwauW/WisprFlow---Voice-to-Text-Tool--Community-?node-id=7002-5433>
File key `OSyqFNSZvCaWlvOfigwauW` · starting node `7002:5433`

> **Status of this document:** screens, states and behaviour below are final for the MVP. The **Figma mapping table (§3)** and **design tokens (§4)** are filled in by task **T-002** (`/figma-sync`), which reads the Figma file through the Figma MCP server. Until then, tokens are placeholders.

## 1. Brand and IP rules

The Figma file is a community recreation of Wispr Flow's interface. Use it for **layout, spacing, hierarchy, interaction patterns and component structure**. Do **not** copy:
- the Wispr Flow name, logo, wordmark or mascot;
- illustrations, product screenshots or marketing copy;
- the exact brand colour palette, if it is Wispr Flow's identity (derive SayAI's own primary colour; neutrals and spacing scales are fine to reuse).

SayAI identity (initial):
- **Name:** SayAI. **Logo:** simple speech-wave mark + "SayAI" wordmark (placeholder SVG in T-060; replace later).
- **Primary colour:** chosen in T-002 as a hue clearly different from the reference file's brand colour; must pass WCAG AA on light and dark backgrounds.
- **Fonts:** Inter (UI) and JetBrains Mono (model IDs, paths), both open-licensed and bundled.

Check the community file's license on its Figma page (community files are usually CC BY 4.0) and record it in `docs/CREDITS.md` during T-002.

## 2. Screen inventory (MVP)

| # | Screen / surface | Route / window | Spec refs |
|---|---|---|---|
| S1 | Onboarding 1 — Welcome & privacy | `/onboarding/welcome` | P0-01 |
| S2 | Onboarding 2 — Microphone | `/onboarding/mic` | P0-09 |
| S3 | Onboarding 3 — Your computer (hardware scan) | `/onboarding/hardware` | P0-02 |
| S4 | Onboarding 4 — Choose a model (recommendation + folder + download) | `/onboarding/model` | P0-04, P0-05 |
| S5 | Onboarding 5 — Try it (hotkey + test dictation) | `/onboarding/try` | P0-10 |
| S6 | Home (recent transcripts, quick stats, start note) | `/` | P0-15 |
| S7 | History (search, list, filters) | `/history` | P0-15 |
| S8 | Transcript detail (text, segments, AI panel) | `/history/:id` | P0-15, P0-18 |
| S9 | Notes list | `/notes` | P0-16 |
| S10 | Note editor (live recording, typed notes, AI panel) | `/notes/:id` | P0-16, P0-18 |
| S11 | Models (recommendation, installed, catalogue, downloads, benchmark) | `/models` | P0-03–05 |
| S12 | Settings — General (hotkeys, language, launch at login, theme) | `/settings/general` | P0-19 |
| S13 | Settings — Audio (device, level meter, test) | `/settings/audio` | P0-09 |
| S14 | Settings — Speech providers (local/online, add OpenAI-compatible) | `/settings/speech` | P0-07, P0-08 |
| S15 | Settings — AI (Ollama, Claude, defaults, Auto-polish) | `/settings/ai` | P0-14, P0-17 |
| S16 | Settings — Privacy (Local-only, retention, delete all) | `/settings/privacy` | P0-20 |
| S17 | Capture overlay (separate window) | `overlay` window | P0-21 |
| S18 | Tray menu | system tray | P0-21 |
| D1 | Cloud disclosure dialog | modal | §6 security |
| D2 | Delete confirmation dialog | modal | |
| D3 | Model download confirm (size, folder, license, source) | modal | P0-05 |

## 3. Figma frame mapping (filled by T-002)

| Screen | Figma frame name | Node ID | Notes / deviations |
|---|---|---|---|
| S1 | _tbd_ | _tbd_ | |
| S2 | _tbd_ | _tbd_ | |
| S3 | _tbd_ | _tbd_ | Likely no equivalent in reference — design from components |
| S4 | _tbd_ | _tbd_ | Likely no equivalent — design from components |
| S5 | _tbd_ | _tbd_ | |
| S6 | _tbd_ | _tbd_ | |
| S7 | _tbd_ | _tbd_ | |
| S8 | _tbd_ | _tbd_ | |
| S9 | _tbd_ | _tbd_ | |
| S10 | _tbd_ | _tbd_ | |
| S11 | _tbd_ | _tbd_ | Likely no equivalent — design from components |
| S12–S16 | _tbd_ | _tbd_ | |
| S17 | _tbd_ | _tbd_ | The "Flow bar"/pill equivalent |

Screens without a matching frame are built from the extracted components and tokens, following the closest existing layout.

## 4. Design tokens (filled by T-002)

Written to `apps/desktop/src/styles/tokens.css` (CSS variables, light + dark) and mirrored in `tailwind.config.ts`. Placeholders until extraction:

```css
:root {
  /* colour — neutrals (from reference) */
  --color-bg: #ffffff;          --color-surface: #f7f7f8;   --color-border: #e5e5ea;
  --color-text: #111114;        --color-text-muted: #6b6b76;
  /* colour — SayAI brand (own, chosen in T-002) */
  --color-primary: #4f46e5;     --color-primary-contrast: #ffffff;
  /* status */
  --color-recording: #e5484d;   --color-success: #30a46c;   --color-warning: #f5a524;   --color-cloud: #0091ff;
  /* type */
  --font-sans: "Inter", system-ui, sans-serif;  --font-mono: "JetBrains Mono", monospace;
  --text-xs: 12px; --text-sm: 13px; --text-md: 14px; --text-lg: 16px; --text-xl: 20px; --text-2xl: 28px;
  /* spacing / radius / shadow */
  --space-1: 4px; --space-2: 8px; --space-3: 12px; --space-4: 16px; --space-6: 24px; --space-8: 32px;
  --radius-sm: 6px; --radius-md: 10px; --radius-lg: 16px; --radius-pill: 999px;
  --shadow-overlay: 0 8px 24px rgba(0,0,0,.18);
}
[data-theme="dark"] { /* filled by T-002 */ }
```

## 5. Layout

- **Main window:** min 960×640, default 1120×760. Left sidebar (240 px): logo, Home, History, Notes, Models, Settings; bottom: provider status chip ("Local · Whisper Small (EN)" or "Cloud · Groq"), Local-only indicator, hotkey hint.
- **Content area:** page header (title + primary action) and scrollable body; max content width 880 px for reading views.
- **AI panel:** right-side drawer (400 px) on S8/S10, collapsible.

## 6. Capture overlay (S17)

A small pill window (~280×56, radius pill, `--shadow-overlay`), bottom-centre by default, 24 px above the taskbar. Never takes focus.

| State | Visual | Text | Controls |
|---|---|---|---|
| Hidden | – | – | – |
| Listening | Red dot pulsing + live waveform bars (from `audio_level`) | "Listening · 0:04" | ✕ cancel (Esc) |
| Note recording | Red dot + waveform | "Note · 12:31" | ⏸ pause · ■ stop |
| Paused | Grey dot | "Paused · 12:31" | ▶ resume · ■ stop |
| Processing | Spinner | "Transcribing…" (+ "Polishing…" when Auto-polish runs) | ✕ cancel |
| Inserted | Check | "Inserted" (fades after 1.5 s) | – |
| Copied | Clipboard icon | "Copied — press Ctrl+V" | – |
| Error | Warning icon | Short message, e.g. "Microphone disconnected" | "Open SayAI" |

Always show the provider badge at the right edge: **Local** (neutral) or **Cloud · {name}** (cloud colour + cloud icon). Recording state uses icon + text + motion, not colour alone. Respect reduced motion (static bars).

## 7. Screen details

### S3 — Your computer
Card grid: CPU (name, cores), Memory (total, available), Graphics (each GPU: name, VRAM or "unknown", backends: CPU/Vulkan), Storage (free space at the selected folder). Each card shows a small "how we know" tooltip (source). Unknowns show "Couldn't detect" with an info icon, never "0". Button: "Scan again".

### S4 — Choose a model
- Top: **Recommended** card (large): model name, tags (English / Multilingual, Fast / Balanced / Quality), size, backend ("Runs on your RTX 3050 with Vulkan"), "Why this model" bullet list, warnings (amber), confidence chip.
- Below: alternatives row (Faster / More accurate / Smaller / Multilingual) as compact cards.
- Link: "See all models" (opens the full catalogue table).
- Secondary card: "Use an online provider instead" → S14 flow inline.
- Folder picker: path field (mono font) + "Change…" (native dialog) + free space; error inline if not writable/insufficient.
- Primary button: "Download 547 MB" → D3 confirm (source host, license, checksum ✓) → progress inline: bar, %, MB/s, time left, Cancel. On interruption: "Download paused — Resume".

### S5 — Try it
Big key-cap illustration of the hotkey; "Hold Ctrl + Shift + Space and say: 'SayAI is ready'". The result appears in a text box on this screen (when SayAI's own window is focused, insertion is skipped and the UI shows the text from the `transcript_completed` event instead). Success → "You're set". Link to change hotkey or switch to toggle mode.

### S6 — Home
Greeting; three stat tiles (words dictated this week, notes, time saved estimate = words ÷ 40 wpm − dictation time; label as an estimate); "New note" primary button; recent items list (5); provider status card with "Change".

### S7 — History
Search field (instant, FTS), filters (Dictation / Notes, Local / Cloud, date range), virtualised list: first line of text, app name (if recorded), time, duration, provider badge. Row actions: Copy, Open, Delete. Empty state: "Nothing here yet — hold Ctrl+Shift+Space anywhere to dictate." Footer: "Delete all history…".

### S8 — Transcript detail
Editable text area (display text); toggle to view **Raw** / **Polished** / **Edited** versions; metadata (provider, model, language, duration, created); segments with timestamps (collapsible); actions: Copy, Export (TXT/MD/JSON/SRT), Delete. AI panel (§8).

### S10 — Note editor
Title field; two-pane layout: left = live transcript with timestamps (auto-scroll, click a timestamp to copy), right = typed notes (Markdown editor, plain textarea in MVP). Header controls: Record / Pause / Stop, elapsed time, provider badge. AI panel as a third collapsible column or tab on narrow windows.

### S11 — Models
Sections: Recommendation (same card as S4, compact), Installed (table: name, size, backend, benchmark RTF, status, Active radio, Benchmark, Delete), Available (catalogue table with filters: language, tier), Downloads (queue/progress), Model folder (path + Change + "Open in Explorer").

### S14 — Speech providers
List: Local (Whisper — active model) and configured online providers, each with status (Ready / Needs key / Error), badge Local/Cloud, "Set as default". "Add online provider" → form: Preset (OpenAI / Groq / Custom), Base URL (prefilled, editable only for Custom), Model, API key (password field, saved to vault), "Test connection". First save shows D1 disclosure.

### S15 — AI
Providers: Ollama (auto-detect status, base URL, model dropdown from `/models`), Claude (API key field with mask, model IDs for Clean up and General). Default AI provider. **Auto-polish** toggle with explanation and provider choice; warning if a cloud provider is chosen ("Your transcripts will be sent to Anthropic before insertion").

### S16 — Privacy
Local-only switch (with explanation of what it blocks; Ollama on this computer stays allowed); history retention select; "Keep audio recordings" switch (+ folder); "Record which app I dictated into" switch; "Delete all history…" (D2 with typed confirmation "DELETE").

## 8. AI panel (shared component)

Action chips: Clean up · Summarize · Action items · Rewrite… · Outline · Custom…. Provider/model selector (shows Local/Cloud badge). Output area streams Markdown. Footer: Copy · Insert into note (S10) · Replace edited text (S8, opens a diff preview) · Discard. Previous results listed below (from `ai_results`). Errors inline with a fix action (e.g. "Ollama isn't running — Start it, then Retry").

## 9. Component inventory (`components/ui`)

Button (primary/secondary/ghost/danger; sm/md), IconButton, Input, PasswordInput (mask + reveal), Select, Switch, Checkbox, RadioGroup, Tabs, Card, Badge (local/cloud/status), Chip, Tooltip, Dialog, Drawer, Toast, ProgressBar, Spinner, Skeleton, EmptyState, KeyCap (hotkey display), HotkeyRecorder, LevelMeter (bars), Waveform, Table (sortable), PathField, StatTile, Sidebar/NavItem, PageHeader.

Each component: keyboard accessible, visible focus ring, `aria-*` labels, light/dark tokens, Vitest render test.

## 10. States checklist (every async view)

Loading (skeletons) · Empty (helpful next step) · Success · Warning (amber, non-blocking) · Error (what happened + action) · Offline/blocked by Local-only (explains and offers local alternative).

## 11. Copy guidelines

Plain language, second person, short. Say "on this computer" rather than "on-device inference". Say "online provider" rather than "cloud STT endpoint". Errors: what happened + what to do ("Your microphone was disconnected. Plug it back in or choose another one in Settings → Audio.").
