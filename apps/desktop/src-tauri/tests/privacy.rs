//! Privacy suite (T-091): SECURITY_PRIVACY §11, PRIV-01..07, automated where possible.
//! Run with `cargo test -p sayai-desktop --test privacy`.
//!
//! Covered elsewhere and referenced here: PRIV-05 checksum mismatch
//! (`sayai-models` download tests, needs HTTPS), PRIV-06 overlay UI states
//! (`overlay/*.test.tsx`), log scanning (`logging_privacy` unit test).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use sayai_ai::AiRegistry;
use sayai_core::ai::TextAction;
use sayai_core::domain::{
    CaptureMode, CaptureStatus, ProcessingLocation, TranscriptDocument, TranscriptSegment,
};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::events::{AudioLevel, CaptureState, InsertionResultEvent, TranscriptCompleted};
use sayai_core::policy::classify_endpoint;
use sayai_core::settings::{AppSettings, HistoryRetention, HotkeyMode};
use sayai_core::trigger::TriggerSignal;
use sayai_desktop_lib::ai_actions::{save_result, Outcome, RunTextActionArgs};
use sayai_desktop_lib::ai_providers::{self, AiProviderInput, KIND_ANTHROPIC, OLLAMA_ID};
use sayai_desktop_lib::history_commands::{remove_all, remove_transcript};
use sayai_desktop_lib::overlay::{overlay_action, OverlayAction};
use sayai_desktop_lib::policy::{NetworkOp, PolicyGate};
use sayai_desktop_lib::session::coordinator::{
    ActiveProvider, Coordinator, CoordinatorDeps, EventSink, FinishedSession, FixedProvider,
    SourceFactory,
};
use sayai_desktop_lib::session::wiring::save_finished;
use sayai_platform::insertion::MockInserter;
use sayai_platform::secrets::MemoryStore;
use sayai_store::repo::{history, notes};
use sayai_store::Connection;
use sayai_stt::{SpeechCapabilities, SpeechProvider, TranscribeRequest};
use tokio_util::sync::CancellationToken;

const KEY: &str = "sk-ant-api03-PRIVACYTESTKEYPRIVACYTESTKEY";

fn db() -> sayai_desktop_lib::app_db::Db {
    let mut c = sayai_store::db::open_in_memory().unwrap();
    sayai_store::migrate::migrate(&mut c, sayai_store::migrate::MIGRATIONS).unwrap();
    Arc::new(Mutex::new(c))
}

/// A cloud speech provider that counts every call.
#[derive(Default)]
struct CountingCloudStt(AtomicUsize);

#[async_trait]
impl SpeechProvider for CountingCloudStt {
    fn id(&self) -> &str {
        "cloud-mock"
    }
    fn display_name(&self) -> &str {
        "Cloud mock"
    }
    fn location(&self) -> ProcessingLocation {
        ProcessingLocation::Cloud
    }
    fn capabilities(&self) -> SpeechCapabilities {
        SpeechCapabilities {
            streaming: false,
            partial_results: false,
            word_timestamps: false,
            language_detection: false,
            diarization: false,
            offline: false,
            cancellation: true,
        }
    }
    async fn transcribe(
        &self,
        _req: TranscribeRequest,
        _cancel: CancellationToken,
    ) -> Result<Vec<TranscriptSegment>, SayAIError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(vec![])
    }
    async fn health_check(&self) -> Result<(), SayAIError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

struct Quiet;
impl EventSink for Quiet {
    fn capture_state(&self, _: &CaptureState) {}
    fn audio_level(&self, _: &AudioLevel) {}
    fn insertion_result(&self, _: &InsertionResultEvent) {}
    fn transcript_completed(&self, _: &TranscriptCompleted) {}
}

fn speech_source() -> SourceFactory {
    Arc::new(|| {
        // Real speech: the transcription gate rejects synthetic tones (T-103).
        let p = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../tests/fixtures/hello_en_3s.wav"
        );
        let (_, ch, s) = sayai_core::wav::decode_wav_pcm16(&std::fs::read(p).unwrap()).unwrap();
        let speech: Vec<f32> = s
            .chunks(usize::from(ch))
            .map(|f| f.iter().sum::<f32>() / f.len() as f32)
            .skip(48 * 950)
            .collect();
        Box::new(sayai_audio::MockAudioSource::from_samples(speech, 48_000).realtime(true))
            as Box<dyn sayai_audio::AudioSource>
    })
}

fn wait_until_done(c: &Coordinator) -> CaptureStatus {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let s = c.status();
        if matches!(
            s,
            CaptureStatus::Completed | CaptureStatus::Failed | CaptureStatus::Cancelled
        ) {
            return s;
        }
        assert!(Instant::now() < deadline, "capture stuck at {s:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn priv_01_local_only_sends_nothing_to_cloud_speech() {
    let cloud = Arc::new(CountingCloudStt::default());
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_time()
        .build()
        .unwrap();
    for mode in [CaptureMode::Dictation, CaptureMode::Note] {
        let c = Coordinator::new(CoordinatorDeps {
            source: speech_source(),
            providers: Arc::new(FixedProvider(cloud.clone() as Arc<dyn SpeechProvider>)),
            inserter: Arc::new(Mutex::new(MockInserter::default())),
            events: Arc::new(Quiet),
            runtime: rt.handle().clone(),
            policy: Arc::new(PolicyGate::new(true)),
            history: None,
            polisher: None,
            commander: None,
            control: None,
        });
        if mode == CaptureMode::Dictation {
            c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
            std::thread::sleep(Duration::from_millis(700));
            c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Released);
        } else {
            c.start(CaptureMode::Note).unwrap();
            std::thread::sleep(Duration::from_millis(1_500));
            c.stop();
        }
        let end = wait_until_done(&c);
        assert_ne!(
            end,
            CaptureStatus::Completed,
            "{mode:?} must not complete via cloud"
        );
    }
    assert_eq!(
        cloud.0.load(Ordering::SeqCst),
        0,
        "zero calls to the cloud provider"
    );
}

#[test]
fn priv_01_local_only_blocks_cloud_ai_and_keeps_ollama() {
    let conn = db();
    let conn = conn.lock().unwrap();
    let store = MemoryStore::default();
    let reg = AiRegistry::new();
    ai_providers::save(
        &conn,
        &store,
        &reg,
        None,
        AiProviderInput {
            id: None,
            kind: KIND_ANTHROPIC.into(),
            display_name: "Claude".into(),
            base_url: None,
            cleanup_model: String::new(),
            general_model: String::new(),
            api_key: Some(KEY.into()),
        },
    )
    .unwrap();
    ai_providers::accept_disclosure(&conn, "claude").unwrap();
    ai_providers::load_registry(&conn, &store, &reg).unwrap();
    let gate = PolicyGate::new(true);
    let err = ai_providers::prepare(&conn, &reg, &gate, "claude", true)
        .err()
        .unwrap();
    assert_eq!(err.code, ErrorCode::LocalOnlyPolicyBlocked);
    assert!(ai_providers::prepare(&conn, &reg, &gate, OLLAMA_ID, true).is_ok());
    // Auto-polish decides to skip a cloud provider in Local-only (AI-04).
    let mut settings = AppSettings::defaults(r"C:\m", "en");
    settings.local_only = true;
    settings.auto_polish.enabled = true;
    settings.auto_polish.provider_id = Some("claude".into());
    let d = sayai_core::polish::decide(&sayai_core::polish::PolishInputs {
        settings: &settings,
        mode: CaptureMode::Dictation,
        provider_location: Some(ProcessingLocation::Cloud),
        disclosure_accepted: true,
        text: "hello",
    });
    assert!(matches!(d, sayai_core::polish::PolishDecision::Skip(_)));
    // Speech provider tests to the cloud are refused too.
    assert!(gate
        .check(NetworkOp::Stt {
            provider_id: "groq",
            location: ProcessingLocation::Cloud
        })
        .is_err());
}

fn doc(id: &str, session: &str, text: &str) -> TranscriptDocument {
    TranscriptDocument {
        id: id.into(),
        session_id: session.into(),
        raw_text: text.into(),
        normalized_text: text.into(),
        polished_text: None,
        edited_text: None,
        language: Some("en".into()),
        segments: vec![],
        provider_id: "whisper-local".into(),
        model_id: None,
        processing_location: ProcessingLocation::Local,
        created_at: "2026-12-04T10:00:00.000Z".into(),
    }
}

fn finished<'a>(
    id: &'a str,
    mode: CaptureMode,
    active: &'a ActiveProvider,
    d: &'a TranscriptDocument,
) -> FinishedSession<'a> {
    FinishedSession {
        id,
        mode,
        active,
        started_at: "2026-12-04T10:00:00.000Z",
        duration_ms: 2_000,
        doc: d,
        insertion: None,
        note_id: None,
    }
}

fn active() -> ActiveProvider {
    ActiveProvider {
        provider: Arc::new(sayai_stt::MockSttProvider::new("x")),
        language: Some("en".into()),
        prompt_allowed: true,
        model_id: None,
        text: Default::default(),
        keep_audio_in: None,
        hook: None,
    }
}

#[test]
fn priv_02_no_audio_is_kept_after_dictation_or_notes() {
    let db = db();
    let a = active();
    let d1 = doc("t1", "s1", "dictated words");
    let d2 = doc("t2", "s2", "note words");
    save_finished(
        &db,
        HistoryRetention::Forever,
        &finished("s1", CaptureMode::Dictation, &a, &d1),
    )
    .unwrap();
    save_finished(
        &db,
        HistoryRetention::Forever,
        &finished("s2", CaptureMode::Note, &a, &d2),
    )
    .unwrap();
    let conn = db.lock().unwrap();
    let with_audio: i64 = conn
        .query_row(
            "SELECT count(*) FROM capture_sessions WHERE audio_file_path IS NOT NULL AND audio_file_path != ''",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(with_audio, 0);
    // Retention "none" keeps no dictation at all.
    drop(conn);
    let d3 = doc("t3", "s3", "gone");
    save_finished(
        &db,
        HistoryRetention::None,
        &finished("s3", CaptureMode::Dictation, &a, &d3),
    )
    .unwrap();
    assert!(history::get(&db.lock().unwrap(), "t3").unwrap().is_none());
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn priv_03_deleting_history_removes_rows_index_and_ai_results() {
    let db = db();
    let a = active();
    let d1 = doc("t1", "s1", "budget meeting notes");
    let d2 = doc("t2", "s2", "second budget item");
    save_finished(
        &db,
        HistoryRetention::Forever,
        &finished("s1", CaptureMode::Dictation, &a, &d1),
    )
    .unwrap();
    save_finished(
        &db,
        HistoryRetention::Forever,
        &finished("s2", CaptureMode::Dictation, &a, &d2),
    )
    .unwrap();
    let mut conn = db.lock().unwrap();
    let args = |id: &str| RunTextActionArgs {
        provider_id: None,
        action: TextAction::Summarize,
        text: "x".into(),
        instructions: None,
        model_id: None,
        source_type: Some("transcript".into()),
        source_id: Some(id.into()),
    };
    let out = Outcome {
        text: "summary of budget".into(),
        usage: None,
    };
    for t in ["t1", "t2"] {
        save_result(
            &conn,
            &args(t),
            "ollama",
            "m",
            ProcessingLocation::Local,
            &out,
        )
        .unwrap();
    }
    let indexed = |c: &Connection| {
        count(
            c,
            "SELECT count(*) FROM search_index WHERE search_index MATCH 'budget'",
        )
    };
    assert_eq!(indexed(&conn), 2);

    remove_transcript(&mut conn, "t1").unwrap();
    assert!(history::get(&conn, "t1").unwrap().is_none());
    assert_eq!(indexed(&conn), 1);
    assert!(notes::list_for_source(&conn, "transcript", "t1")
        .unwrap()
        .is_empty());

    remove_all(&mut conn).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM transcripts"), 0);
    assert_eq!(count(&conn, "SELECT count(*) FROM capture_sessions"), 0);
    assert_eq!(indexed(&conn), 0);
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM ai_results WHERE source_type = 'transcript'"
        ),
        0
    );
}

#[test]
fn priv_04_keys_never_reach_the_database_or_settings_export() {
    let db = db();
    let conn = db.lock().unwrap();
    let store = MemoryStore::default();
    ai_providers::save(
        &conn,
        &store,
        &AiRegistry::new(),
        None,
        AiProviderInput {
            id: None,
            kind: KIND_ANTHROPIC.into(),
            display_name: "Claude".into(),
            base_url: None,
            cleanup_model: String::new(),
            general_model: String::new(),
            api_key: Some(KEY.into()),
        },
    )
    .unwrap();
    // Dump every text value of every table.
    let tables: Vec<String> = {
        let mut st = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .unwrap();
        st.query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    for t in tables {
        let mut st = conn.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
        let cols = st.column_count();
        let mut rows = st.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for i in 0..cols {
                if let Ok(Some(v)) = row.get::<_, Option<String>>(i) {
                    assert!(!v.contains("PRIVACYTESTKEY"), "key found in table {t}");
                }
            }
        }
    }
    let settings = AppSettings::defaults(r"C:\m", "en");
    assert!(!serde_json::to_string(&settings)
        .unwrap()
        .contains("PRIVACYTESTKEY"));
    let infos = ai_providers::list(&conn, &store, None).unwrap();
    assert!(!serde_json::to_string(&infos)
        .unwrap()
        .contains("PRIVACYTESTKEY"));
}

#[tokio::test]
async fn priv_05_downloads_refuse_traversal_plain_http_and_missing_hashes() {
    for bad in ["../evil.bin", "..\\evil.bin", "dir/evil.bin", "..", ""] {
        assert!(!sayai_core::catalogue::is_valid_file_name(bad), "{bad:?}");
    }
    let client = sayai_models::download::download_client().unwrap();
    let base = sayai_models::download::DownloadRequest {
        artifact_id: "a".into(),
        url: "https://example.com/model.bin".into(),
        file_name: "../../evil.bin".into(),
        size_bytes: 10,
        sha256: "a".repeat(64),
        root: std::env::temp_dir().join("sayai-priv05"),
        subdir: None,
    };
    let cancel = CancellationToken::new();
    let traversal = sayai_models::download::download(&client, &base, &cancel, |_| {}).await;
    assert!(
        traversal.is_err(),
        "path traversal must be refused before any I/O"
    );
    let http = sayai_models::download::DownloadRequest {
        url: "http://example.com/model.bin".into(),
        file_name: "model.bin".into(),
        ..base.clone()
    };
    assert!(
        sayai_models::download::download(&client, &http, &cancel, |_| {})
            .await
            .is_err()
    );
    let unhashed = sayai_models::download::DownloadRequest {
        sha256: String::new(),
        file_name: "model.bin".into(),
        ..base
    };
    assert!(
        sayai_models::download::download(&client, &unhashed, &cancel, |_| {})
            .await
            .is_err()
    );
}

#[test]
fn priv_06_the_overlay_shows_in_every_recording_state() {
    for s in [
        CaptureStatus::Starting,
        CaptureStatus::Capturing,
        CaptureStatus::Paused,
    ] {
        assert_eq!(overlay_action(s), OverlayAction::Show, "{s:?}");
    }
}

#[test]
fn priv_07_only_loopback_counts_as_local() {
    for local in [
        "http://127.0.0.1:11434/v1",
        "http://localhost:8080",
        "http://[::1]:9000/v1",
    ] {
        assert_eq!(
            classify_endpoint(local),
            ProcessingLocation::Local,
            "{local}"
        );
    }
    for cloud in [
        "http://localhost.example.com/v1",
        "http://192.168.1.20:11434/v1",
        "http://10.0.0.5/v1",
        "https://api.groq.com/openai/v1",
        "http://127.0.0.1.nip.io/v1",
    ] {
        assert_eq!(
            classify_endpoint(cloud),
            ProcessingLocation::Cloud,
            "{cloud}"
        );
    }
}
