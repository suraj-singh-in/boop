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

Read 2026-12-03 through Chrome (Figma MCP not authenticated), so values are measured from the Design panel ("Selection colors", Typography), not exported variables. The file has three columns, each with a Components, a Hi-Fi Design and a Prototype section; the Hi-Fi frames are mostly the "Style" personalization flow.

| Screen | Figma frame name | Node ID | Notes / deviations |
|---|---|---|---|
| S1 | No frame — build from components | – | Use the modal-card pattern of the Styles flow (centred white card over the dimmed app) |
| S2 | No frame — build from components | – | Same modal-card pattern |
| S3 | No frame — build from components | – | |
| S4 | No frame — build from components | – | Option cards follow the 3-card chooser in `Wisperflow_Styles_Responsive` |
| S5 | No frame — build from components | – | Modal-card; the "You're all set!" frame is the closest layout |
| S6 | Wisperflow_Home_Responsive | 13032:2705 | Sidebar + header ("Welcome back" + stat chips) + highlight card + "TODAY" time-stamped list. SayAI: no "Pro" badge, no referral items. **Built (T-079):** stat chips in the header (words this week · notes · ≈ time saved, the S6 "tiles" as chips), highlight card = New note call to action (serif heading, dark button), list grouped Today / Yesterday / Earlier with clock times, provider card at the bottom. Greeting has no user name (no account). |
| S7 | No frame — build from components | – | Reuse S6 list rows (time · text), add search + filters |
| S8 | No frame — build from components | – | |
| S9 | No frame — build from components | – | Sidebar has a "Notes" item; list = S6 rows |
| S10 | No frame — build from components | – | |
| S11 | No frame — build from components | – | |
| S12–S16 | No frame — build from components | – | Tabs pattern from the Styles frame (underlined active tab) |
| S17 | Wisperflow_VoiceInputting_Responsive (×5) | 13032:5938, 13032:2661 (+3 siblings) | Dark pill above the taskbar: idle handle, recording (waveform + red stop), "We couldn't hear you" error toast, "Transcript cancelled · Undo" toast. Components section names: *speak, voice detection, input on anywhere, successfully* | **Deviation (T-079):** our pill is wider (280 px) and adds the status text ("Listening · 0:04") and the Local/Cloud badge, because §6 requires icon + text (never colour alone) and a visible processing location. Dictation shows Cancel only (release the key to stop); notes show Pause/Stop. No Undo toast in MVP. |
| (P1) | Wisperflow_Styles_Responsive (×10) | e.g. 13053:19837 | Per-app writing-style personalization — outside MVP |

Screens without a matching frame are built from the extracted components and tokens, following the closest existing layout.

**T-079 review (2026-12-04)**, done in a browser preview with sample data (`pnpm -C apps/desktop dev`, see `src/dev/mockBackend.ts`): Home reworked to the S6 frame (above). Sidebar footer now has the provider chip, Local-only badge and hotkey hint (§5). Settings rows show the control's label to screen readers only, since the row title already names it. Model backends display as "Vulkan"/"Processor". Screens S1–S5 and S7–S16 have no frame; they use the tokens and components only.

## 4. Design tokens (filled by T-002)

Source of truth: `apps/desktop/src/styles/tokens.css` (Tailwind 4 `@theme`, light + dark; there is no `tailwind.config.ts`). *ref* = read from the Figma file; *own* = SayAI choice. The dark theme is SayAI's own (the reference has no dark frames). Values read visually are marked *approx.*

| Token | Light | Dark | Source |
|---|---|---|---|
| bg / surface | #FFFFFF | #18171B / #222025 | ref / own |
| sidebar, surface-muted | #F7F6F9 | #1F1D22 | ref |
| selected (nav item), border | #E8E6E9 | #2E2B32 | ref |
| border-strong | #CDC7D0 | #45414A | ref |
| text / secondary / muted / disabled | #2B2830 / #403C44 / #747076 / #A79EA9 | #EDEBEF / #CFCBD3 / #A39EA6 / #6E6972 | ref / own |
| icon | #1C274C | #CFD6EE | ref |
| highlight card fill / border | #FFFFE8 / #E0E0CA | #2A2818 / #4A4630 | ref |
| strong button ("Start now") | #2B2830, text #FFFFFF | #EDEBEF, text #18171B | ref |
| **primary** | **#0F766E** (teal) | **#2DD4BF** | own (reference brand is purple #753DB0 / #A16AFF) |
| recording / danger | #C93838 | #F87171 | own (overlay red #ED5353 is ref) |
| overlay pill | #1A181C, text #F4F3F5 | same | ref, approx. |
| font display | Crimson Text 36, line 1.2, tracking −4% | | ref |
| font UI | Inter 14, line 150%, tracking −2% (ref: SF Pro Text Medium 14) | | own substitute |
| headings | 20 semibold ("Welcome back") | | ref, approx. |
| card | radius 12, padding 24, gap 24, 1 px border | | ref |
| nav item | height 36, gap 10, radius 8 | | ref (radius approx.) |
| pill | radius 999 | | ref |

Contrast (WCAG AA ≥ 4.5): primary on white 5.47; white on primary 5.47; primary on sidebar 5.08; dark primary on #18171B 9.58; muted text on white 4.86, on sidebar 4.51; dark muted on #18171B 6.79; text on highlight 14.30; #C93838 on white 5.11; #F87171 on dark 6.45; overlay red on pill 5.01.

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
Big key-cap illustration of the hotkey; "Hold Caps Lock and say: 'SayAI is ready'" (shows the configured hotkey). The result appears in a text box on this screen (when SayAI's own window is focused, insertion is skipped and the UI shows the text from the `transcript_completed` event instead). Success → "You're set". Link to change hotkey or switch to toggle mode.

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
