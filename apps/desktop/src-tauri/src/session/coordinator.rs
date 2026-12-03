//! Session coordinator v1 (T-026): one capture at a time, from trigger to insertion.
//!
//! hotkey/command → [`CaptureMachine`] → audio source + [`CapturePump`] on a session
//! thread → 16 kHz audio → [`SpeechProvider`] → normalize → [`TextInserter`] → events.
//!
//! Every status change goes through the state machine under one lock, so a late
//! result from a cancelled session can never insert (STT-03). Tauri-free: events go
//! to an [`EventSink`], so the whole flow is tested with mocks.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use sayai_audio::{AudioSource, CapturePump, PumpEvent, STT_SAMPLE_RATE_HZ};
use sayai_core::capture_fsm::{CaptureEvent, CaptureMachine};
use sayai_core::domain::{CaptureMode, CaptureStatus};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::events::{AudioLevel, CaptureState, InsertionResultEvent, TranscriptCompleted};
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

pub trait EventSink: Send + Sync {
    fn capture_state(&self, state: &CaptureState);
    fn audio_level(&self, level: &AudioLevel);
    fn insertion_result(&self, event: &InsertionResultEvent);
    fn transcript_completed(&self, event: &TranscriptCompleted);
}

/// Makes a fresh audio source per session. Called on the session thread, because a
/// real device stream must live on the thread that opened it.
pub type SourceFactory = Arc<dyn Fn() -> Box<dyn AudioSource> + Send + Sync>;

pub struct CoordinatorDeps {
    pub source: SourceFactory,
    pub provider: Arc<dyn SpeechProvider>,
    pub inserter: Arc<Mutex<dyn TextInserter + Send>>,
    pub events: Arc<dyn EventSink>,
    /// Runs async provider calls from the session thread.
    pub runtime: tokio::runtime::Handle,
    /// Decides whether the provider may be called at all (Local-only, ARCH §6.3).
    pub policy: Arc<crate::policy::PolicyGate>,
}

struct Session {
    id: String,
    mode: CaptureMode,
    machine: CaptureMachine,
    error: Option<SayAIError>,
    cancel: CancellationToken,
}

pub struct Coordinator {
    deps: CoordinatorDeps,
    session: Mutex<Option<Session>>,
    epoch: Instant,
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

impl Coordinator {
    pub fn new(deps: CoordinatorDeps) -> Arc<Self> {
        Arc::new(Self {
            deps,
            session: Mutex::new(None),
            epoch: Instant::now(),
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
            provider_id: Some(self.deps.provider.id().to_string()),
            processing_location: Some(self.deps.provider.location()),
            elapsed_ms: Some(s.machine.elapsed_ms(self.now_ms())),
            error: s.error.clone(),
        }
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
            self.deps.events.capture_state(&state);
            return Some(state.status);
        }
        Some(s.machine.status())
    }

    /// Starts a capture. Errors with `CAPTURE_ALREADY_ACTIVE` while one is running.
    pub fn start(self: &Arc<Self>, mode: CaptureMode) -> Result<String, SayAIError> {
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
        let session = Session {
            id: id.clone(),
            mode,
            machine,
            error: None,
            cancel: CancellationToken::new(),
        };
        let state = self.snapshot(&session);
        let cancel = session.cancel.clone();
        *guard = Some(session);
        drop(guard);
        self.deps.events.capture_state(&state);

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
                // Only fails when already active, which map_trigger has ruled out; a race
                // with the UI's start button simply loses.
                let _ = self.start(CaptureMode::Dictation);
            }
            Some(CaptureEvent::Stop) => self.stop(),
            // Auto-repeat while holding (CAP-02) and presses while busy are ignored.
            _ => {}
        }
    }

    fn current_status(&self, id: &str) -> Option<CaptureStatus> {
        self.lock()
            .as_ref()
            .filter(|s| s.id == id)
            .map(|s| s.machine.status())
    }

    fn run_session(&self, id: &str, cancel: &CancellationToken) {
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
        loop {
            std::thread::sleep(POLL_INTERVAL);
            pump.poll(&mut events);
            for e in events.drain(..) {
                match e {
                    PumpEvent::Level {
                        rms_dbfs,
                        peak_dbfs,
                    } => self.deps.events.audio_level(&AudioLevel::from_dbfs(
                        Some(id.to_string()),
                        rms_dbfs,
                        peak_dbfs,
                    )),
                    PumpEvent::Error(err) => {
                        self.apply(id, CaptureEvent::DeviceError, Some(err));
                    }
                    // Overflow is reported by T-056; VAD drives note chunking there too.
                    PumpEvent::Overflow { .. } | PumpEvent::SpeechStart | PumpEvent::SpeechEnd => {}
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
        drop(guard);

        if self.current_status(id) != Some(CaptureStatus::Finalizing) {
            return; // cancelled, too short, or device failure: discard the audio
        }
        let audio = match pump.finish() {
            Ok(a) => a,
            Err(e) => {
                self.apply(id, CaptureEvent::AudioDone, None);
                self.apply(id, CaptureEvent::TranscribeErr, Some(e));
                return;
            }
        };
        if self.apply(id, CaptureEvent::AudioDone, None) != Some(CaptureStatus::Processing) {
            return;
        }

        // PRIV-01: the gate decides before the provider is ever called.
        let op = crate::policy::NetworkOp::Stt {
            provider_id: self.deps.provider.id(),
            location: self.deps.provider.location(),
        };
        if let Err(e) = self.deps.policy.check(op) {
            self.apply(id, CaptureEvent::TranscribeErr, Some(e));
            return;
        }

        let request = TranscribeRequest {
            session_id: id.to_string(),
            audio,
            sample_rate_hz: STT_SAMPLE_RATE_HZ,
            language: None,
            prompt: None,
            offset_ms: 0,
        };
        let result = self
            .deps
            .runtime
            .block_on(self.deps.provider.transcribe(request, cancel.clone()));

        // STT-03: a cancel during inference wins; never insert a late result.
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
        let raw: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        let text = normalize_transcript(&raw.join(" "));
        let status = self.apply(id, CaptureEvent::TranscribeOk, None);
        if !text.is_empty() {
            self.deps.events.transcript_completed(&TranscriptCompleted {
                session_id: id.to_string(),
                transcript_id: None,
                display_text: text.clone(),
            });
        }
        if status != Some(CaptureStatus::Inserting) {
            return; // notes are not inserted
        }
        if !text.is_empty() {
            let result = self
                .deps
                .inserter
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(&text, InsertToken(id.to_string()));
            self.deps.events.insertion_result(&InsertionResultEvent {
                session_id: id.to_string(),
                outcome: result.outcome,
                error: result.error,
            });
        }
        self.apply(id, CaptureEvent::InsertDone, None);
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
    }

    impl EventSink for RecordingSink {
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

    fn speech(ms: u32) -> Vec<f32> {
        let n = (48 * ms) as usize;
        (0..n).map(|i| (i as f32 * 0.04).sin() * 0.4).collect()
    }

    fn harness(provider: MockSttProvider, source: SourceFactory) -> Harness {
        harness_with(Arc::new(provider), source, false)
    }

    fn harness_with(
        provider: Arc<dyn SpeechProvider>,
        source: SourceFactory,
        local_only: bool,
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
            provider,
            inserter: inserter.clone(),
            events: sink.clone(),
            runtime: rt.handle().clone(),
            policy: Arc::new(crate::policy::PolicyGate::new(local_only)),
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
