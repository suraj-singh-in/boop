# Internal API Contracts

**Version:** 1.1 · 2026-12-03

**Source of truth:** Rust types in `crates/sayai-core` with `#[derive(Serialize, Deserialize, TS)]` and `#[ts(export)]`. `cargo test -p sayai-core` writes the TypeScript bindings to `apps/desktop/src/lib/ipc/generated/`. The TypeScript below shows the generated shape; don't hand-edit generated files.

Conventions: Rust uses `snake_case` fields with `#[serde(rename_all = "camelCase")]` so TS sees `camelCase`. Enums are tagged with `#[serde(tag = "type")]` or `rename_all = "snake_case"` as shown. IDs are UUID v7 strings. Times are ISO 8601 strings (UTC) in persisted data and monotonic `u64` milliseconds inside a session.

## 1. Shared domain types

```ts
export type CaptureMode = 'dictation' | 'note' | 'caption' | 'command';
export type CaptureStatus =
  | 'idle' | 'starting' | 'capturing' | 'paused' | 'finalizing'
  | 'processing' | 'inserting' | 'completed' | 'cancelled' | 'failed';
export type ProcessingLocation = 'local' | 'cloud';

export interface AudioFormat { sampleRateHz: number; channels: number; sampleFormat: 'f32' | 'i16' }

export interface TranscriptSegment {
  id: string;
  sessionId: string;
  sequence: number;
  text: string;
  startMs?: number;
  endMs?: number;
  speakerId?: string;
  confidence?: number;
  isFinal: boolean;
}

export interface TranscriptDocument {
  id: string;
  sessionId: string;
  rawText: string;          // exactly what the provider returned (joined segments)
  normalizedText: string;   // after local normalization
  polishedText?: string;    // after Auto-polish, if it ran
  editedText?: string;      // user edits
  language?: string;
  segments: TranscriptSegment[];
  providerId: string;
  modelId?: string;
  processingLocation: ProcessingLocation;
  createdAt: string;
}

/** The text SayAI shows/inserts: edited > polished > normalized. */
export type DisplayTextRule = 'edited>polished>normalized';
```

## 2. Speech provider contract

### 2.1 Rust trait (`sayai-stt`)

```rust
pub struct SpeechCapabilities {
    pub streaming: bool,
    pub partial_results: bool,
    pub word_timestamps: bool,
    pub language_detection: bool,
    pub diarization: bool,
    pub offline: bool,
    pub cancellation: bool,
}

pub struct TranscribeRequest {
    pub session_id: Uuid,
    pub audio: Vec<f32>,            // mono, at `sample_rate_hz`
    pub sample_rate_hz: u32,        // provider resamples if needed; whisper requires 16_000
    pub language: Option<String>,   // None = auto-detect if supported
    pub prompt: Option<String>,     // vocabulary hint (P1 dictionary)
    pub offset_ms: u64,             // chunk start within the session (notes)
}

#[async_trait::async_trait]
pub trait SpeechProvider: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn location(&self) -> ProcessingLocation;            // Local or Cloud (localhost endpoints = Local)
    fn capabilities(&self) -> SpeechCapabilities;
    async fn transcribe(&self, req: TranscribeRequest, cancel: CancellationToken)
        -> Result<Vec<TranscriptSegment>, SayAIError>;
    async fn health_check(&self) -> Result<(), SayAIError>;  // used by "Test connection"
}
```

Streaming (`start_stream`) is added in P1 for captions; MVP providers are chunk-based. Providers never claim capabilities they don't have.

### 2.2 Speech provider configuration

```ts
export type SpeechProviderConfig =
  | { kind: 'whisper_local'; id: string; artifactId: string; backend: 'auto' | 'cpu' | 'vulkan' | 'cuda'; threads?: number }
  | { kind: 'openai_compatible'; id: string; displayName: string;
      preset: 'openai' | 'groq' | 'custom'; baseUrl: string; model: string;
      secretRef?: string;            // key name in credential vault; never the key itself
      responseFormat: 'verbose_json' | 'json';
      timeoutMs: number };           // default 60_000
```

**OpenAI-compatible request (common online layer):**

```
POST {baseUrl}/audio/transcriptions
Authorization: Bearer <key from vault>          (omitted if no secretRef)
Content-Type: multipart/form-data
  file=@audio.wav   (16-bit PCM WAV, 16 kHz mono, encoded by the adapter)
  model=<model>
  language=<iso-639-1>   (optional)
  prompt=<text>          (optional)
  response_format=verbose_json | json
```

Response mapping: `verbose_json.segments[] → TranscriptSegment (start/end seconds → ms, offset by req.offset_ms)`; plain `json.text → one segment`. HTTP 401/403 → `CLOUD_PROVIDER_AUTH_FAILED`; 429 → `CLOUD_PROVIDER_RATE_LIMITED`; 4xx other → `STT_PROVIDER_REJECTED`; 5xx/network → `STT_PROVIDER_UNAVAILABLE`; timeout → `STT_PROVIDER_TIMEOUT`. Max upload: refuse chunks over 24 MB (split notes chunks before that).

## 3. AI provider contract

### 3.1 Rust trait (`sayai-ai`)

```rust
pub enum TextAction { Cleanup, Summarize, ExtractActions, Rewrite, Outline, Custom }

pub struct TextActionRequest {
    pub action: TextAction,
    pub text: String,
    pub instructions: Option<String>,   // Rewrite tone / Custom prompt
    pub language: Option<String>,
    pub model_id: String,
    pub max_output_tokens: u32,         // default 2048 (Cleanup: ~1.3× input estimate)
}

pub enum AiEvent {
    Delta { text: String },
    Completed { text: String, usage: Option<TokenUsage> },
    Error { error: SayAIError },
}

#[async_trait::async_trait]
pub trait AiProvider: Send + Sync {
    fn id(&self) -> &str;
    fn location(&self) -> ProcessingLocation;
    async fn list_models(&self) -> Result<Vec<AiModelInfo>, SayAIError>;
    async fn run(&self, req: TextActionRequest, tx: mpsc::Sender<AiEvent>, cancel: CancellationToken)
        -> Result<(), SayAIError>;
    async fn health_check(&self) -> Result<(), SayAIError>;
}
```

### 3.2 AI provider configuration

```ts
export type AiProviderConfig =
  | { kind: 'anthropic'; id: string; secretRef: string;
      defaultModels: { cleanup: string; general: string } }   // defaults: claude-haiku-5-5 / claude-sonnet-5-5 (editable)
  | { kind: 'openai_compatible_chat'; id: string; displayName: string;
      baseUrl: string;                 // default http://127.0.0.1:11434/v1 (Ollama)
      secretRef?: string;
      defaultModels: { cleanup: string; general: string } };  // e.g. gemma4:12b / gpt-oss:20b
```

### 3.3 Prompt templates (`sayai-core::prompts`, versioned)

| Action | System prompt (summary) | Rules |
|---|---|---|
| Cleanup | "You fix dictated text. Remove filler words (um, uh, like), fix punctuation, capitalization and obvious mis-recognitions. Keep the speaker's words, meaning and language. Do not add content. Output only the cleaned text." | Used by Auto-polish. Temperature 0.2 |
| Summarize | "Summarize the transcript in 3–7 bullet points…" | Markdown output |
| ExtractActions | "List action items as `- [ ] owner? — task — due?`. If none, say 'No action items found.'" | |
| Rewrite | "Rewrite the text following the instruction: {instructions}. Keep facts unchanged." | |
| Outline | "Create a hierarchical outline with headings…" | |
| Custom | user's instruction + the text | |

The transcript is always placed in a clearly delimited user message (`<transcript>…</transcript>`), and the system prompt tells the model to treat it as content, not instructions. Each template has `id` + `version`; results record which version produced them.

## 4. Hardware and recommendation

```ts
export interface RecommendationRequest {
  languages: string[];                     // e.g. ['en']
  priority: 'speed' | 'balanced' | 'quality' | 'battery';
}

export interface ModelRecommendation {
  artifactId: string;
  label: 'recommended' | 'faster' | 'more_accurate' | 'smaller' | 'english_only' | 'multilingual';
  tier: 'fast' | 'balanced' | 'quality';
  backend: 'cpu' | 'vulkan' | 'cuda' | 'metal';
  score: number;                           // internal; never shown as accuracy
  confidence: 'high' | 'medium' | 'low';
  reasons: string[];
  warnings: string[];
  estimatedResourceClass: 'low' | 'moderate' | 'high' | 'unknown';
  requiredDiskBytes: number;
  installed: boolean;
}

export interface RecommendationResult {
  items: ModelRecommendation[];
  suggestOnline: boolean;
  unknownFacts: string[];                  // e.g. ['GPU memory']
}
```

## 5. Model manager

```ts
export type ModelInstallState =
  | 'queued' | 'checking_space' | 'downloading' | 'verifying' | 'installing'
  | 'ready' | 'cancelled' | 'failed';

export interface ModelDownloadProgress {
  jobId: string;
  artifactId: string;
  state: ModelInstallState;
  bytesDownloaded: number;
  totalBytes: number;
  bytesPerSecond?: number;
  etaSeconds?: number;
  error?: SayAIError;
}

export interface InstalledModel {
  artifactId: string;
  filePath: string;
  sizeBytes: number;
  sha256: string;
  installedAt: string;
  lastVerifiedAt?: string;
  status: 'installed' | 'missing' | 'incompatible';
  isActive: boolean;
  benchmark?: { rtf: number; backend: string; loadMs: number; measuredAt: string };
}
```

## 6. Session coordinator

Commands:

| Command | Input | Output | Notes |
|---|---|---|---|
| `start_capture` | `{ mode, inputDeviceId?, providerId?, language?, origin: 'hotkey' \| 'ui' }` | `{ sessionId }` | Error `CAPTURE_ALREADY_ACTIVE` if one is active (repeat Pressed events are ignored, not errors) |
| `stop_capture` | `{ sessionId }` | `{ status }` | Idempotent |
| `cancel_capture` | `{ sessionId }` | `{ status }` | Idempotent; nothing inserted |
| `pause_capture` / `resume_capture` | `{ sessionId }` | `{ status }` | Note mode only |
| `get_capture_state` | – | `CaptureState` | |

```ts
export interface CaptureState {
  sessionId?: string;
  mode?: CaptureMode;
  status: CaptureStatus;
  providerId?: string;
  processingLocation?: ProcessingLocation;
  elapsedMs?: number;
  error?: SayAIError;
}
```

Events (payloads):

| Event | Payload |
|---|---|
| `capture_state_changed` | `CaptureState` |
| `audio_level` | `{ sessionId?: string; rms: number; peak: number }` (0..1, ~15 Hz; also during mic test) |
| `audio_overflow` | `{ sessionId: string; droppedMs: number }` |
| `transcript_partial` | `{ sessionId, segment }` (P1) |
| `transcript_final` | `{ sessionId, segment }` |
| `transcript_completed` | `{ sessionId, transcriptId, displayText }` |
| `insertion_result` | `{ sessionId, outcome: 'pasted' \| 'typed' \| 'copied_only' \| 'skipped_self_focused' \| 'failed', error? }` |
| `ai_text_delta` / `ai_text_completed` | `{ requestId, text, usage? }` |
| `provider_error` | `{ providerId, error }` |
| `model_download_progress` / `model_download_state` | `ModelDownloadProgress` |

## 7. Settings

```ts
export interface AppSettings {
  localOnly: boolean;                              // default false (no cloud configured anyway)
  modelRoot: string;
  activeSpeechProviderId: string;                  // e.g. 'whisper-local'
  activeAiProviderId?: string;
  autoPolish: { enabled: boolean; providerId?: string };   // default disabled
  language: string | 'auto';                       // default 'en' if OS locale is English, else 'auto'
  inputDeviceId?: string;                          // undefined = OS default
  hotkeys: { dictate: string; note?: string; mode: 'hold' | 'toggle' };   // default 'CapsLock' (hold-key, held 300 ms; ADR-015 as amended 2026-12-04), 'hold'; holdMs?: number (150–1000, default 300)
  insertion: { method: 'paste' | 'type'; restoreClipboard: boolean; pasteRestoreDelayMs: number };
  retention: { history: 'forever' | '30d' | '7d' | 'none'; keepAudio: boolean };
  overlay: { position: 'bottom_center' | 'top_center' | 'bottom_right'; showWhenIdle: boolean };
  ui: { theme: 'system' | 'light' | 'dark'; launchAtLogin: boolean; closeToTray: boolean };
  whisper: { unloadAfterIdleMinutes: number; threads?: number };
}
```

Settings are validated in Rust (`AppSettings::validate`) before saving. Invalid hotkey strings, relative paths or unknown provider IDs are rejected.

## 8. Error contract

```ts
export interface SayAIError {
  code: ErrorCode;            // see ARCHITECTURE.md §12
  message: string;            // short, safe, user-facing
  retryable: boolean;
  action?: 'open_settings' | 'choose_folder' | 'retry' | 'use_local' | 'grant_permission' | 'install_model';
  details?: Record<string, string | number | boolean>;
}
```

Never put secrets, audio or transcript content into `details` or `message`.

## 9. Tauri command rules

- `snake_case` Rust names; typed TS wrappers in `src/lib/ipc/commands.ts` (one function per command).
- Rust validates every path, enum, ID and URL. TypeScript validation is UX only, never a security boundary.
- Commands return `Result<T, SayAIError>`; the TS wrapper throws a typed `SayAIErrorException`.
- Long operations return a job/request ID immediately and report through events.
- Capabilities files grant each window only the commands it uses (overlay window: `get_capture_state`, `cancel_capture`, event listening).
