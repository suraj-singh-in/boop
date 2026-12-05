//! Logging (T-090): `tracing` to daily rolling files in the app's log folder, through a
//! redaction layer that masks API keys and bearer tokens (SECURITY_PRIVACY §4).
//!
//! Rules for log calls anywhere in Boop: log ids, statuses, error codes and timings —
//! never transcript text, prompts, note bodies, audio or keys. The redaction layer is
//! defence in depth, not a licence to log secrets.

use std::io::{self, Write};
use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

/// Daily files `sayai.YYYY-MM-DD.log`; older ones beyond this many are removed.
const KEEP_FILES: usize = 7;
const FILE_PREFIX: &str = "sayai";

/// Wraps a writer and masks secrets in every line before it is written.
pub struct RedactingWriter<W: Write>(pub W);

impl<W: Write> Write for RedactingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        let clean = sayai_core::redact::redact(&text);
        self.0.write_all(clean.as_bytes())?;
        // Report the caller's bytes as written: the masked text may differ in length.
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// `MakeWriter` that hands out redacting writers around another `MakeWriter`.
#[derive(Clone)]
pub struct Redacting<M>(pub M);

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for Redacting<M> {
    type Writer = RedactingWriter<M::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        RedactingWriter(self.0.make_writer())
    }
}

fn filter() -> EnvFilter {
    // `SAYAI_LOG=debug` for troubleshooting; info by default.
    EnvFilter::try_from_env("SAYAI_LOG").unwrap_or_else(|_| EnvFilter::new("info"))
}

/// Starts logging to `log_dir`. Keep the returned guard alive for the app's lifetime
/// (dropping it flushes the file). Returns `None` if logging could not start (the app
/// still runs; there is just no log file).
pub fn init(log_dir: &Path) -> Option<WorkerGuard> {
    std::fs::create_dir_all(log_dir).ok()?;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(FILE_PREFIX)
        .filename_suffix("log")
        .max_log_files(KEEP_FILES)
        .build(log_dir)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_env_filter(filter())
        .with_ansi(false)
        .with_target(true)
        .with_writer(Redacting(writer))
        .try_init()
        .ok()?;
    Some(guard)
}

#[cfg(test)]
mod logging_privacy {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use sayai_core::settings::HotkeyMode;
    use sayai_core::trigger::TriggerSignal;
    use sayai_platform::insertion::MockInserter;
    use sayai_stt::MockSttProvider;

    use super::*;
    use crate::session::coordinator::{
        Coordinator, CoordinatorDeps, EventSink, FixedProvider, SourceFactory,
    };

    /// Collects everything written, for scanning.
    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl Write for Buffer {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Buffer {
        type Writer = Buffer;
        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    struct Quiet;
    impl EventSink for Quiet {
        fn capture_state(&self, _: &sayai_core::events::CaptureState) {}
        fn audio_level(&self, _: &sayai_core::events::AudioLevel) {}
        fn insertion_result(&self, _: &sayai_core::events::InsertionResultEvent) {}
        fn transcript_completed(&self, _: &sayai_core::events::TranscriptCompleted) {}
    }

    const MARKER: &str = "purple elephant marker phrase";

    #[test]
    fn logging_privacy_dictation_text_and_keys_never_reach_the_log() {
        let buf = Buffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::new("trace"))
            .with_ansi(false)
            .with_writer(Redacting(buf.clone()))
            .finish();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .unwrap();
        let source: SourceFactory = Arc::new(|| {
            let n = 48 * 3_000;
            let voice = sayai_audio::source::fixture_voice_48k().unwrap();
            let speech: Vec<f32> = voice.iter().copied().cycle().take(n).collect();
            Box::new(sayai_audio::MockAudioSource::from_samples(speech, 48_000).realtime(true))
                as Box<dyn sayai_audio::AudioSource>
        });
        let inserter = Arc::new(Mutex::new(MockInserter::default()));
        tracing::subscriber::with_default(subscriber, || {
            let c = Coordinator::new(CoordinatorDeps {
                source,
                providers: Arc::new(FixedProvider(Arc::new(MockSttProvider::new(MARKER)))),
                inserter: inserter.clone(),
                events: Arc::new(Quiet),
                runtime: rt.handle().clone(),
                policy: Arc::new(crate::policy::PolicyGate::new(false)),
                history: None,
                polisher: None,
                commander: None,
                control: None,
            });
            c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
            std::thread::sleep(Duration::from_millis(700));
            c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Released);
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while c.status() != sayai_core::domain::CaptureStatus::Completed {
                assert!(
                    std::time::Instant::now() < deadline,
                    "dictation did not finish"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
            // A careless log line with a key must still come out masked.
            tracing::warn!("provider said: invalid key sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUV");
        });
        assert!(
            inserter.lock().unwrap().inserted[0]
                .0
                .to_lowercase()
                .contains("purple elephant"),
            "the dictation really ran"
        );
        let log = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        assert!(
            log.contains("capture"),
            "the coordinator logged its states:\n{log}"
        );
        assert!(
            !log.to_lowercase().contains("purple elephant"),
            "transcript text in log:\n{log}"
        );
        assert!(
            !log.contains("ABCDEFGHIJKLMNOPQRSTUV"),
            "key in log:\n{log}"
        );
        assert!(
            log.contains("sk-ant-****"),
            "masked key keeps its prefix:\n{log}"
        );
    }

    #[test]
    fn logging_privacy_redacting_writer_masks_bearer_tokens() {
        let mut out = RedactingWriter(Vec::new());
        let line = b"Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123\n";
        assert_eq!(out.write(line).unwrap(), line.len());
        let s = String::from_utf8(out.0).unwrap();
        assert!(!s.contains("abcdefghijklmnopqrstuvwxyz0123"), "{s}");
    }

    #[test]
    fn logging_init_writes_to_the_folder() {
        let dir = std::env::temp_dir().join(format!("sayai-log-{}", uuid::Uuid::new_v4()));
        // A global subscriber may already be set by another test; init then returns None,
        // which is the documented "no log file" outcome. The folder is created either way.
        let _ = init(&dir);
        assert!(dir.is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
