//! End to end with the real Parakeet files (T-108): adopt the model folder through the
//! model manager, activate it, load it as the provider, and dictate a recorded clip
//! through the real coordinator. Needs the parakeet build and the extracted model:
//!
//!   set SAYAI_PARAKEET_DIR=D:\SayAI\spike-models\sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8
//!   cargo test -p sayai-desktop --features parakeet --test parakeet_e2e -- --ignored --nocapture
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code
#![cfg(feature = "parakeet")]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sayai_core::domain::CaptureStatus;
use sayai_core::events::{AudioLevel, CaptureState, InsertionResultEvent, TranscriptCompleted};
use sayai_core::settings::HotkeyMode;
use sayai_core::trigger::TriggerSignal;
use sayai_desktop_lib::model_manager::{DownloadEvents, ModelManager};
use sayai_desktop_lib::policy::PolicyGate;
use sayai_desktop_lib::session::coordinator::{
    Coordinator, CoordinatorDeps, EventSink, FixedProvider, SourceFactory,
};
use sayai_desktop_lib::session::wiring::check_parakeet_language;
use sayai_platform::insertion::MockInserter;
use sayai_stt::parakeet::{ParakeetConfig, ParakeetProvider};
use sayai_stt::SpeechProvider;

#[derive(Default)]
struct Texts(Mutex<Vec<String>>);

impl EventSink for Texts {
    fn capture_state(&self, _: &CaptureState) {}
    fn audio_level(&self, _: &AudioLevel) {}
    fn insertion_result(&self, _: &InsertionResultEvent) {}
    fn transcript_completed(&self, t: &TranscriptCompleted) {
        self.0.lock().unwrap().push(t.display_text.clone());
    }
}

struct NoEvents;

impl DownloadEvents for NoEvents {
    fn progress(&self, _: &sayai_core::models_api::ModelDownloadProgress) {}
}

#[test]
#[ignore = "needs SAYAI_PARAKEET_DIR and the parakeet build"]
fn adopted_parakeet_model_dictates_the_hello_clip() {
    let real = PathBuf::from(std::env::var("SAYAI_PARAKEET_DIR").expect("set SAYAI_PARAKEET_DIR"));
    let root = std::env::temp_dir().join(format!("sayai-parakeet-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);

    // The catalogue names the folder; copy only the four files it lists.
    let catalogue = sayai_desktop_lib::models::shipped_catalogue().unwrap();
    let artifact = catalogue
        .artifacts
        .iter()
        .find(|a| a.runtime_id == "sherpa-onnx")
        .expect("parakeet in the catalogue");
    let dir = root
        .join("whisper")
        .join(artifact.folder.as_deref().unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    for name in std::iter::once(&artifact.file_name)
        .chain(artifact.extra_files.iter().map(|f| &f.file_name))
    {
        std::fs::copy(real.join(name), dir.join(name)).unwrap();
    }

    let mut conn = sayai_store::db::open_in_memory().unwrap();
    sayai_store::migrate::migrate(&mut conn, sayai_store::migrate::MIGRATIONS).unwrap();
    let models = ModelManager::new(Arc::new(Mutex::new(conn)), Arc::new(NoEvents)).unwrap();
    let adopted = models.adopt_existing(&catalogue, &root).unwrap();
    assert_eq!(adopted, [artifact.id.clone()], "all four files verify");
    models.ensure_active().unwrap();
    let (id, path) = models.active_model_file().unwrap();
    assert_eq!(id, artifact.id);
    assert!(path.is_dir(), "a folder model resolves to its folder");

    // What `AppProviders::resolve` does for a folder model: Hindi is refused, others go on.
    assert!(check_parakeet_language(Some("hi")).is_err());
    assert!(check_parakeet_language(Some("en")).is_ok());
    let provider: Arc<dyn SpeechProvider> = Arc::new(
        ParakeetProvider::new(ParakeetConfig {
            id: "whisper-local".into(),
            model_dir: path,
            threads: None,
            unload_after: Duration::from_secs(600),
        })
        .unwrap(),
    );

    let wav = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/fixtures/hello_en_3s.wav"
    );
    let audio = sayai_audio::MockAudioSource::from_wav(Path::new(wav)).unwrap();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let texts = Arc::new(Texts::default());
    let source: SourceFactory = Arc::new(move || {
        Box::new(audio.clone().realtime(true)) as Box<dyn sayai_audio::AudioSource>
    });
    let c = Coordinator::new(CoordinatorDeps {
        source,
        providers: Arc::new(FixedProvider(provider)),
        inserter: Arc::new(Mutex::new(MockInserter::default())),
        events: texts.clone(),
        runtime: rt.handle().clone(),
        policy: Arc::new(PolicyGate::new(true)),
        history: None,
        polisher: None,
        commander: None,
        control: None,
    });
    c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
    std::thread::sleep(Duration::from_millis(3_200));
    c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Released);
    let deadline = Instant::now() + Duration::from_secs(60);
    while c.status() != CaptureStatus::Completed {
        assert!(Instant::now() < deadline, "dictation did not finish");
        std::thread::sleep(Duration::from_millis(10));
    }
    let text = texts.0.lock().unwrap().join(" ").to_lowercase();
    let _ = std::fs::remove_dir_all(&root);
    assert!(text.contains("hello") && text.contains("test"), "{text}");
}
