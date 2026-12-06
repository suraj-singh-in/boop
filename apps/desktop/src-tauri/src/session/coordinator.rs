//! Session coordinator v2 (T-026, T-056): one capture at a time, from trigger to
//! insertion and history.
//!
//! hotkey/command → [`CaptureMachine`] → audio source + [`CapturePump`] on a session
//! thread → 16 kHz audio → [`SpeechProvider`] (via the [`PolicyGate`]) → normalize →
//! [`TextInserter`] (dictation) → [`HistorySink`] → events.
//!
//! Dictation transcribes once at the end (max 120 s). Notes are cut into chunks at a
//! VAD pause (≥ 700 ms after ≥ 1 s of audio) or every 30 s; each chunk is transcribed
//! while recording continues, with its offset, and segments are emitted as they finish.
//! Pausing a note cuts the current chunk and captures nothing until resumed (NOTE-02).
//!
//! Every status change goes through the state machine under one lock, so a late
//! result from a cancelled session can never insert or be saved (STT-03, CAP-05).
//! Tauri-free: events go to an [`EventSink`], so the whole flow is tested with mocks.
//!
//! [`PolicyGate`]: crate::policy::PolicyGate

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sayai_audio::{AudioSource, CapturePump, PumpEvent, STT_SAMPLE_RATE_HZ};
use sayai_core::capture_fsm::{CaptureEvent, CaptureMachine};
use sayai_core::domain::{
    CaptureMode, CaptureStatus, InsertOutcome, TranscriptDocument, TranscriptSegment,
};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::events::{
    AudioLevel, CaptureState, InsertionResultEvent, TranscriptCompleted, TranscriptFinal,
};
use sayai_core::normalize::normalize_transcript;
use sayai_core::settings::HotkeyMode;
use sayai_core::trigger::{map_trigger, TriggerSignal};
use sayai_platform::insertion::{InsertToken, TextInserter};
use sayai_stt::{SpeechProvider, TranscribeRequest};
use tokio_util::sync::CancellationToken;

/// How often the session thread drains audio.
const POLL_INTERVAL: Duration = Duration::from_millis(15);
/// How often the elapsed time is re-sent while recording (overlay clock).
const CLOCK_INTERVAL_MS: u64 = 1_000;
/// Notes: longest chunk (ARCHITECTURE §5).
const NOTE_CHUNK_MAX_MS: u64 = 30_000;
/// Notes: a VAD pause only cuts once the chunk has this much audio.
const NOTE_CHUNK_MIN_MS: u64 = 1_000;

pub trait EventSink: Send + Sync {
    fn capture_state(&self, state: &CaptureState);
    fn audio_level(&self, level: &AudioLevel);
    fn insertion_result(&self, event: &InsertionResultEvent);
    fn transcript_completed(&self, event: &TranscriptCompleted);
    /// A finished segment (notes stream these while recording).
    fn transcript_final(&self, _event: &TranscriptFinal) {}
    /// A short message for the user (e.g. polish skipped or timed out).
    fn notice(&self, _message: &str) {}
}

/// How long Auto-polish may take before the original text is inserted (T-085).
pub const POLISH_TIMEOUT: Duration = Duration::from_secs(8);

pub type PolishFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, SayAIError>> + Send>>;

/// Auto-polish: whether to clean a finished transcript with an AI provider, and doing it.
pub trait Polisher: Send + Sync {
    fn decide(&self, mode: CaptureMode, text: &str) -> sayai_core::polish::PolishDecision;
    fn polish(&self, provider_id: &str, text: &str) -> PolishFuture;
    fn timeout(&self) -> Duration {
        POLISH_TIMEOUT
    }
}

/// How long Command mode may wait for the AI model (a local model may need to load).
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(45);

/// Command mode: applies a spoken instruction to the selected text with the user's AI
/// provider. The future fails with a user-facing message (no provider, Local-only, …).
pub trait Commander: Send + Sync {
    fn run(&self, instruction: &str, selection: &str) -> PolishFuture;
    /// Voice-control fallback (ADR-020): the AI's answer for a phrase the offline parser
    /// didn't know — one action as JSON, or `{"action":"none"}`.
    fn to_action(&self, _phrase: &str) -> PolishFuture {
        Box::pin(async {
            Err(SayAIError::new(
                ErrorCode::AiProviderUnavailable,
                "Command mode needs an AI model. Set one up in Settings › AI.",
            ))
        })
    }
    fn timeout(&self) -> Duration {
        COMMAND_TIMEOUT
    }
}

/// What the Command-mode key reports: held, let go, or cancelled because another key
/// was pressed while holding it (a Ctrl shortcut, not a command).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSignal {
    Pressed,
    Released,
    Cancelled,
}

/// What a finished command did.
enum CommandResult {
    /// Paste this over the selection.
    Paste(String),
    /// A voice-control action was performed; nothing to paste.
    Performed,
}

/// Performs voice-control actions (keys, apps, scrolling).
pub type SharedControl = Arc<Mutex<Box<dyn sayai_platform::control::ComputerControl>>>;

/// The speech provider a session uses, resolved when it starts.
#[derive(Clone)]
pub struct ActiveProvider {
    pub provider: Arc<dyn SpeechProvider>,
    /// `None` = auto-detect.
    pub language: Option<String>,
    /// False for a model fine-tuned without prompts (catalogue `no_prompt`): the session
    /// then sends no initial prompt at all, not even custom words.
    pub prompt_allowed: bool,
    /// Model artifact id, for history (local whisper).
    pub model_id: Option<String>,
    /// Filler removal and custom words (T-100, T-101).
    pub text: sayai_core::settings::TextSettings,
    /// Folder for kept recordings when "Keep audio" is on (T-105); `None` keeps nothing.
    pub keep_audio_in: Option<std::path::PathBuf>,
    /// The user's post-processing program (T-114); `None` when the hook is off.
    pub hook: Option<std::path::PathBuf>,
}

pub trait ProviderResolver: Send + Sync {
    /// The provider to use now, or why there is none (e.g. `MODEL_NOT_INSTALLED`, STT-01).
    fn resolve(&self) -> Result<ActiveProvider, SayAIError>;
}

/// Always the same provider (tests, previews).
pub struct FixedProvider(pub Arc<dyn SpeechProvider>);

impl ProviderResolver for FixedProvider {
    fn resolve(&self) -> Result<ActiveProvider, SayAIError> {
        Ok(ActiveProvider {
            provider: Arc::clone(&self.0),
            language: None,
            prompt_allowed: true,
            model_id: None,
            text: sayai_core::settings::TextSettings::default(),
            keep_audio_in: None,
            hook: None,
        })
    }
}

/// A completed session, ready to be saved.
pub struct FinishedSession<'a> {
    pub id: &'a str,
    pub mode: CaptureMode,
    pub active: &'a ActiveProvider,
    pub started_at: &'a str,
    pub duration_ms: u64,
    pub doc: &'a TranscriptDocument,
    pub insertion: Option<InsertOutcome>,
    /// Note recordings started from an open note attach to it instead of creating one.
    pub note_id: Option<&'a str>,
}

pub trait HistorySink: Send + Sync {
    /// Saves (or, by retention policy, skips) a finished session.
    fn save(&self, session: &FinishedSession<'_>) -> Result<(), SayAIError>;
}

/// Makes a fresh audio source per session. Called on the session thread, because a
/// real device stream must live on the thread that opened it.
pub type SourceFactory = Arc<dyn Fn() -> Box<dyn AudioSource> + Send + Sync>;

pub struct CoordinatorDeps {
    pub source: SourceFactory,
    pub providers: Arc<dyn ProviderResolver>,
    pub inserter: Arc<Mutex<dyn TextInserter + Send>>,
    pub events: Arc<dyn EventSink>,
    /// Runs async provider calls from the session thread.
    pub runtime: tokio::runtime::Handle,
    /// Decides whether the provider may be called at all (Local-only, ARCH §6.3).
    pub policy: Arc<crate::policy::PolicyGate>,
    /// `None` keeps nothing (tests, or before the database is ready).
    pub history: Option<Arc<dyn HistorySink>>,
    /// `None` never polishes.
    pub polisher: Option<Arc<dyn Polisher>>,
    /// `None`: Command mode fails with "set up an AI model".
    pub commander: Option<Arc<dyn Commander>>,
    /// `None`: voice control (Command mode with nothing selected) is unavailable.
    pub control: Option<SharedControl>,
}

struct Session {
    id: String,
    mode: CaptureMode,
    machine: CaptureMachine,
    error: Option<SayAIError>,
    cancel: CancellationToken,
    active: Option<ActiveProvider>,
    started_at: String,
    note_id: Option<String>,
}

pub struct Coordinator {
    deps: CoordinatorDeps,
    session: Mutex<Option<Session>>,
    epoch: Instant,
    /// Dictations in a row whose microphone sent only zeros (T-102).
    silent_streak: std::sync::atomic::AtomicU32,
}

/// The session's recording while it is being written (T-105). Dropped without
/// [`KeepGuard::keep`] (cancelled, failed, nothing saved), the file is deleted.
struct KeepGuard(Option<sayai_audio::keep::AudioKeeper>);

impl KeepGuard {
    fn start(active: &ActiveProvider, id: &str) -> Self {
        Self(
            active
                .keep_audio_in
                .as_deref()
                .and_then(|dir| sayai_audio::keep::AudioKeeper::create(dir, id).ok()),
        )
    }
    fn append(&mut self, samples: &[f32]) {
        // A write failure only loses the recording, never the dictation.
        if let Some(k) = self.0.as_mut() {
            if k.append(samples).is_err() {
                if let Some(k) = self.0.take() {
                    k.discard();
                }
            }
        }
    }
    fn keep(mut self) {
        if let Some(k) = self.0.take() {
            let _ = k.finish();
        }
    }
}

impl Drop for KeepGuard {
    fn drop(&mut self) {
        if let Some(k) = self.0.take() {
            k.discard();
        }
    }
}

/// Whisper clean-up, then filler removal when the user keeps it on (T-100).
fn clean_text(raw: &str, active: &ActiveProvider) -> String {
    let normalized = normalize_transcript(raw);
    if active.text.remove_fillers {
        sayai_core::fillers::remove_fillers(&normalized)
    } else {
        normalized
    }
}

fn is_active(status: CaptureStatus) -> bool {
    !matches!(
        status,
        CaptureStatus::Idle
            | CaptureStatus::Completed
            | CaptureStatus::Cancelled
            | CaptureStatus::Failed
    )
}

fn is_recording(status: CaptureStatus) -> bool {
    matches!(
        status,
        CaptureStatus::Starting | CaptureStatus::Capturing | CaptureStatus::Paused
    )
}

pub(crate) fn now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    sayai_platform::hardware::iso_utc(secs)
}

/// Chunk transcriptions still running (notes), in recording order.
type Pending = VecDeque<tokio::task::JoinHandle<Result<Vec<TranscriptSegment>, SayAIError>>>;

impl Coordinator {
    pub fn new(deps: CoordinatorDeps) -> Arc<Self> {
        Arc::new(Self {
            deps,
            session: Mutex::new(None),
            epoch: Instant::now(),
            silent_streak: std::sync::atomic::AtomicU32::new(0),
        })
    }

    fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    fn lock(&self) -> MutexGuard<'_, Option<Session>> {
        // A panic while holding the lock leaves plain data; keep going with it.
        self.session.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn snapshot(&self, s: &Session) -> CaptureState {
        CaptureState {
            session_id: Some(s.id.clone()),
            mode: Some(s.mode),
            status: s.machine.status(),
            provider_id: s.active.as_ref().map(|a| a.provider.id().to_string()),
            processing_location: s.active.as_ref().map(|a| a.provider.location()),
            elapsed_ms: Some(s.machine.elapsed_ms(self.now_ms())),
            error: s.error.clone(),
        }
    }

    /// True while a capture is recording or transcribing.
    pub fn is_busy(&self) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|s| is_active(s.machine.status()))
    }

    pub fn state(&self) -> CaptureState {
        match self.lock().as_ref() {
            Some(s) => self.snapshot(s),
            None => CaptureState::idle(),
        }
    }

    pub fn status(&self) -> CaptureStatus {
        self.lock()
            .as_ref()
            .map_or(CaptureStatus::Idle, |s| s.machine.status())
    }

    /// Applies `event` to session `id` (ignored if another session replaced it) and
    /// emits the new state if it changed. Returns the status afterwards.
    fn apply(
        &self,
        id: &str,
        event: CaptureEvent,
        error: Option<SayAIError>,
    ) -> Option<CaptureStatus> {
        let mut guard = self.lock();
        let s = guard.as_mut().filter(|s| s.id == id)?;
        if s.machine.handle(event, self.now_ms()) {
            if error.is_some() {
                s.error = error;
            }
            let state = self.snapshot(s);
            drop(guard);
            // Ids, statuses and error codes only: never transcript text (T-090).
            tracing::info!(
                target: "capture",
                session = id,
                mode = ?state.mode,
                status = ?state.status,
                error = ?state.error.as_ref().map(|e| e.code),
                "capture state"
            );
            self.deps.events.capture_state(&state);
            return Some(state.status);
        }
        Some(s.machine.status())
    }

    /// Starts a capture. Errors with `CAPTURE_ALREADY_ACTIVE` while one is running, or
    /// with the resolver's error (e.g. no model installed, STT-01) — that session is
    /// shown as failed so the overlay can explain what to do.
    pub fn start(self: &Arc<Self>, mode: CaptureMode) -> Result<String, SayAIError> {
        self.start_for(mode, None)
    }

    /// Like [`Self::start`]; a note recording with `note_id` is saved into that note.
    pub fn start_for(
        self: &Arc<Self>,
        mode: CaptureMode,
        note_id: Option<String>,
    ) -> Result<String, SayAIError> {
        let mut guard = self.lock();
        if guard
            .as_ref()
            .is_some_and(|s| is_active(s.machine.status()))
        {
            return Err(SayAIError::new(
                ErrorCode::CaptureAlreadyActive,
                "a capture is already running",
            ));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let mut machine = CaptureMachine::new(mode);
        machine.handle(CaptureEvent::Start, self.now_ms());
        let resolved = self.deps.providers.resolve();
        let session = Session {
            id: id.clone(),
            mode,
            machine,
            error: None,
            cancel: CancellationToken::new(),
            active: resolved.as_ref().ok().cloned(),
            started_at: now_iso(),
            note_id: note_id.filter(|_| mode == CaptureMode::Note),
        };
        let state = self.snapshot(&session);
        let cancel = session.cancel.clone();
        *guard = Some(session);
        drop(guard);
        self.deps.events.capture_state(&state);

        let active = match resolved {
            Ok(a) => a,
            Err(e) => {
                self.apply(&id, CaptureEvent::DeviceError, Some(e.clone()));
                return Err(e);
            }
        };
        // The model unloads after a while idle; start loading it now, while the user
        // speaks, instead of after the key is released (~3 s on a CPU).
        if !active.provider.is_loaded() {
            let provider = Arc::clone(&active.provider);
            let language = active.language.clone();
            self.deps.runtime.spawn(async move {
                let req = TranscribeRequest {
                    session_id: "warm-up".into(),
                    audio: vec![0.0; 4_000],
                    sample_rate_hz: 16_000,
                    language,
                    prompt: None,
                    offset_ms: 0,
                };
                let _ = provider.transcribe(req, CancellationToken::new()).await;
            });
        }

        let me = Arc::clone(self);
        let thread_id = id.clone();
        std::thread::Builder::new()
            .name("sayai-session".into())
            .spawn(move || me.run_session(&thread_id, &cancel))
            .map_err(|_| SayAIError::new(ErrorCode::Internal, "cannot start capture thread"))?;
        Ok(id)
    }

    /// Ends recording; the session goes on to transcribe (or is cancelled as too short).
    pub fn stop(&self) {
        let id = self.lock().as_ref().map(|s| s.id.clone());
        if let Some(id) = id {
            self.apply(&id, CaptureEvent::Stop, None);
        }
    }

    /// Notes only: stop capturing until [`Self::resume`] (NOTE-02).
    pub fn pause(&self) {
        let id = self.lock().as_ref().map(|s| s.id.clone());
        if let Some(id) = id {
            self.apply(&id, CaptureEvent::Pause, None);
        }
    }

    pub fn resume(&self) {
        let id = self.lock().as_ref().map(|s| s.id.clone());
        if let Some(id) = id {
            self.apply(&id, CaptureEvent::Resume, None);
        }
    }

    /// Discards the session: nothing is transcribed, inserted or saved (CAP-05).
    pub fn cancel(&self) {
        let found = self
            .lock()
            .as_ref()
            .map(|s| (s.id.clone(), s.cancel.clone()));
        if let Some((id, token)) = found {
            token.cancel();
            self.apply(&id, CaptureEvent::Cancel, None);
        }
    }

    /// Hotkey entry point: maps press/release to start/stop for the current status.
    pub fn handle_trigger(self: &Arc<Self>, mode: HotkeyMode, signal: TriggerSignal) {
        match map_trigger(mode, signal, self.status()) {
            Some(CaptureEvent::Start) => {
                // Errors are already shown as a failed capture state; a race with the
                // UI's start button simply loses.
                let _ = self.start(CaptureMode::Dictation);
            }
            Some(CaptureEvent::Stop) => self.stop(),
            // Auto-repeat while holding (CAP-02) and presses while busy are ignored.
            _ => {}
        }
    }

    /// The Command-mode hotkey (held): press starts a command when nothing is
    /// recording; release ends it. Ignored while a dictation or note is running.
    pub fn handle_command_trigger(self: &Arc<Self>, signal: CommandSignal) {
        let running = self
            .lock()
            .as_ref()
            .filter(|s| is_active(s.machine.status()))
            .map(|s| (s.mode, s.machine.status()));
        let recording_command = matches!(
            running,
            Some((
                CaptureMode::Command,
                CaptureStatus::Starting | CaptureStatus::Capturing
            ))
        );
        match signal {
            CommandSignal::Pressed if running.is_none() => {
                let _ = self.start(CaptureMode::Command);
            }
            CommandSignal::Released if recording_command => self.stop(),
            // A Ctrl shortcut, not a command: drop it without a trace.
            CommandSignal::Cancelled if recording_command => self.cancel(),
            _ => {}
        }
    }

    /// Command mode, after transcription. With text selected: asks the AI model to
    /// apply the spoken instruction and returns the text to paste. With nothing
    /// selected: voice control — performs the spoken action (ADR-020).
    fn run_command(&self, instruction: &str) -> Result<CommandResult, SayAIError> {
        use sayai_core::voice_control::ComputerAction;
        let parsed = sayai_core::voice_control::parse(instruction);
        // Unambiguous commands run without looking at the selection (that also avoids a
        // false "selection": with nothing selected, VS Code copies the current line on
        // Ctrl+C). "open X" only counts when X is an installed app: "open the second
        // paragraph up" is an edit. "type/write …" is decided by the selection below.
        let unambiguous = match &parsed {
            Some(ComputerAction::OpenApp { name }) => self.knows_app(name),
            Some(ComputerAction::Type { .. }) | None => false,
            Some(_) => true,
        };
        if unambiguous {
            if let Some(action) = parsed {
                return self.perform(action).map(|()| CommandResult::Performed);
            }
        }
        let selection = self
            .deps
            .inserter
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .capture_selection();
        match (selection, parsed) {
            // Text selected: the whole phrase is an instruction for it ("write this in a
            // friendlier tone" must not type over the selection).
            (Some(selection), _) => self
                .edit_selection(instruction, &selection)
                .map(CommandResult::Paste),
            (None, Some(action)) => self.perform(action).map(|()| CommandResult::Performed),
            (None, None) => self
                .voice_control(instruction)
                .map(|()| CommandResult::Performed),
        }
    }

    /// Whether voice control would find an installed app called `name`.
    fn knows_app(&self, name: &str) -> bool {
        self.deps
            .control
            .as_ref()
            .is_some_and(|c| c.lock().unwrap_or_else(|p| p.into_inner()).knows_app(name))
    }

    /// Voice control for a phrase the offline parser didn't know: the AI fallback picks
    /// one action from the fixed set (ADR-020).
    fn voice_control(&self, phrase: &str) -> Result<(), SayAIError> {
        use sayai_core::voice_control::{parse, ComputerAction};
        let action = match parse(phrase) {
            Some(a) => a,
            None => {
                let not_understood = || {
                    SayAIError::new(
                        ErrorCode::VoiceCommandFailed,
                        format!(
                            "Didn't catch a command in \"{phrase}\". Try \"open Chrome\", \"press Enter\" or \"scroll down\"."
                        ),
                    )
                };
                let commander = self.deps.commander.as_ref().ok_or_else(not_understood)?;
                let fut = commander.to_action(phrase);
                let limit = commander.timeout();
                let answer = self
                    .deps
                    .runtime
                    .block_on(async move { tokio::time::timeout(limit, fut).await })
                    .map_err(|_| not_understood())?
                    .map_err(|_| not_understood())?;
                // Only one action from the fixed set is accepted (ADR-020).
                let json = sayai_core::prompts::tidy_command_output(&answer);
                serde_json::from_str::<ComputerAction>(&json).map_err(|_| not_understood())?
            }
        };
        self.perform(action)
    }

    /// Checks and performs one voice-control action.
    fn perform(&self, action: sayai_core::voice_control::ComputerAction) -> Result<(), SayAIError> {
        let control = self.deps.control.as_ref().ok_or_else(|| {
            SayAIError::new(
                ErrorCode::VoiceCommandFailed,
                "Voice control isn't available on this system yet.",
            )
        })?;
        sayai_core::voice_control::validate(&action)?;
        control
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .perform(&action)
            .map(|summary| tracing::info!(target: "capture", %summary, "voice control"))
    }

    /// Edits the selected text with the AI model; returns the text to paste.
    fn edit_selection(&self, instruction: &str, selection: &str) -> Result<String, SayAIError> {
        let commander = self.deps.commander.as_ref().ok_or_else(|| {
            SayAIError::new(
                ErrorCode::AiProviderUnavailable,
                "Command mode needs an AI model. Set one up in Settings › AI.",
            )
        })?;
        let fut = commander.run(instruction, selection);
        let limit = commander.timeout();
        let out = self
            .deps
            .runtime
            .block_on(async move { tokio::time::timeout(limit, fut).await })
            .map_err(|_| {
                SayAIError::new(
                    ErrorCode::AiProviderTimeout,
                    "The AI model took too long. Try again, or choose a smaller model in Settings › AI.",
                )
            })??;
        let out = sayai_core::prompts::tidy_command_output(&out);
        if out.is_empty() {
            return Err(SayAIError::new(
                ErrorCode::AiProviderUnavailable,
                "The AI model returned nothing. Try saying it another way.",
            ));
        }
        Ok(out)
    }

    /// The notes hotkey: starts a note when nothing is recording, stops a running note.
    /// Ignored while a dictation is running.
    pub fn toggle_note(self: &Arc<Self>) {
        let running = self
            .lock()
            .as_ref()
            .filter(|s| is_active(s.machine.status()))
            .map(|s| (s.mode, s.machine.status()));
        match running {
            None => {
                let _ = self.start(CaptureMode::Note);
            }
            Some((CaptureMode::Note, CaptureStatus::Capturing | CaptureStatus::Paused)) => {
                self.stop()
            }
            Some(_) => {}
        }
    }

    fn current_status(&self, id: &str) -> Option<CaptureStatus> {
        self.lock()
            .as_ref()
            .filter(|s| s.id == id)
            .map(|s| s.machine.status())
    }

    fn note_id_of(&self, id: &str) -> Option<String> {
        self.lock()
            .as_ref()
            .filter(|s| s.id == id)
            .and_then(|s| s.note_id.clone())
    }

    fn session_info(&self, id: &str) -> Option<(ActiveProvider, CaptureMode, String, u64)> {
        let now = self.now_ms();
        self.lock().as_ref().filter(|s| s.id == id).and_then(|s| {
            s.active
                .clone()
                .map(|a| (a, s.mode, s.started_at.clone(), s.machine.elapsed_ms(now)))
        })
    }

    /// Policy check, then start transcribing one chunk on the runtime.
    fn spawn_chunk(
        &self,
        id: &str,
        active: &ActiveProvider,
        audio: Vec<f32>,
        offset_ms: u64,
        cancel: &CancellationToken,
    ) -> Result<tokio::task::JoinHandle<Result<Vec<TranscriptSegment>, SayAIError>>, SayAIError>
    {
        // PRIV-01: the gate decides before the provider is ever called.
        self.deps.policy.check(crate::policy::NetworkOp::Stt {
            provider_id: active.provider.id(),
            location: active.provider.location(),
        })?;
        // T-101: custom words (and the Hinglish example) steer spelling.
        let (language, prompt) =
            sayai_stt::provider::speech_prompt(active.language.as_deref(), &active.text.vocabulary);
        let prompt = prompt.filter(|_| active.prompt_allowed);
        let req = TranscribeRequest {
            session_id: id.to_string(),
            audio,
            sample_rate_hz: STT_SAMPLE_RATE_HZ,
            language,
            prompt,
            offset_ms,
        };
        let (provider, token) = (Arc::clone(&active.provider), cancel.clone());
        Ok(self
            .deps
            .runtime
            .spawn(async move { provider.transcribe(req, token).await }))
    }

    /// Notes: collect finished chunks in order, renumber and emit their segments.
    fn drain_finished(
        &self,
        id: &str,
        active: &ActiveProvider,
        pending: &mut Pending,
        segments: &mut Vec<TranscriptSegment>,
        wait: bool,
    ) -> Result<(), SayAIError> {
        while let Some(front) = pending.front() {
            if !wait && !front.is_finished() {
                break;
            }
            let Some(handle) = pending.pop_front() else {
                break;
            };
            let chunk = self
                .deps
                .runtime
                .block_on(handle)
                .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))??;
            for mut seg in chunk {
                // Live lines get the same clean-up as the saved note; tag-only lines are dropped.
                seg.text = clean_text(&seg.text, active);
                if seg.text.is_empty() {
                    continue;
                }
                seg.sequence = segments.len() as u32;
                seg.id = format!("{id}-{}", seg.sequence);
                self.deps.events.transcript_final(&TranscriptFinal {
                    session_id: id.to_string(),
                    segment: seg.clone(),
                });
                segments.push(seg);
            }
        }
        Ok(())
    }

    fn run_session(&self, id: &str, cancel: &CancellationToken) {
        let Some((active, mode, _, _)) = self.session_info(id) else {
            return;
        };
        let source = (self.deps.source)();
        let stream = match source.open() {
            Ok(s) => s,
            Err(e) => {
                self.apply(id, CaptureEvent::DeviceError, Some(e));
                return;
            }
        };
        self.apply(id, CaptureEvent::StreamReady, None);
        let mut pump = CapturePump::new(stream.reader);
        let guard = stream.guard;

        let mut events = Vec::new();
        let mut last_clock = self.now_ms();
        let mut pending: Pending = VecDeque::new();
        let mut segments: Vec<TranscriptSegment> = Vec::new();
        let mut chunk_error: Option<SayAIError> = None;
        let mut speech_ended = false;
        let mut was_paused = false;
        // T-105: every chunk goes to the kept recording (speech or not, so playback keeps
        // its timing); the file is deleted unless the session ends up in History.
        let mut kept = KeepGuard::start(&active, id);
        let cut = |pump: &mut CapturePump,
                   pending: &mut Pending,
                   err: &mut Option<SayAIError>,
                   kept: &mut KeepGuard| {
            match pump.take_chunk() {
                Ok((audio, _)) if audio.is_empty() => {}
                Ok((audio, offset)) => {
                    kept.append(&audio);
                    // T-102: a note pause with no speech costs no transcription.
                    if sayai_audio::speech::has_speech(&audio) {
                        match self.spawn_chunk(id, &active, audio, offset, cancel) {
                            Ok(h) => pending.push_back(h),
                            Err(e) => *err = err.take().or(Some(e)),
                        }
                    }
                }
                Err(e) => *err = err.take().or(Some(e)),
            }
        };

        loop {
            std::thread::sleep(POLL_INTERVAL);
            pump.poll(&mut events);
            let paused = self.current_status(id) == Some(CaptureStatus::Paused);
            for e in events.drain(..) {
                match e {
                    PumpEvent::Level {
                        rms_dbfs,
                        peak_dbfs,
                    } if !paused => self.deps.events.audio_level(&AudioLevel::from_dbfs(
                        Some(id.to_string()),
                        rms_dbfs,
                        peak_dbfs,
                    )),
                    // A note keeps what was recorded before the microphone went away
                    // (T-093); a dictation fails so nothing half-heard is pasted (CAP-03).
                    PumpEvent::Error(err) if mode == CaptureMode::Note => {
                        tracing::warn!(target: "capture", session = id, code = ?err.code, "device lost during note");
                        self.deps.events.notice(
                            "The microphone stopped, so the note was saved up to that point.",
                        );
                        self.apply(id, CaptureEvent::Stop, None);
                    }
                    PumpEvent::Error(err) => {
                        self.apply(id, CaptureEvent::DeviceError, Some(err));
                    }
                    PumpEvent::SpeechEnd => speech_ended = true,
                    // Overflow surfaces in diagnostics later; capture continues.
                    _ => {}
                }
            }
            if mode == CaptureMode::Note {
                if paused {
                    // NOTE-02: finish what was said before the pause, keep nothing after.
                    if !was_paused {
                        cut(&mut pump, &mut pending, &mut chunk_error, &mut kept);
                    }
                    pump.discard_captured();
                } else if pump.captured_ms() >= NOTE_CHUNK_MAX_MS
                    || (speech_ended && pump.captured_ms() >= NOTE_CHUNK_MIN_MS)
                {
                    cut(&mut pump, &mut pending, &mut chunk_error, &mut kept);
                }
                speech_ended = false;
                was_paused = paused;
                if let Err(e) = self.drain_finished(id, &active, &mut pending, &mut segments, false)
                {
                    chunk_error = chunk_error.or(Some(e));
                }
            }
            // 120 s dictation limit (CAP-07).
            let status = self.apply(id, CaptureEvent::Tick, None);
            if !status.is_some_and(is_recording) {
                break;
            }
            let now = self.now_ms();
            if now - last_clock >= CLOCK_INTERVAL_MS {
                last_clock = now;
                let state = self
                    .lock()
                    .as_ref()
                    .filter(|s| s.id == id)
                    .map(|s| self.snapshot(s));
                if let Some(state) = state {
                    self.deps.events.capture_state(&state);
                }
            }
        }
        tracing::debug!(target: "perf", "capture loop ended");
        drop(guard);
        tracing::debug!(target: "perf", "stream closed");

        if self.current_status(id) != Some(CaptureStatus::Finalizing) {
            // Cancelled, too short, or device failure: discard audio and running chunks.
            for h in pending {
                h.abort();
            }
            return;
        }

        let result = match mode {
            CaptureMode::Note => {
                cut(&mut pump, &mut pending, &mut chunk_error, &mut kept);
                if self.apply(id, CaptureEvent::AudioDone, None) != Some(CaptureStatus::Processing)
                {
                    return;
                }
                match self.drain_finished(id, &active, &mut pending, &mut segments, true) {
                    Ok(()) => chunk_error.map_or(Ok(segments), Err),
                    Err(e) => Err(e),
                }
            }
            _ => {
                let t0 = Instant::now();
                let audio = pump.finish();
                tracing::debug!(
                    target: "perf",
                    ms = t0.elapsed().as_millis() as u64,
                    samples = audio.as_ref().map(Vec::len).unwrap_or(0),
                    "audio finalized"
                );
                if self.apply(id, CaptureEvent::AudioDone, None) != Some(CaptureStatus::Processing)
                {
                    return;
                }
                if let Ok(a) = &audio {
                    kept.append(a);
                }
                match audio {
                    // T-102: nothing was said; never let the model invent text.
                    Ok(a) if !sayai_audio::speech::has_speech(&a) => {
                        // Command mode: holding Ctrl for a mouse action (Ctrl+scroll,
                        // Ctrl+click) records nothing; say nothing either.
                        if mode != CaptureMode::Command {
                            self.no_speech(&a);
                        }
                        Ok(Vec::new())
                    }
                    audio => {
                        self.silent_streak
                            .store(0, std::sync::atomic::Ordering::Relaxed);
                        audio
                    .and_then(|audio| self.spawn_chunk(id, &active, audio, 0, cancel))
                    .and_then(|h| {
                        let t1 = Instant::now();
                        let r = self
                            .deps
                            .runtime
                            .block_on(h)
                            .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))?;
                        tracing::debug!(target: "perf", ms = t1.elapsed().as_millis() as u64, "transcribed");
                        r
                    })
                    }
                }
            }
        };

        // STT-03: a cancel during inference wins; never insert or save a late result.
        if cancel.is_cancelled() || self.current_status(id) != Some(CaptureStatus::Processing) {
            return;
        }
        let segments = match result {
            Ok(s) => s,
            Err(e) => {
                self.apply(id, CaptureEvent::TranscribeErr, Some(e));
                return;
            }
        };
        if self.finish(id, &active, segments) {
            kept.keep();
        }
    }

    /// Post-processing program (T-114): its output, or `None` to keep the text.
    /// Runs on the session thread, never the audio pump; failures tell the user why.
    fn run_hook(&self, active: &ActiveProvider, text: &str) -> Option<String> {
        use super::hook::{run_hook, HookError, HOOK_TIMEOUT};
        let program = active.hook.as_deref()?;
        if text.is_empty() {
            return None;
        }
        match run_hook(program, text, HOOK_TIMEOUT) {
            Ok(out) => Some(out),
            Err(HookError::Timeout) => {
                self.deps.events.notice(
                    "Your post-processing program took longer than 10 seconds, so the original text was used.",
                );
                None
            }
            Err(_) => {
                self.deps
                    .events
                    .notice("Your post-processing program failed, so the original text was used.");
                None
            }
        }
    }

    /// Builds the document, inserts (dictation), saves history, completes.
    /// Auto-polish (T-085): the cleaned text, or `None` to use the normalized text.
    /// Skips, failures and the timeout leave the original text and tell the user why.
    fn polish(&self, mode: CaptureMode, text: &str) -> Option<String> {
        use sayai_core::polish::PolishDecision;
        let p = self.deps.polisher.as_ref()?;
        match p.decide(mode, text) {
            PolishDecision::Skip(reason) => {
                if let Some(n) = reason.notice() {
                    self.deps.events.notice(n);
                }
                None
            }
            PolishDecision::Run { provider_id } => {
                let fut = p.polish(&provider_id, text);
                let limit = p.timeout();
                match self
                    .deps
                    .runtime
                    // The timer must be created inside the runtime.
                    .block_on(async move { tokio::time::timeout(limit, fut).await })
                {
                    Ok(Ok(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
                    Ok(Ok(_)) => None,
                    Ok(Err(_)) => {
                        self.deps
                            .events
                            .notice("Polish failed, so the original text was used.");
                        None
                    }
                    Err(_) => {
                        self.deps
                            .events
                            .notice("Polish took too long, so the original text was used.");
                        None
                    }
                }
            }
        }
    }

    /// T-102: tell the user nothing was heard; after three zero-filled clips in a row,
    /// say the microphone itself sends only silence.
    fn no_speech(&self, audio: &[f32]) {
        use std::sync::atomic::Ordering;
        if sayai_core::vad::is_digital_silence(audio) {
            let n = self.silent_streak.fetch_add(1, Ordering::Relaxed) + 1;
            if n >= 3 {
                self.silent_streak.store(0, Ordering::Relaxed);
                self.deps.events.notice(
                    "Your microphone is sending only silence. Check it in Settings › Audio.",
                );
                return;
            }
        } else {
            self.silent_streak.store(0, Ordering::Relaxed);
        }
        self.deps
            .events
            .notice("Nothing was heard. Check your microphone and speak a little closer.");
    }

    /// Returns true when the session is saved to History (its recording is then kept).
    fn finish(&self, id: &str, active: &ActiveProvider, segments: Vec<TranscriptSegment>) -> bool {
        let Some((_, mode, started_at, duration_ms)) = self.session_info(id) else {
            return false;
        };
        let note_id = self.note_id_of(id);
        let raw: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        let raw = raw.join(" ");
        let normalized = clean_text(&raw, active);
        // Shown line by line in notes: same clean-up, and lines that were only
        // "[BLANK_AUDIO]"-style tags disappear.
        let segments: Vec<TranscriptSegment> = segments
            .into_iter()
            .filter_map(|mut s| {
                s.text = clean_text(&s.text, active);
                (!s.text.is_empty()).then_some(s)
            })
            .collect();
        let (polished, text) = if mode == CaptureMode::Command {
            // The transcript is the instruction; what gets pasted is the AI's result,
            // stored as the polished text (History shows both).
            if normalized.is_empty() {
                (None, String::new())
            } else {
                match self.run_command(&normalized) {
                    Ok(CommandResult::Paste(out)) => (Some(out.clone()), out),
                    // Nothing to paste or save: the action already happened.
                    Ok(CommandResult::Performed) => (None, String::new()),
                    Err(e) => {
                        self.deps.events.notice(&e.message);
                        self.apply(id, CaptureEvent::TranscribeErr, Some(e));
                        return false;
                    }
                }
            }
        } else {
            let polished = self.polish(mode, &normalized);
            // What the user gets: the polished text when there is one.
            let text = polished.clone().unwrap_or_else(|| normalized.clone());
            // The hook sees the final text. Its output is stored as the polished text, so
            // History's "Current" matches what was inserted and "Raw" stays untouched.
            match self.run_hook(active, &text) {
                Some(out) => (Some(out.clone()), out),
                None => (polished, text),
            }
        };
        let doc = TranscriptDocument {
            id: uuid::Uuid::new_v4().to_string(),
            session_id: id.to_string(),
            raw_text: raw,
            normalized_text: normalized,
            polished_text: polished,
            edited_text: None,
            language: active.language.clone(),
            segments,
            provider_id: active.provider.id().to_string(),
            model_id: active.model_id.clone(),
            processing_location: active.provider.location(),
            created_at: now_iso(),
        };
        let saved = self.deps.history.is_some() && !text.is_empty();
        let save = |insertion: Option<InsertOutcome>| match &self.deps.history {
            Some(h) if !text.is_empty() => h.save(&FinishedSession {
                id,
                mode,
                active,
                started_at: &started_at,
                duration_ms,
                doc: &doc,
                insertion,
                note_id: note_id.as_deref(),
            }),
            _ => Ok(()),
        };

        // Notes are saved before completing: a note that can't be saved is a failure.
        if !matches!(mode, CaptureMode::Dictation | CaptureMode::Command) {
            if let Err(e) = save(None) {
                self.apply(id, CaptureEvent::TranscribeErr, Some(e));
                return false;
            }
        }
        let status = self.apply(id, CaptureEvent::TranscribeOk, None);
        if !text.is_empty() {
            self.deps.events.transcript_completed(&TranscriptCompleted {
                session_id: id.to_string(),
                transcript_id: Some(doc.id.clone()),
                display_text: text.clone(),
            });
        }
        if status != Some(CaptureStatus::Inserting) {
            return saved;
        }
        let mut outcome = None;
        if !text.is_empty() {
            let result = self
                .deps
                .inserter
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(&text, InsertToken(id.to_string()));
            tracing::debug!(target: "perf", "inserted");
            outcome = Some(result.outcome);
            self.deps.events.insertion_result(&InsertionResultEvent {
                session_id: id.to_string(),
                outcome: result.outcome,
                error: result.error,
            });
        }
        // The text is already in the target app; a history failure must not undo that.
        let saved = saved && save(outcome).is_ok();
        self.apply(id, CaptureEvent::InsertDone, None);
        saved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sayai_audio::MockAudioSource;
    use sayai_core::domain::{InsertOutcome, ProcessingLocation};
    use sayai_platform::insertion::MockInserter;
    use sayai_stt::MockSttProvider;

    #[derive(Default)]
    struct RecordingSink {
        states: Mutex<Vec<CaptureState>>,
        levels: Mutex<usize>,
        inserted: Mutex<Vec<InsertionResultEvent>>,
        completed: Mutex<Vec<TranscriptCompleted>>,
        finals: Mutex<Vec<TranscriptFinal>>,
        notices: Mutex<Vec<String>>,
    }

    /// (mode, normalized text, insertion outcome, segment start times, note id,
    /// polished text) per save.
    type SavedSession = (
        CaptureMode,
        String,
        Option<InsertOutcome>,
        Vec<u64>,
        Option<String>,
        Option<String>,
    );

    /// Records what would be saved.
    #[derive(Default)]
    struct RecordingHistory(Mutex<Vec<SavedSession>>);

    impl HistorySink for RecordingHistory {
        fn save(&self, s: &FinishedSession<'_>) -> Result<(), SayAIError> {
            let starts = s.doc.segments.iter().filter_map(|x| x.start_ms).collect();
            self.0.lock().unwrap().push((
                s.mode,
                s.doc.normalized_text.clone(),
                s.insertion,
                starts,
                s.note_id.map(str::to_string),
                s.doc.polished_text.clone(),
            ));
            Ok(())
        }
    }

    impl EventSink for RecordingSink {
        fn notice(&self, message: &str) {
            self.notices.lock().unwrap().push(message.to_string());
        }

        fn transcript_final(&self, event: &TranscriptFinal) {
            self.finals.lock().unwrap().push(event.clone());
        }
        fn capture_state(&self, state: &CaptureState) {
            self.states.lock().unwrap().push(state.clone());
        }
        fn audio_level(&self, _level: &AudioLevel) {
            *self.levels.lock().unwrap() += 1;
        }
        fn insertion_result(&self, event: &InsertionResultEvent) {
            self.inserted.lock().unwrap().push(event.clone());
        }
        fn transcript_completed(&self, event: &TranscriptCompleted) {
            self.completed.lock().unwrap().push(event.clone());
        }
    }

    struct Harness {
        coordinator: Arc<Coordinator>,
        sink: Arc<RecordingSink>,
        inserter: Arc<Mutex<MockInserter>>,
        _rt: tokio::runtime::Runtime,
    }

    /// `ms` of real recorded speech at 48 kHz (the speech gate rejects synthetic tones).
    fn speech(ms: u32) -> Vec<f32> {
        static VOICE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
        let voice = VOICE.get_or_init(|| {
            let p = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../tests/fixtures/hello_en_3s.wav"
            );
            let (rate, ch, s) =
                sayai_core::wav::decode_wav_pcm16(&std::fs::read(p).unwrap()).unwrap();
            assert_eq!(rate, 48_000);
            s.chunks(usize::from(ch))
                .map(|f| f.iter().sum::<f32>() / f.len() as f32)
                // Skip the clip's leading silence; steady speech from 0.95 s.
                .skip(48 * 950)
                .collect()
        });
        voice
            .iter()
            .copied()
            .cycle()
            .take((48 * ms) as usize)
            .collect()
    }

    fn harness(provider: MockSttProvider, source: SourceFactory) -> Harness {
        harness_with(Arc::new(provider), source, false)
    }

    fn harness_with(
        provider: Arc<dyn SpeechProvider>,
        source: SourceFactory,
        local_only: bool,
    ) -> Harness {
        harness_full(Arc::new(FixedProvider(provider)), source, local_only, None)
    }

    fn harness_full(
        providers: Arc<dyn ProviderResolver>,
        source: SourceFactory,
        local_only: bool,
        history: Option<Arc<dyn HistorySink>>,
    ) -> Harness {
        harness_polish(providers, source, local_only, history, None)
    }

    fn harness_polish(
        providers: Arc<dyn ProviderResolver>,
        source: SourceFactory,
        local_only: bool,
        history: Option<Arc<dyn HistorySink>>,
        polisher: Option<Arc<dyn Polisher>>,
    ) -> Harness {
        harness_all(providers, source, local_only, history, polisher, None)
    }

    fn harness_all(
        providers: Arc<dyn ProviderResolver>,
        source: SourceFactory,
        local_only: bool,
        history: Option<Arc<dyn HistorySink>>,
        polisher: Option<Arc<dyn Polisher>>,
        commander: Option<Arc<dyn Commander>>,
    ) -> Harness {
        harness_ctl(
            providers, source, local_only, history, polisher, commander, None,
        )
    }

    fn harness_ctl(
        providers: Arc<dyn ProviderResolver>,
        source: SourceFactory,
        local_only: bool,
        history: Option<Arc<dyn HistorySink>>,
        polisher: Option<Arc<dyn Polisher>>,
        commander: Option<Arc<dyn Commander>>,
        control: Option<SharedControl>,
    ) -> Harness {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .unwrap();
        let sink = Arc::new(RecordingSink::default());
        let inserter = Arc::new(Mutex::new(MockInserter::default()));
        let coordinator = Coordinator::new(CoordinatorDeps {
            source,
            providers,
            inserter: inserter.clone(),
            events: sink.clone(),
            runtime: rt.handle().clone(),
            policy: Arc::new(crate::policy::PolicyGate::new(local_only)),
            history,
            polisher,
            commander,
            control,
        });
        Harness {
            coordinator,
            sink,
            inserter,
            _rt: rt,
        }
    }

    fn mock_source(ms: u32) -> SourceFactory {
        Arc::new(move || {
            Box::new(MockAudioSource::from_samples(speech(ms), 48_000).realtime(true))
                as Box<dyn AudioSource>
        })
    }

    fn wait_for(h: &Harness, status: CaptureStatus) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while h.coordinator.status() != status {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {status:?}, at {:?}",
                h.coordinator.status()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn cap_01_hold_and_release_inserts_once() {
        let h = harness(MockSttProvider::new("hello world"), mock_source(3_000));
        let c = &h.coordinator;
        c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        for _ in 0..3 {
            c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed); // auto-repeat
        }
        std::thread::sleep(Duration::from_millis(600));
        c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Released);
        wait_for(&h, CaptureStatus::Completed);

        let ins = h.inserter.lock().unwrap();
        assert_eq!(ins.inserted.len(), 1);
        assert_eq!(ins.inserted[0].0, "Hello world");
        let events = h.sink.inserted.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].outcome, InsertOutcome::Pasted);
        assert_eq!(
            h.sink.completed.lock().unwrap()[0].display_text,
            "Hello world"
        );
        assert!(*h.sink.levels.lock().unwrap() > 3, "levels were emitted");

        let statuses: Vec<_> = h
            .sink
            .states
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.status)
            .collect();
        let first = |st| statuses.iter().position(|&s| s == st).unwrap();
        assert!(first(CaptureStatus::Starting) < first(CaptureStatus::Capturing));
        assert!(first(CaptureStatus::Capturing) < first(CaptureStatus::Finalizing));
        assert!(first(CaptureStatus::Processing) < first(CaptureStatus::Inserting));
        assert_eq!(*statuses.last().unwrap(), CaptureStatus::Completed);
    }

    #[test]
    fn cap_05_cancel_while_capturing_inserts_nothing() {
        let h = harness(MockSttProvider::new("hello"), mock_source(3_000));
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(500));
        h.coordinator.cancel();
        wait_for(&h, CaptureStatus::Cancelled);
        std::thread::sleep(Duration::from_millis(300));
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
        assert!(h.sink.completed.lock().unwrap().is_empty());
    }

    #[test]
    fn stt_03_cancel_during_inference_never_inserts() {
        let h = harness(
            MockSttProvider::new("late").with_delay(Duration::from_millis(1_500)),
            mock_source(3_000),
        );
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(500));
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Processing);
        h.coordinator.cancel();
        wait_for(&h, CaptureStatus::Cancelled);
        std::thread::sleep(Duration::from_millis(1_800));
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
        assert_eq!(h.coordinator.status(), CaptureStatus::Cancelled);
    }

    #[test]
    fn cap_06_short_tap_is_cancelled_silently() {
        let h = harness(MockSttProvider::new("x"), mock_source(3_000));
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Cancelled);
        std::thread::sleep(Duration::from_millis(200));
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
    }

    fn dictate_once(h: &Harness) {
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        std::thread::sleep(Duration::from_millis(900));
        h.coordinator.stop();
        wait_for(h, CaptureStatus::Completed);
    }

    #[test]
    fn t102_silence_is_never_transcribed_or_inserted() {
        let h = harness(
            MockSttProvider::new("Thank you."),
            source_of(silence(3_000)),
        );
        dictate_once(&h);
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
        let notices = h.sink.notices.lock().unwrap().clone();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].starts_with("Nothing was heard"), "{notices:?}");
    }

    #[test]
    fn t102_three_zero_filled_clips_blame_the_microphone() {
        let h = harness(MockSttProvider::new("x"), source_of(silence(3_000)));
        for _ in 0..3 {
            dictate_once(&h);
        }
        let notices = h.sink.notices.lock().unwrap().clone();
        assert_eq!(notices.len(), 3);
        assert!(notices[2].contains("sending only silence"), "{notices:?}");
    }

    #[test]
    fn t102_speech_is_still_transcribed() {
        let h = harness(MockSttProvider::new("hello"), mock_source(3_000));
        dictate_once(&h);
        assert_eq!(h.inserter.lock().unwrap().inserted.len(), 1);
        assert!(h.sink.notices.lock().unwrap().is_empty());
    }

    /// A resolver with chosen text settings (T-100/T-101).
    struct TextResolver(
        Arc<dyn SpeechProvider>,
        sayai_core::settings::TextSettings,
        Option<std::path::PathBuf>,
        Option<std::path::PathBuf>,
    );
    impl ProviderResolver for TextResolver {
        fn resolve(&self) -> Result<ActiveProvider, SayAIError> {
            Ok(ActiveProvider {
                provider: Arc::clone(&self.0),
                language: None,
                prompt_allowed: true,
                model_id: None,
                text: self.1.clone(),
                keep_audio_in: self.2.clone(),
                hook: self.3.clone(),
            })
        }
    }

    /// Records the prompt and language of every real request (not the warm-up).
    struct PromptSpy(Mutex<Vec<(Option<String>, Option<String>)>>);

    #[async_trait::async_trait]
    impl SpeechProvider for PromptSpy {
        fn id(&self) -> &str {
            "whisper-local"
        }
        fn display_name(&self) -> &str {
            "spy"
        }
        fn location(&self) -> ProcessingLocation {
            ProcessingLocation::Local
        }
        fn capabilities(&self) -> sayai_stt::SpeechCapabilities {
            MockSttProvider::new("x").capabilities()
        }
        async fn transcribe(
            &self,
            req: TranscribeRequest,
            _cancel: CancellationToken,
        ) -> Result<Vec<TranscriptSegment>, SayAIError> {
            if req.session_id != "warm-up" {
                self.0.lock().unwrap().push((req.language, req.prompt));
            }
            Ok(Vec::new())
        }
        async fn health_check(&self) -> Result<(), SayAIError> {
            Ok(())
        }
    }

    struct HinglishResolver(Arc<PromptSpy>, bool);
    impl ProviderResolver for HinglishResolver {
        fn resolve(&self) -> Result<ActiveProvider, SayAIError> {
            Ok(ActiveProvider {
                provider: self.0.clone(),
                language: Some("hinglish".into()),
                prompt_allowed: self.1,
                model_id: None,
                text: sayai_core::settings::TextSettings {
                    remove_fillers: true,
                    vocabulary: vec!["Boop".into()],
                },
                keep_audio_in: None,
                hook: None,
            })
        }
    }

    fn prompts_sent(prompt_allowed: bool) -> Vec<(Option<String>, Option<String>)> {
        let spy = Arc::new(PromptSpy(Mutex::new(Vec::new())));
        let h = harness_full(
            Arc::new(HinglishResolver(spy.clone(), prompt_allowed)),
            mock_source(3_000),
            false,
            None,
        );
        dictate_once(&h);
        let sent = spy.0.lock().unwrap().clone();
        sent
    }

    #[test]
    fn a_no_prompt_model_gets_no_prompt_even_with_custom_words_and_hinglish() {
        let sent = prompts_sent(false);
        assert!(!sent.is_empty(), "audio was transcribed");
        for (language, prompt) in sent {
            assert_eq!(language.as_deref(), Some("hi"), "language is still mapped");
            assert_eq!(prompt, None);
        }
    }

    #[test]
    fn a_normal_model_still_gets_the_hinglish_example_and_custom_words() {
        let sent = prompts_sent(true);
        assert!(!sent.is_empty());
        for (_, prompt) in sent {
            let p = prompt.expect("prompt sent");
            assert!(p.contains("Vocabulary: Boop.") && p.contains("Haan"), "{p}");
        }
    }
    #[test]
    fn t100_fillers_are_removed_unless_turned_off() {
        let on = harness(
            MockSttProvider::new("um, so we start uh now"),
            mock_source(3_000),
        );
        dictate_once(&on);
        assert_eq!(on.inserter.lock().unwrap().inserted[0].0, "So we start now");

        let off = harness_full(
            Arc::new(TextResolver(
                Arc::new(MockSttProvider::new("um, so we start uh now")),
                sayai_core::settings::TextSettings {
                    remove_fillers: false,
                    vocabulary: vec![],
                },
                None,
                None,
            )),
            mock_source(3_000),
            false,
            None,
        );
        dictate_once(&off);
        assert_eq!(
            off.inserter.lock().unwrap().inserted[0].0,
            "Um, so we start uh now"
        );
    }

    fn hook_run(said: &str) -> (Harness, Arc<RecordingHistory>) {
        let history = Arc::new(RecordingHistory::default());
        let h = harness_full(
            Arc::new(TextResolver(
                Arc::new(MockSttProvider::new(said)),
                Default::default(),
                None,
                Some(super::super::hook::test_program()),
            )),
            mock_source(3_000),
            false,
            Some(history.clone()),
        );
        dictate_once(&h);
        (h, history)
    }

    #[test]
    fn t114_hook_output_is_inserted_and_saved_as_the_current_text() {
        let (h, history) = hook_run("hello there");
        assert_eq!(h.inserter.lock().unwrap().inserted[0].0, "HELLO THERE");
        assert!(h.sink.notices.lock().unwrap().is_empty());
        let saved = history.0.lock().unwrap();
        assert_eq!(saved[0].1, "Hello there"); // normalized text stays intact
        assert_eq!(saved[0].5.as_deref(), Some("HELLO THERE"));
    }

    #[test]
    fn t114_failing_hook_inserts_the_original_text_and_says_so() {
        let (h, history) = hook_run("please exit3 now");
        assert_eq!(h.inserter.lock().unwrap().inserted[0].0, "Please exit3 now");
        assert_eq!(
            *h.sink.notices.lock().unwrap(),
            vec!["Your post-processing program failed, so the original text was used."]
        );
        assert_eq!(history.0.lock().unwrap()[0].5, None);
    }

    fn keep_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sayai-keep-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn wav_count(dir: &std::path::Path) -> usize {
        std::fs::read_dir(dir).map(|r| r.count()).unwrap_or(0)
    }

    #[test]
    fn t105_saved_sessions_keep_their_recording_cancelled_ones_do_not() {
        let dir = keep_dir("saved");
        let resolver = || {
            Arc::new(TextResolver(
                Arc::new(MockSttProvider::new("hello there")),
                Default::default(),
                Some(dir.clone()),
                None,
            )) as Arc<dyn ProviderResolver>
        };
        let history = Arc::new(RecordingHistory::default());
        let h = harness_full(resolver(), mock_source(3_000), false, Some(history.clone()));
        dictate_once(&h);
        assert_eq!(history.0.lock().unwrap().len(), 1);
        assert_eq!(wav_count(&dir), 1);
        let file = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .next()
            .unwrap()
            .path();
        let bytes = std::fs::read(&file).unwrap();
        let (rate, _, samples) = sayai_core::wav::decode_wav_pcm16(&bytes).unwrap();
        assert_eq!(rate, 16_000);
        assert!(samples.len() > 8_000, "about a second of audio");

        // Cancelled: nothing is left behind.
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        h.coordinator.cancel();
        wait_for(&h, CaptureStatus::Cancelled);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(wav_count(&dir), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn t105_keep_audio_off_writes_nothing() {
        let dir = keep_dir("off");
        let history = Arc::new(RecordingHistory::default());
        let h = harness_full(
            Arc::new(FixedProvider(Arc::new(MockSttProvider::new("hi")))),
            mock_source(3_000),
            false,
            Some(history),
        );
        dictate_once(&h);
        assert_eq!(wav_count(&dir), 0);
    }

    #[test]
    fn second_start_is_rejected_while_active() {
        let h = harness(MockSttProvider::new("x"), mock_source(3_000));
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        let err = h.coordinator.start(CaptureMode::Dictation).unwrap_err();
        assert_eq!(err.code, ErrorCode::CaptureAlreadyActive);
        h.coordinator.cancel();
    }

    #[test]
    fn device_failure_fails_the_session_with_its_error() {
        struct Broken;
        impl AudioSource for Broken {
            fn open(&self) -> Result<sayai_audio::CaptureStream, SayAIError> {
                Err(SayAIError::new(
                    ErrorCode::InputDeviceUnavailable,
                    "no microphone found",
                ))
            }
        }
        let h = harness(
            MockSttProvider::new("x"),
            Arc::new(|| Box::new(Broken) as Box<dyn AudioSource>),
        );
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&h, CaptureStatus::Failed);
        let state = h.coordinator.state();
        assert_eq!(
            state.error.map(|e| e.code),
            Some(ErrorCode::InputDeviceUnavailable)
        );
    }

    #[test]
    fn provider_error_fails_without_inserting() {
        let h = harness(
            MockSttProvider::new("x").failing(ErrorCode::SttProviderTimeout),
            mock_source(3_000),
        );
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(400));
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Failed);
        assert_eq!(
            h.coordinator.state().error.map(|e| e.code),
            Some(ErrorCode::SttProviderTimeout)
        );
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
    }

    #[test]
    fn priv_01_local_only_cloud_provider_gets_zero_calls() {
        let (cloud, calls) = CountingProvider::with_counter(ProcessingLocation::Cloud);
        let h = harness_with(cloud, mock_source(3_000), true);
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(400));
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Failed);
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "no cloud call"
        );
        assert_eq!(
            h.coordinator.state().error.map(|e| e.code),
            Some(ErrorCode::LocalOnlyPolicyBlocked)
        );
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
    }

    #[test]
    fn priv_01_loopback_provider_still_works_in_local_only() {
        let (local, calls) = CountingProvider::with_counter(ProcessingLocation::Local);
        let h = harness_with(local, mock_source(3_000), true);
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(400));
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Completed);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn cloud_provider_is_called_when_local_only_is_off() {
        let (cloud, calls) = CountingProvider::with_counter(ProcessingLocation::Cloud);
        let h = harness_with(cloud, mock_source(3_000), false);
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(400));
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Completed);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    /// A provider at a chosen location that counts how often it is called.
    struct CountingProvider {
        location: ProcessingLocation,
        calls: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl CountingProvider {
        fn with_counter(
            location: ProcessingLocation,
        ) -> (Arc<dyn SpeechProvider>, Arc<std::sync::atomic::AtomicUsize>) {
            let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let p = Arc::new(Self {
                location,
                calls: calls.clone(),
            });
            (p, calls)
        }
    }

    #[async_trait::async_trait]
    impl SpeechProvider for CountingProvider {
        fn id(&self) -> &str {
            "counting"
        }
        fn display_name(&self) -> &str {
            "Counting"
        }
        fn location(&self) -> ProcessingLocation {
            self.location
        }
        fn capabilities(&self) -> sayai_stt::SpeechCapabilities {
            sayai_stt::SpeechCapabilities::default()
        }
        async fn transcribe(
            &self,
            req: TranscribeRequest,
            cancel: CancellationToken,
        ) -> Result<Vec<sayai_core::domain::TranscriptSegment>, SayAIError> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            MockSttProvider::new("counted")
                .transcribe(req, cancel)
                .await
        }
        async fn health_check(&self) -> Result<(), SayAIError> {
            Ok(())
        }
    }

    fn silence(ms: u32) -> Vec<f32> {
        vec![0.0; (48 * ms) as usize]
    }

    fn source_of(samples: Vec<f32>) -> SourceFactory {
        Arc::new(move || {
            Box::new(MockAudioSource::from_samples(samples.clone(), 48_000).realtime(true))
                as Box<dyn AudioSource>
        })
    }

    /// A polisher with a fixed decision and reply, for T-085.
    struct TestPolisher {
        decision: sayai_core::polish::PolishDecision,
        reply: Result<String, SayAIError>,
        delay: Duration,
    }

    impl Polisher for TestPolisher {
        fn decide(&self, _mode: CaptureMode, _text: &str) -> sayai_core::polish::PolishDecision {
            self.decision.clone()
        }
        fn polish(&self, _provider_id: &str, _text: &str) -> PolishFuture {
            let (reply, delay) = (self.reply.clone(), self.delay);
            Box::pin(async move {
                tokio::time::sleep(delay).await;
                reply
            })
        }
        fn timeout(&self) -> Duration {
            Duration::from_millis(300)
        }
    }

    fn polish_run(polisher: TestPolisher) -> (Harness, Arc<RecordingHistory>) {
        let history = Arc::new(RecordingHistory::default());
        let h = harness_polish(
            Arc::new(FixedProvider(Arc::new(MockSttProvider::new(
                "um so send the report",
            )))),
            mock_source(3_000),
            false,
            Some(history.clone()),
            Some(Arc::new(polisher)),
        );
        h.coordinator
            .handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(600));
        h.coordinator
            .handle_trigger(HotkeyMode::Hold, TriggerSignal::Released);
        wait_for(&h, CaptureStatus::Completed);
        (h, history)
    }

    /// A commander that records what it was asked and replies with a fixed result.
    struct TestCommander {
        reply: Result<String, SayAIError>,
        asked: Mutex<Vec<(String, String)>>,
    }

    /// Records performed voice-control actions.
    #[derive(Clone, Default)]
    struct RecordingControl(Arc<Mutex<Vec<sayai_core::voice_control::ComputerAction>>>);

    impl sayai_platform::control::ComputerControl for RecordingControl {
        fn perform(
            &mut self,
            action: &sayai_core::voice_control::ComputerAction,
        ) -> Result<String, SayAIError> {
            self.0.lock().unwrap().push(action.clone());
            Ok("done".into())
        }
    }

    /// Holds the command key with nothing selected and says `phrase`.
    fn voice_run(
        phrase: &str,
        commander: Option<Arc<TestCommander>>,
    ) -> (Harness, RecordingControl, Arc<RecordingHistory>) {
        let history = Arc::new(RecordingHistory::default());
        let control = RecordingControl::default();
        let shared: SharedControl = Arc::new(Mutex::new(Box::new(control.clone())));
        let h = harness_ctl(
            Arc::new(FixedProvider(Arc::new(MockSttProvider::new(phrase)))),
            mock_source(3_000),
            false,
            Some(history.clone()),
            None,
            commander.map(|c| c as Arc<dyn Commander>),
            Some(shared),
        );
        h.coordinator.handle_command_trigger(CommandSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(600));
        h.coordinator
            .handle_command_trigger(CommandSignal::Released);
        (h, control, history)
    }

    #[test]
    fn voice_control_runs_a_known_phrase_without_ai() {
        use sayai_core::voice_control::ComputerAction;
        let (h, control, history) = voice_run("open notepad", None);
        wait_for(&h, CaptureStatus::Completed);
        assert_eq!(
            control.0.lock().unwrap().as_slice(),
            [ComputerAction::OpenApp {
                name: "notepad".into()
            }]
        );
        assert!(
            h.inserter.lock().unwrap().inserted.is_empty(),
            "nothing pasted"
        );
        assert!(
            history.0.lock().unwrap().is_empty(),
            "commands aren't saved"
        );
    }

    #[test]
    fn voice_control_asks_the_ai_for_unknown_phrases_and_accepts_only_known_actions() {
        use sayai_core::voice_control::{ComputerAction, NamedShortcut};
        let ai = Arc::new(TestCommander {
            reply: Ok("{\"action\":\"shortcut\",\"shortcut\":\"new_tab\"}".into()),
            asked: Mutex::new(Vec::new()),
        });
        let (h, control, _) = voice_run("give me a fresh browser tab", Some(ai));
        wait_for(&h, CaptureStatus::Completed);
        assert_eq!(
            control.0.lock().unwrap().as_slice(),
            [ComputerAction::Shortcut {
                shortcut: NamedShortcut::NewTab
            }]
        );

        // Anything outside the fixed set (or "none") is refused, with a hint.
        for reply in [
            "{\"action\":\"none\"}",
            "{\"action\":\"run_shell\",\"cmd\":\"x\"}",
            "sure!",
        ] {
            let ai = Arc::new(TestCommander {
                reply: Ok(reply.into()),
                asked: Mutex::new(Vec::new()),
            });
            let (h, control, _) = voice_run("what's the weather", Some(ai));
            wait_for(&h, CaptureStatus::Failed);
            assert!(control.0.lock().unwrap().is_empty(), "{reply}");
            assert!(h.sink.notices.lock().unwrap()[0].starts_with("Didn't catch a command"));
        }
    }

    #[test]
    fn a_known_command_runs_even_when_ctrl_c_returned_text() {
        use sayai_core::voice_control::ComputerAction;
        // VS Code copies the current line on Ctrl+C with nothing selected.
        let history = Arc::new(RecordingHistory::default());
        let control = RecordingControl::default();
        let shared: SharedControl = Arc::new(Mutex::new(Box::new(control.clone())));
        let ai = Arc::new(TestCommander {
            reply: Ok("must not be used".into()),
            asked: Mutex::new(Vec::new()),
        });
        let h = harness_ctl(
            Arc::new(FixedProvider(Arc::new(MockSttProvider::new("open chrome")))),
            mock_source(3_000),
            false,
            Some(history),
            None,
            Some(ai.clone() as Arc<dyn Commander>),
            Some(shared),
        );
        h.inserter.lock().unwrap().selection = Some("let x = 1; // current line".into());
        h.coordinator.handle_command_trigger(CommandSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(600));
        h.coordinator
            .handle_command_trigger(CommandSignal::Released);
        wait_for(&h, CaptureStatus::Completed);
        assert_eq!(
            control.0.lock().unwrap().as_slice(),
            [ComputerAction::OpenApp {
                name: "chrome".into()
            }]
        );
        assert!(ai.asked.lock().unwrap().is_empty(), "no AI edit");
        assert!(
            h.inserter.lock().unwrap().inserted.is_empty(),
            "nothing pasted"
        );
    }

    /// A local engine whose model is not loaded: records requests.
    struct ColdProvider {
        requests: Mutex<Vec<String>>,
    }

    #[async_trait::async_trait]
    impl SpeechProvider for ColdProvider {
        fn id(&self) -> &str {
            "whisper-local"
        }
        fn display_name(&self) -> &str {
            "cold"
        }
        fn location(&self) -> ProcessingLocation {
            ProcessingLocation::Local
        }
        fn capabilities(&self) -> sayai_stt::SpeechCapabilities {
            MockSttProvider::new("x").capabilities()
        }
        async fn transcribe(
            &self,
            req: TranscribeRequest,
            _cancel: CancellationToken,
        ) -> Result<Vec<TranscriptSegment>, SayAIError> {
            self.requests.lock().unwrap().push(req.session_id);
            Ok(Vec::new())
        }
        async fn health_check(&self) -> Result<(), SayAIError> {
            Ok(())
        }
        fn is_loaded(&self) -> bool {
            false
        }
    }

    #[test]
    fn a_cold_model_starts_loading_when_recording_starts() {
        let cold = Arc::new(ColdProvider {
            requests: Mutex::new(Vec::new()),
        });
        let h = harness_all(
            Arc::new(FixedProvider(cold.clone())),
            mock_source(3_000),
            false,
            None,
            None,
            None,
        );
        h.coordinator
            .handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(200));
        // Loading began while still recording, before any real transcription.
        assert_eq!(cold.requests.lock().unwrap().as_slice(), ["warm-up"]);
        h.coordinator.cancel();
    }

    /// Holds the command key with `selection` selected and says `phrase`; the AI replies
    /// "EDITED" and the app list knows only `apps`.
    fn edit_or_command(
        phrase: &str,
        selection: Option<&str>,
        apps: &'static [&'static str],
    ) -> (Harness, RecordingControl, Arc<TestCommander>) {
        #[derive(Clone)]
        struct Apps(RecordingControl, &'static [&'static str]);
        impl sayai_platform::control::ComputerControl for Apps {
            fn perform(
                &mut self,
                a: &sayai_core::voice_control::ComputerAction,
            ) -> Result<String, SayAIError> {
                self.0.perform(a)
            }
            fn knows_app(&self, name: &str) -> bool {
                self.1.iter().any(|a| a.eq_ignore_ascii_case(name.trim()))
            }
        }
        let control = RecordingControl::default();
        let shared: SharedControl = Arc::new(Mutex::new(Box::new(Apps(control.clone(), apps))));
        let ai = Arc::new(TestCommander {
            reply: Ok("EDITED".into()),
            asked: Mutex::new(Vec::new()),
        });
        let h = harness_ctl(
            Arc::new(FixedProvider(Arc::new(MockSttProvider::new(phrase)))),
            mock_source(3_000),
            false,
            None,
            None,
            Some(ai.clone() as Arc<dyn Commander>),
            Some(shared),
        );
        h.inserter.lock().unwrap().selection = selection.map(str::to_string);
        h.coordinator.handle_command_trigger(CommandSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(600));
        h.coordinator
            .handle_command_trigger(CommandSignal::Released);
        wait_for(&h, CaptureStatus::Completed);
        (h, control, ai)
    }

    #[test]
    fn write_with_a_selection_edits_it_instead_of_typing_over_it() {
        let (h, control, ai) =
            edit_or_command("write this in a friendlier tone", Some("Send it now."), &[]);
        assert!(control.0.lock().unwrap().is_empty(), "nothing typed");
        assert_eq!(ai.asked.lock().unwrap()[0].1, "Send it now.");
        assert_eq!(h.inserter.lock().unwrap().inserted[0].0, "EDITED");
        // Without a selection, "type …" types.
        let (_, control, ai) = edit_or_command("type hello world", None, &[]);
        assert_eq!(control.0.lock().unwrap().len(), 1);
        assert!(ai.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn open_counts_only_for_installed_apps() {
        // "open the second paragraph up" isn't an app: with a selection it's an edit.
        let (h, control, _) = edit_or_command(
            "open the second paragraph up",
            Some("Para one."),
            &["Chrome"],
        );
        assert!(control.0.lock().unwrap().is_empty());
        assert_eq!(h.inserter.lock().unwrap().inserted[0].0, "EDITED");
        // A real app opens even when Ctrl+C returned text (VS Code copies the line).
        let (_, control, ai) = edit_or_command("open chrome", Some("let x = 1;"), &["Chrome"]);
        assert_eq!(control.0.lock().unwrap().len(), 1);
        assert!(ai.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn command_key_cancel_drops_the_session() {
        let (h, _) = {
            let history = Arc::new(RecordingHistory::default());
            let h = harness(MockSttProvider::new("x"), mock_source(3_000));
            (h, history)
        };
        h.coordinator.handle_command_trigger(CommandSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        // Another key was pressed while holding Ctrl: a shortcut, not a command.
        h.coordinator
            .handle_command_trigger(CommandSignal::Cancelled);
        wait_for(&h, CaptureStatus::Cancelled);
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
    }

    impl Commander for TestCommander {
        fn to_action(&self, phrase: &str) -> PolishFuture {
            self.run(phrase, "")
        }

        fn run(&self, instruction: &str, selection: &str) -> PolishFuture {
            self.asked
                .lock()
                .unwrap()
                .push((instruction.to_string(), selection.to_string()));
            let reply = self.reply.clone();
            Box::pin(async move { reply })
        }
    }

    /// Holds the command hotkey while "make this shorter" is spoken, then releases it.
    fn command_run(
        commander: Option<Arc<TestCommander>>,
        selection: Option<&str>,
    ) -> (Harness, Arc<RecordingHistory>) {
        let history = Arc::new(RecordingHistory::default());
        let h = harness_all(
            Arc::new(FixedProvider(Arc::new(MockSttProvider::new(
                "make this shorter",
            )))),
            mock_source(3_000),
            false,
            Some(history.clone()),
            None,
            commander.map(|c| c as Arc<dyn Commander>),
        );
        h.inserter.lock().unwrap().selection = selection.map(str::to_string);
        h.coordinator.handle_command_trigger(CommandSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(600));
        h.coordinator
            .handle_command_trigger(CommandSignal::Released);
        (h, history)
    }

    #[test]
    fn command_mode_replaces_the_selection_with_the_ai_result() {
        let cmd = Arc::new(TestCommander {
            reply: Ok("\"A short version.\"".into()),
            asked: Mutex::new(Vec::new()),
        });
        let (h, history) = command_run(Some(cmd.clone()), Some("A long, rambling paragraph."));
        wait_for(&h, CaptureStatus::Completed);
        let asked = cmd.asked.lock().unwrap();
        assert_eq!(asked[0].0, "Make this shorter");
        assert_eq!(asked[0].1, "A long, rambling paragraph.");
        // Pasted over the selection, tidied (no wrapping quotes).
        assert_eq!(h.inserter.lock().unwrap().inserted[0].0, "A short version.");
        let saved = history.0.lock().unwrap();
        assert_eq!(saved[0].0, CaptureMode::Command);
        assert_eq!(
            saved[0].1, "Make this shorter",
            "the instruction is the transcript"
        );
        assert_eq!(saved[0].5.as_deref(), Some("A short version."));
    }

    #[test]
    fn command_mode_needs_an_ai_model() {
        let (h, history) = command_run(None, Some("text"));
        wait_for(&h, CaptureStatus::Failed);
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
        assert!(history.0.lock().unwrap().is_empty());
        assert!(h.sink.notices.lock().unwrap()[0].contains("Settings › AI"));
    }

    #[test]
    fn command_mode_reports_ai_errors_and_inserts_nothing() {
        let cmd = Arc::new(TestCommander {
            reply: Err(SayAIError::new(
                ErrorCode::LocalOnlyPolicyBlocked,
                "Local-only mode is on, so Boop won't send this to an online service.",
            )),
            asked: Mutex::new(Vec::new()),
        });
        let (h, _) = command_run(Some(cmd), Some("text"));
        wait_for(&h, CaptureStatus::Failed);
        assert!(h.inserter.lock().unwrap().inserted.is_empty());
        assert!(h.sink.notices.lock().unwrap()[0].starts_with("Local-only mode is on"));
    }

    #[test]
    fn command_release_does_not_stop_a_dictation() {
        let h = harness(MockSttProvider::new("hello"), mock_source(3_000));
        h.coordinator
            .handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
        wait_for(&h, CaptureStatus::Capturing);
        // The command key is pressed and released while dictating: both ignored.
        h.coordinator.handle_command_trigger(CommandSignal::Pressed);
        h.coordinator
            .handle_command_trigger(CommandSignal::Released);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(h.coordinator.status(), CaptureStatus::Capturing);
        assert_eq!(h.coordinator.state().mode, Some(CaptureMode::Dictation));
        h.coordinator.cancel();
    }

    fn run_polish(reply: Result<String, SayAIError>, delay_ms: u64) -> TestPolisher {
        TestPolisher {
            decision: sayai_core::polish::PolishDecision::Run {
                provider_id: "ollama".into(),
            },
            reply,
            delay: Duration::from_millis(delay_ms),
        }
    }

    #[test]
    fn polish_inserts_and_saves_the_cleaned_text() {
        let (h, history) = polish_run(run_polish(Ok("Send the report.".into()), 0));
        assert_eq!(h.inserter.lock().unwrap().inserted[0].0, "Send the report.");
        assert_eq!(
            h.sink.completed.lock().unwrap()[0].display_text,
            "Send the report."
        );
        let saved = history.0.lock().unwrap();
        assert_eq!(saved[0].1, "So send the report", "normalized kept");
        assert_eq!(saved[0].5.as_deref(), Some("Send the report."));
        assert!(h.sink.notices.lock().unwrap().is_empty());
    }

    #[test]
    fn ai_04_local_only_with_claude_skips_polish_with_a_notice() {
        use sayai_core::polish::{decide, PolishInputs};
        let mut settings = sayai_core::settings::AppSettings::defaults(r"C:\m", "en");
        settings.local_only = true;
        settings.auto_polish.enabled = true;
        settings.auto_polish.provider_id = Some("claude".into());
        let decision = decide(&PolishInputs {
            settings: &settings,
            mode: CaptureMode::Dictation,
            provider_location: Some(sayai_core::domain::ProcessingLocation::Cloud),
            disclosure_accepted: true,
            text: "um so send the report",
        });
        let (h, history) = polish_run(TestPolisher {
            decision,
            reply: Ok("must not be used".into()),
            delay: Duration::ZERO,
        });
        assert_eq!(
            h.inserter.lock().unwrap().inserted[0].0,
            "So send the report"
        );
        assert_eq!(history.0.lock().unwrap()[0].5, None);
        let notices = h.sink.notices.lock().unwrap();
        assert_eq!(notices.len(), 1);
        assert!(
            notices[0].to_lowercase().contains("local-only"),
            "{notices:?}"
        );
    }

    #[test]
    fn polish_timeout_inserts_the_original_and_says_so() {
        let (h, history) = polish_run(run_polish(Ok("too late".into()), 2_000));
        assert_eq!(
            h.inserter.lock().unwrap().inserted[0].0,
            "So send the report"
        );
        assert_eq!(history.0.lock().unwrap()[0].5, None);
        assert!(h.sink.notices.lock().unwrap()[0].contains("too long"));
    }

    #[test]
    fn polish_failure_inserts_the_original_and_says_so() {
        let err = SayAIError::new(ErrorCode::AiProviderUnavailable, "Ollama isn't running.");
        let (h, _) = polish_run(run_polish(Err(err), 0));
        assert_eq!(
            h.inserter.lock().unwrap().inserted[0].0,
            "So send the report"
        );
        assert!(h.sink.notices.lock().unwrap()[0].contains("Polish failed"));
    }

    #[test]
    fn polish_disabled_is_silent() {
        let (h, _) = polish_run(TestPolisher {
            decision: sayai_core::polish::PolishDecision::Skip(
                sayai_core::polish::SkipReason::Disabled,
            ),
            reply: Ok("x".into()),
            delay: Duration::ZERO,
        });
        assert_eq!(
            h.inserter.lock().unwrap().inserted[0].0,
            "So send the report"
        );
        assert!(h.sink.notices.lock().unwrap().is_empty());
    }

    fn with_history(
        provider: MockSttProvider,
        source: SourceFactory,
    ) -> (Harness, Arc<RecordingHistory>) {
        let history = Arc::new(RecordingHistory::default());
        let h = harness_full(
            Arc::new(FixedProvider(Arc::new(provider))),
            source,
            false,
            Some(history.clone()),
        );
        (h, history)
    }

    #[test]
    fn dictation_is_saved_after_insertion() {
        let (h, history) = with_history(MockSttProvider::new("hello"), mock_source(3_000));
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(400));
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Completed);
        let saved = history.0.lock().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].0, CaptureMode::Dictation);
        assert_eq!(saved[0].2, Some(InsertOutcome::Pasted));
        let done = h.sink.completed.lock().unwrap();
        assert!(
            done[0].transcript_id.is_some(),
            "UI can open the saved transcript"
        );
    }

    #[test]
    fn a_note_started_for_an_open_note_carries_its_id_to_history() {
        let (h, history) = with_history(MockSttProvider::new("part"), source_of(speech(1_500)));
        h.coordinator
            .start_for(CaptureMode::Note, Some("n-open".into()))
            .unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(1_800));
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Completed);
        let saved = history.0.lock().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].4.as_deref(), Some("n-open"));
    }

    #[test]
    fn notes_hotkey_toggles_a_note_and_leaves_dictation_alone() {
        let (h, history) = with_history(MockSttProvider::new("part"), mock_source(3_000));
        h.coordinator.toggle_note();
        wait_for(&h, CaptureStatus::Capturing);
        assert_eq!(h.coordinator.state().mode, Some(CaptureMode::Note));
        std::thread::sleep(Duration::from_millis(1_800));
        h.coordinator.toggle_note();
        wait_for(&h, CaptureStatus::Completed);
        assert_eq!(history.0.lock().unwrap()[0].0, CaptureMode::Note);

        // During a dictation the notes hotkey does nothing.
        let d = harness(MockSttProvider::new("hi"), mock_source(3_000));
        d.coordinator.start(CaptureMode::Dictation).unwrap();
        wait_for(&d, CaptureStatus::Capturing);
        d.coordinator.toggle_note();
        assert_eq!(d.coordinator.status(), CaptureStatus::Capturing);
        assert_eq!(d.coordinator.state().mode, Some(CaptureMode::Dictation));
        d.coordinator.cancel();
    }

    fn unplugged_after(ms: u64) -> SourceFactory {
        Arc::new(move || {
            Box::new(sayai_audio::PatternSource {
                sample_rate_hz: 16_000,
                speech_ms: 1_500,
                silence_ms: 1_200,
                total_ms: 300_000,
                fail_after_ms: Some(ms),
            }) as Box<dyn AudioSource>
        })
    }

    #[test]
    fn cap_03_unplugged_mid_dictation_fails_cleanly_and_the_app_stays_usable() {
        let (h, history) = with_history(MockSttProvider::new("hello"), unplugged_after(1_500));
        h.coordinator
            .handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
        wait_for(&h, CaptureStatus::Failed);
        let st = h.coordinator.state();
        assert_eq!(
            st.error.map(|e| e.code),
            Some(ErrorCode::InputDeviceUnavailable)
        );
        h.coordinator
            .handle_trigger(HotkeyMode::Hold, TriggerSignal::Released);
        assert!(
            h.inserter.lock().unwrap().inserted.is_empty(),
            "nothing pasted"
        );
        assert!(history.0.lock().unwrap().is_empty(), "nothing saved");
        // A new session can start right away (app usable).
        h.coordinator.start(CaptureMode::Dictation).unwrap();
        h.coordinator.cancel();
    }

    #[test]
    fn unplugged_mid_note_keeps_what_was_recorded() {
        let (h, history) = with_history(MockSttProvider::new("part"), unplugged_after(110_000));
        h.coordinator.start(CaptureMode::Note).unwrap();
        wait_for(&h, CaptureStatus::Completed);
        let saved = history.0.lock().unwrap();
        assert_eq!(saved.len(), 1, "the note was saved");
        assert_eq!(saved[0].0, CaptureMode::Note);
        assert!(!saved[0].1.is_empty());
        assert!(h.sink.notices.lock().unwrap()[0].contains("saved up to that point"));
    }

    /// Speech provider that records how much audio each request carried.
    #[derive(Default)]
    struct SizeRecordingStt {
        max_samples: std::sync::atomic::AtomicUsize,
        requests: std::sync::atomic::AtomicUsize,
    }

    #[async_trait::async_trait]
    impl SpeechProvider for SizeRecordingStt {
        fn id(&self) -> &str {
            "size-recorder"
        }
        fn display_name(&self) -> &str {
            "Size recorder"
        }
        fn location(&self) -> ProcessingLocation {
            ProcessingLocation::Local
        }
        fn capabilities(&self) -> sayai_stt::SpeechCapabilities {
            sayai_stt::SpeechCapabilities {
                streaming: false,
                partial_results: false,
                word_timestamps: false,
                language_detection: false,
                diarization: false,
                offline: true,
                cancellation: true,
            }
        }
        async fn transcribe(
            &self,
            req: sayai_stt::TranscribeRequest,
            _cancel: CancellationToken,
        ) -> Result<Vec<TranscriptSegment>, SayAIError> {
            use std::sync::atomic::Ordering::Relaxed;
            self.requests.fetch_add(1, Relaxed);
            self.max_samples.fetch_max(req.audio.len(), Relaxed);
            Ok(vec![TranscriptSegment {
                id: uuid::Uuid::new_v4().to_string(),
                session_id: req.session_id,
                sequence: 0,
                text: "part".into(),
                start_ms: Some(req.offset_ms),
                end_ms: None,
                speaker_id: None,
                confidence: None,
                is_final: true,
            }])
        }
        async fn health_check(&self) -> Result<(), SayAIError> {
            Ok(())
        }
    }

    /// NOTE-01 accelerated: a 30-minute note (long speech and pauses) streams segments
    /// throughout and never sends more than one ~30 s chunk at a time, so memory stays
    /// bounded. Plays ~100x faster than real time; run with
    /// `cargo test -p sayai-desktop note_01_thirty_minutes -- --ignored`.
    #[test]
    #[ignore = "about 20 s; run explicitly (T-088)"]
    fn note_01_thirty_minutes_accelerated_stays_bounded() {
        use std::sync::atomic::Ordering::Relaxed;
        const RATE: u32 = 16_000;
        const TOTAL_MS: u64 = 30 * 60 * 1000;
        let stt = Arc::new(SizeRecordingStt::default());
        let source: SourceFactory = Arc::new(|| {
            Box::new(sayai_audio::PatternSource {
                sample_rate_hz: RATE,
                speech_ms: 45_000,
                silence_ms: 1_500,
                total_ms: TOTAL_MS,
                fail_after_ms: None,
            }) as Box<dyn AudioSource>
        });
        let history = Arc::new(RecordingHistory::default());
        let h = harness_full(
            Arc::new(FixedProvider(stt.clone() as Arc<dyn SpeechProvider>)),
            source,
            false,
            Some(history.clone()),
        );
        h.coordinator.start(CaptureMode::Note).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        // Wait until the generator has played everything (its last segment ~30 min in).
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let last = h
                .sink
                .finals
                .lock()
                .unwrap()
                .last()
                .and_then(|f| f.segment.start_ms)
                .unwrap_or(0);
            if last >= TOTAL_MS - 50_000 {
                break;
            }
            assert!(Instant::now() < deadline, "only reached {last} ms");
            std::thread::sleep(Duration::from_millis(50));
        }
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Completed);

        let max = stt.max_samples.load(Relaxed);
        // 30 s chunk cap, plus at most one ring (2 s) and a poll of slack.
        assert!(max <= (RATE as usize) * 33, "a chunk carried {max} samples");
        let requests = stt.requests.load(Relaxed);
        assert!(requests >= 60, "expected ~80 chunks, got {requests}");
        let finals = h.sink.finals.lock().unwrap();
        let starts: Vec<u64> = finals.iter().filter_map(|f| f.segment.start_ms).collect();
        assert!(
            starts.windows(2).all(|w| w[0] < w[1]),
            "timestamps keep increasing"
        );
        let seqs: Vec<u32> = finals.iter().map(|f| f.segment.sequence).collect();
        assert_eq!(seqs, (0..finals.len() as u32).collect::<Vec<_>>());
        assert_eq!(
            history.0.lock().unwrap().len(),
            1,
            "saved once, as one note"
        );
    }

    #[test]
    fn note_01_chunks_at_pauses_streams_segments_and_saves_without_inserting() {
        let mut audio = speech(1_500);
        audio.extend(silence(1_200));
        audio.extend(speech(1_500));
        audio.extend(silence(1_200));
        let (h, history) = with_history(MockSttProvider::new("part"), source_of(audio));
        h.coordinator.start(CaptureMode::Note).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(5_600));
        let streamed_while_recording = h.sink.finals.lock().unwrap().len();
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Completed);

        assert!(streamed_while_recording >= 1, "segments arrive before stop");
        let finals = h.sink.finals.lock().unwrap();
        assert!(
            finals.len() >= 2,
            "one segment per chunk, got {}",
            finals.len()
        );
        let seqs: Vec<u32> = finals.iter().map(|f| f.segment.sequence).collect();
        assert_eq!(seqs, (0..finals.len() as u32).collect::<Vec<_>>());
        let starts: Vec<u64> = finals.iter().filter_map(|f| f.segment.start_ms).collect();
        assert!(
            starts.windows(2).all(|w| w[0] < w[1]),
            "monotonic: {starts:?}"
        );
        assert!(
            h.inserter.lock().unwrap().inserted.is_empty(),
            "notes never paste"
        );
        let saved = history.0.lock().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].0, CaptureMode::Note);
    }

    #[test]
    fn note_02_pause_captures_nothing_and_timestamps_continue() {
        let (h, history) = with_history(MockSttProvider::new("part"), source_of(speech(4_000)));
        h.coordinator.start(CaptureMode::Note).unwrap();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(1_200));
        h.coordinator.pause();
        wait_for(&h, CaptureStatus::Paused);
        std::thread::sleep(Duration::from_millis(1_500));
        h.coordinator.resume();
        wait_for(&h, CaptureStatus::Capturing);
        std::thread::sleep(Duration::from_millis(1_600));
        h.coordinator.stop();
        wait_for(&h, CaptureStatus::Completed);

        let saved = history.0.lock().unwrap();
        let starts = &saved[0].3;
        assert!(starts.len() >= 2, "{starts:?}");
        // The chunk after the pause starts where recorded audio ended (~1.2 s), not
        // where the wall clock is (~2.7 s): paused time is not in the note.
        assert!(starts[1] < 2_000, "{starts:?}");
    }

    #[test]
    fn stt_01_no_model_fails_at_start_with_install_action() {
        struct NoModel;
        impl ProviderResolver for NoModel {
            fn resolve(&self) -> Result<ActiveProvider, SayAIError> {
                Err(SayAIError::new(ErrorCode::ModelNotInstalled, "no model")
                    .with_action(sayai_core::error::ErrorAction::InstallModel))
            }
        }
        let h = harness_full(Arc::new(NoModel), mock_source(1_000), false, None);
        let e = h.coordinator.start(CaptureMode::Dictation).unwrap_err();
        assert_eq!(e.code, ErrorCode::ModelNotInstalled);
        let state = h.coordinator.state();
        assert_eq!(state.status, CaptureStatus::Failed);
        assert_eq!(
            state.error.and_then(|e| e.action),
            Some(sayai_core::error::ErrorAction::InstallModel)
        );
        // Nothing is stuck: a later start is allowed again.
        assert_eq!(
            h.coordinator
                .start(CaptureMode::Dictation)
                .unwrap_err()
                .code,
            ErrorCode::ModelNotInstalled
        );
    }

    #[test]
    fn new_session_after_completion() {
        let h = harness(MockSttProvider::new("one"), mock_source(3_000));
        for _ in 0..2 {
            h.coordinator.start(CaptureMode::Dictation).unwrap();
            wait_for(&h, CaptureStatus::Capturing);
            std::thread::sleep(Duration::from_millis(400));
            h.coordinator.stop();
            wait_for(&h, CaptureStatus::Completed);
        }
        assert_eq!(h.inserter.lock().unwrap().inserted.len(), 2);
    }
}
