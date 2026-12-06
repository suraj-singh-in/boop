//! App implementations of the coordinator's provider resolver and history sink.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use sayai_core::domain::CaptureMode;
use sayai_core::error::{ErrorAction, ErrorCode, SayAIError};
use sayai_core::settings::HistoryRetention;
use sayai_store::repo::{history, notes};
use sayai_stt::provider::HINGLISH;
use sayai_stt::{ProviderRegistry, SpeechProvider};
use tauri::{AppHandle, Manager, Runtime};

use super::coordinator::{
    ActiveProvider, Commander, FinishedSession, HistorySink, PolishFuture, Polisher,
    ProviderResolver,
};
use crate::model_manager::{ModelManager, WHISPER_PROVIDER_ID};
use crate::model_root::SettingsState;

/// Picks the provider in settings: local whisper with the active model, or a
/// configured online/loopback provider from the registry.
pub struct AppProviders<R: Runtime> {
    pub app: AppHandle<R>,
    pub registry: Arc<ProviderRegistry>,
    pub models: Arc<ModelManager>,
    /// Read for the cloud disclosure record.
    pub db: crate::app_db::Db,
    /// The loaded whisper provider and the model file it was built for; reused while
    /// the model and processor stay the same so it stays warm between dictations.
    whisper: Mutex<Option<WarmWhisper>>,
    /// The Parakeet provider and the model folder it was built for (same idea).
    parakeet: Mutex<Option<(PathBuf, Arc<dyn SpeechProvider>)>>,
}

/// Model file and processor choice the cached provider was built for, plus the provider.
type WarmWhisper = (
    PathBuf,
    sayai_core::settings::ComputeDevice,
    Arc<dyn SpeechProvider>,
);

impl<R: Runtime> AppProviders<R> {
    pub fn new(
        app: AppHandle<R>,
        registry: Arc<ProviderRegistry>,
        models: Arc<ModelManager>,
        db: crate::app_db::Db,
    ) -> Self {
        Self {
            app,
            registry,
            models,
            db,
            whisper: Mutex::new(None),
            parakeet: Mutex::new(None),
        }
    }

    /// Parakeet runs on the CPU from a model *folder*; Whisper from a single file.
    #[cfg(feature = "parakeet")]
    fn parakeet(&self, dir: PathBuf) -> Result<Arc<dyn SpeechProvider>, SayAIError> {
        use sayai_stt::parakeet::{ParakeetConfig, ParakeetProvider};
        let mut slot = self.parakeet.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((d, provider)) = slot.as_ref() {
            if *d == dir {
                return Ok(Arc::clone(provider));
            }
        }
        let settings = self.app.state::<SettingsState>().get();
        let provider: Arc<dyn SpeechProvider> = Arc::new(ParakeetProvider::new(ParakeetConfig {
            id: WHISPER_PROVIDER_ID.into(),
            model_dir: dir.clone(),
            threads: settings.whisper.threads,
            unload_after: std::time::Duration::from_secs(
                u64::from(settings.whisper.unload_after_idle_minutes) * 60,
            ),
        })?);
        *slot = Some((dir, Arc::clone(&provider)));
        Ok(provider)
    }

    /// A build without the Parakeet engine cannot run a Parakeet model. The plain dev
    /// build (no engines at all) uses the mock transcriber like it does for Whisper.
    #[cfg(not(feature = "parakeet"))]
    fn parakeet(&self, dir: PathBuf) -> Result<Arc<dyn SpeechProvider>, SayAIError> {
        let _ = (&self.parakeet, dir);
        if cfg!(feature = "whisper") {
            return Err(SayAIError::new(
                ErrorCode::ModelIncompatible,
                "This build of Boop cannot run Parakeet models. Choose a Whisper model.",
            )
            .with_action(ErrorAction::InstallModel));
        }
        Ok(Arc::new(sayai_stt::MockSttProvider::new(
            "This is a Boop test transcript.",
        )))
    }

    #[cfg(feature = "whisper")]
    fn local(&self, path: PathBuf) -> Result<Arc<dyn SpeechProvider>, SayAIError> {
        use sayai_stt::whisper_local::{Backend, WhisperConfig, WhisperLocalProvider};
        let mut slot = self.whisper.lock().unwrap_or_else(|p| p.into_inner());
        let settings = self.app.state::<SettingsState>().get();
        let device = settings.whisper.device;
        if let Some((p, d, provider)) = slot.as_ref() {
            if *p == path && *d == device {
                return Ok(Arc::clone(provider));
            }
        }
        let provider: Arc<dyn SpeechProvider> =
            Arc::new(WhisperLocalProvider::new(WhisperConfig {
                id: WHISPER_PROVIDER_ID.into(),
                model_path: path.clone(),
                backend: Backend::Auto,
                device,
                threads: settings.whisper.threads,
                unload_after: std::time::Duration::from_secs(
                    u64::from(settings.whisper.unload_after_idle_minutes) * 60,
                ),
            })?);
        *slot = Some((path, device, Arc::clone(&provider)));
        Ok(provider)
    }

    /// Builds without the `whisper` feature (the fast dev/test build) use the mock
    /// transcriber, which returns a fixed sentence. Release builds enable `whisper`.
    #[cfg(not(feature = "whisper"))]
    fn local(&self, path: PathBuf) -> Result<Arc<dyn SpeechProvider>, SayAIError> {
        let _ = (&self.whisper, path);
        Ok(Arc::new(sayai_stt::MockSttProvider::new(
            "This is a Boop test transcript.",
        )))
    }
}

impl<R: Runtime> AppProviders<R> {
    /// The local whisper provider for a model file (cached and reused while warm).
    pub fn local_provider(&self, path: PathBuf) -> Result<Arc<dyn SpeechProvider>, SayAIError> {
        if path.is_dir() {
            return self.parakeet(path);
        }
        self.local(path)
    }

    /// Loads the active local model ahead of time (≈3 s for base.en on first use) so
    /// the first dictation is as fast as later ones. Errors (no model yet) are ignored:
    /// the user sees them when they actually dictate.
    pub async fn warm_up(&self) {
        let Ok(active) = self.resolve() else { return };
        if active.provider.id() != WHISPER_PROVIDER_ID {
            return; // online providers have nothing to warm
        }
        let req = sayai_stt::TranscribeRequest {
            session_id: "warm-up".into(),
            audio: vec![0.0; 8_000],
            sample_rate_hz: 16_000,
            language: active.language,
            prompt: None,
            offset_ms: 0,
        };
        let _ = active
            .provider
            .transcribe(req, tokio_util::sync::CancellationToken::new())
            .await;
    }
}

impl<R: Runtime> ProviderResolver for AppProviders<R> {
    fn resolve(&self) -> Result<ActiveProvider, SayAIError> {
        let settings = self.app.state::<SettingsState>().get();
        let language = Some(settings.language.clone()).filter(|l| l != "auto");
        // T-105: kept recordings live next to the database, only when the user asked.
        let keep_audio_in = settings
            .retention
            .keep_audio
            .then(|| crate::audio_files::audio_dir(&self.app))
            .flatten();
        // T-114: the post-processing program, only when the user turned it on.
        let hook = settings
            .hook
            .enabled
            .then(|| settings.hook.path.clone().map(std::path::PathBuf::from))
            .flatten();
        if settings.active_speech_provider_id == WHISPER_PROVIDER_ID {
            let (artifact, path) = self.models.active_model_file()?;
            let active_no_prompt = self.models.model_takes_no_prompt(&artifact);
            let for_language = (language.as_deref() == Some(HINGLISH))
                .then(|| self.models.installed_model_for_language(HINGLISH))
                .flatten();
            let (artifact, path, prompt_allowed) = pick_model(
                language.as_deref(),
                (artifact, path, active_no_prompt),
                for_language,
            );
            if path.is_dir() {
                check_parakeet_language(language.as_deref())?;
            }
            return Ok(ActiveProvider {
                provider: self.local_provider(path)?,
                language,
                prompt_allowed,
                model_id: Some(artifact),
                text: settings.text.clone(),
                keep_audio_in,
                hook: hook.clone(),
            });
        }
        {
            let conn = self.db.lock().unwrap_or_else(|p| p.into_inner());
            check_disclosure(&conn, &settings.active_speech_provider_id)?;
        }
        Ok(ActiveProvider {
            provider: self.registry.get(&settings.active_speech_provider_id)?,
            language,
            prompt_allowed: true,
            model_id: None,
            text: settings.text.clone(),
            keep_audio_in,
            hook,
        })
    }
}

/// Which local model file a session uses, and whether it may send an initial prompt.
/// Hinglish prefers an installed model made for it (`for_language`); otherwise the active
/// model is used as today. `active` and `for_language` carry the catalogue `no_prompt` flag.
pub fn pick_model(
    language: Option<&str>,
    active: (String, PathBuf, bool),
    for_language: Option<(String, PathBuf, bool)>,
) -> (String, PathBuf, bool) {
    let (id, path, no_prompt) = match for_language {
        Some(m) if language == Some(HINGLISH) => m,
        _ => active,
    };
    (id, path, !no_prompt)
}

/// Parakeet has no Hindi: say so plainly instead of returning garbage text.
pub fn check_parakeet_language(language: Option<&str>) -> Result<(), SayAIError> {
    let hindi = language.is_some_and(|l| {
        let l = l.to_ascii_lowercase();
        l == "hinglish" || l == "hi" || l.starts_with("hi-")
    });
    if !hindi {
        return Ok(());
    }
    Err(SayAIError::new(
        ErrorCode::SettingsInvalid,
        "Parakeet doesn't understand Hindi. Choose a Whisper model for Hindi.",
    )
    .with_action(ErrorAction::InstallModel))
}

/// Refuses an online provider whose cloud disclosure was not accepted (SECURITY_PRIVACY §6).
pub fn check_disclosure(
    conn: &sayai_store::Connection,
    provider_id: &str,
) -> Result<(), SayAIError> {
    if crate::speech_providers::disclosure_accepted(conn, provider_id)? {
        return Ok(());
    }
    Err(SayAIError::new(
        ErrorCode::CloudDisclosureRequired,
        "Confirm what is sent to this online provider in Settings before using it.",
    )
    .with_action(ErrorAction::OpenSettings)
    .with_detail("providerId", provider_id))
}

/// Saves finished sessions to the database, honouring the retention setting.
/// Auto-polish for the app: the decision uses saved settings and the AI provider's
/// location and disclosure; the cleanup runs on that provider's cleanup model.
pub struct AppPolisher<R: Runtime> {
    pub app: AppHandle<R>,
    pub db: crate::app_db::Db,
    pub registry: Arc<sayai_ai::AiRegistry>,
    pub policy: Arc<crate::policy::PolicyGate>,
}

impl<R: Runtime> Polisher for AppPolisher<R> {
    fn decide(&self, mode: CaptureMode, text: &str) -> sayai_core::polish::PolishDecision {
        let settings = self.app.state::<SettingsState>().get();
        let row = settings.auto_polish.provider_id.as_deref().and_then(|id| {
            let conn = self.db.lock().unwrap_or_else(|p| p.into_inner());
            crate::ai_providers::ai_row(&conn, id).ok()
        });
        sayai_core::polish::decide(&sayai_core::polish::PolishInputs {
            settings: &settings,
            mode,
            provider_location: row.as_ref().map(crate::ai_providers::row_location),
            disclosure_accepted: row.as_ref().is_some_and(crate::ai_providers::row_disclosed),
            text,
        })
    }

    fn polish(&self, provider_id: &str, text: &str) -> PolishFuture {
        let prepared = {
            let conn = self.db.lock().unwrap_or_else(|p| p.into_inner());
            crate::ai_providers::prepare(&conn, &self.registry, &self.policy, provider_id, true)
        };
        let language =
            Some(self.app.state::<SettingsState>().get().language).filter(|l| l != "auto");
        let text = text.to_string();
        Box::pin(async move {
            let (provider, row) = prepared?;
            let req = sayai_ai::TextActionRequest {
                action: sayai_core::ai::TextAction::Cleanup,
                // Clean-up output is about as long as the input.
                max_output_tokens: u32::try_from(text.len() / 2 + 256)
                    .unwrap_or(4096)
                    .min(8192),
                text,
                instructions: None,
                language,
                model_id: crate::ai_providers::model_for(&row, sayai_core::ai::TextAction::Cleanup),
            };
            let (out, _) = sayai_ai::run_to_text(
                provider.as_ref(),
                req,
                tokio_util::sync::CancellationToken::new(),
            )
            .await?;
            Ok(out)
        })
    }
}

/// Command mode for the app: runs the spoken instruction on the selected text with the
/// user's chosen AI provider (Settings › AI), under the Local-only policy and the
/// online-provider disclosure.
pub struct AppCommander<R: Runtime> {
    pub app: AppHandle<R>,
    pub db: crate::app_db::Db,
    pub registry: Arc<sayai_ai::AiRegistry>,
    pub policy: Arc<crate::policy::PolicyGate>,
}

impl<R: Runtime> AppCommander<R> {
    /// The user's chosen AI provider, checked against Local-only and the disclosure.
    fn prepared(
        &self,
    ) -> Result<
        (
            Arc<dyn sayai_ai::AiProvider>,
            sayai_store::repo::providers::ProviderConfigRow,
        ),
        SayAIError,
    > {
        let settings = self.app.state::<SettingsState>().get();
        let provider_id = settings
            .active_ai_provider_id
            .clone()
            .or(settings.auto_polish.provider_id.clone());
        provider_id
            .ok_or_else(|| {
                SayAIError::new(
                    ErrorCode::AiProviderUnavailable,
                    "Command mode needs an AI model. Set one up in Settings › AI.",
                )
            })
            .and_then(|id| {
                let conn = self.db.lock().unwrap_or_else(|p| p.into_inner());
                crate::ai_providers::prepare(&conn, &self.registry, &self.policy, &id, true)
            })
    }
}

impl<R: Runtime> Commander for AppCommander<R> {
    fn to_action(&self, phrase: &str) -> PolishFuture {
        use sayai_core::ai::TextAction;
        let prepared = self.prepared();
        let text = phrase.to_string();
        Box::pin(async move {
            let (provider, row) = prepared?;
            let req = sayai_ai::TextActionRequest {
                action: TextAction::VoiceControl,
                max_output_tokens: 200,
                text,
                instructions: None,
                language: None,
                model_id: crate::ai_providers::model_for(&row, TextAction::VoiceControl),
            };
            let (out, _) = sayai_ai::run_to_text(
                provider.as_ref(),
                req,
                tokio_util::sync::CancellationToken::new(),
            )
            .await?;
            Ok(out)
        })
    }

    fn run(&self, instruction: &str, selection: &str) -> PolishFuture {
        use sayai_core::ai::TextAction;
        let prepared = self.prepared();
        let (instruction, text) = (instruction.to_string(), selection.to_string());
        Box::pin(async move {
            let (provider, row) = prepared?;
            let req = sayai_ai::TextActionRequest {
                action: TextAction::Command,
                // Room for a translation or an expanded version of the selection.
                max_output_tokens: u32::try_from(text.len() + 512).unwrap_or(4096).min(8192),
                text,
                instructions: Some(instruction),
                // The instruction decides the output language.
                language: None,
                model_id: crate::ai_providers::model_for(&row, TextAction::Command),
            };
            let (out, _) = sayai_ai::run_to_text(
                provider.as_ref(),
                req,
                tokio_util::sync::CancellationToken::new(),
            )
            .await?;
            Ok(out)
        })
    }
}

pub struct DbHistory<R: Runtime> {
    pub app: AppHandle<R>,
    pub db: crate::app_db::Db,
}

/// Event: open this note in the main window (payload: note id).
pub const OPEN_NOTE: &str = "open_note";

impl<R: Runtime> HistorySink for DbHistory<R> {
    fn save(&self, s: &FinishedSession<'_>) -> Result<(), SayAIError> {
        let settings = self.app.state::<SettingsState>().get();
        save_finished(&self.db, settings.retention.history, s)?;
        // A finished note opens in Boop (setting, on by default).
        if s.mode == CaptureMode::Note && settings.ui.open_note_when_done {
            let note_id: Option<String> = {
                let conn = self.db.lock().unwrap_or_else(|p| p.into_inner());
                conn.query_row("SELECT id FROM notes WHERE session_id = ?1", [s.id], |r| {
                    r.get(0)
                })
                .ok()
            };
            if let Some(id) = note_id {
                crate::show_main(&self.app);
                let _ = tauri::Emitter::emit(&self.app, OPEN_NOTE, id);
            }
        }
        Ok(())
    }
}

/// Testable core of [`DbHistory`]. Dictation with retention `none` is not kept
/// (DATA_MODEL); notes are always kept and also become a note the user can edit.
pub fn save_finished(
    db: &crate::app_db::Db,
    retention: HistoryRetention,
    s: &FinishedSession<'_>,
) -> Result<(), SayAIError> {
    if s.mode == CaptureMode::Dictation && retention == HistoryRetention::None {
        return Ok(());
    }
    let mut conn = db.lock().unwrap_or_else(|p| p.into_inner());
    let session = history::NewSession {
        id: s.id.to_string(),
        mode: s.mode,
        provider_id: s.active.provider.id().to_string(),
        processing_location: s.active.provider.location(),
        started_at: Some(s.started_at.to_string()),
        ended_at: None,
        duration_ms: Some(s.duration_ms),
        model_id: s.active.model_id.clone(),
        language: s.active.language.clone(),
        input_device_name: None,
        insertion_outcome: s.insertion.and_then(|o| {
            serde_json::to_value(o)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
        }),
        target_app: None,
    };
    history::save_completed(&mut conn, &session, s.doc)?;
    if s.mode == CaptureMode::Note {
        // Same default title as a note started from the tray or the notes hotkey.
        let title = format!("Note {}", s.started_at.get(..10).unwrap_or(s.started_at));
        if let Some(note_id) = s.note_id {
            if notes::attach_recording(&conn, note_id, s.id, &s.doc.id)? {
                // A note created in the app starts "Untitled note" and empty: give it
                // the date title and the transcript, keeping anything the user typed.
                notes::fill_blank(
                    &conn,
                    note_id,
                    crate::notes_commands::UNTITLED,
                    &title,
                    &s.doc.normalized_text,
                )?;
                return Ok(());
            }
            // The note was deleted while recording: keep the recording as a new note.
        }
        notes::create(
            &conn,
            &uuid::Uuid::new_v4().to_string(),
            Some(s.id),
            &title,
            &s.doc.normalized_text,
            Some(&s.doc.id),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod wiring_tests {
    use super::*;
    use sayai_core::domain::{ProcessingLocation, TranscriptDocument};
    use sayai_stt::MockSttProvider;

    fn db() -> crate::app_db::Db {
        let mut c = sayai_store::db::open_in_memory().unwrap();
        sayai_store::migrate::migrate(&mut c, sayai_store::migrate::MIGRATIONS).unwrap();
        Arc::new(Mutex::new(c))
    }

    fn doc(session: &str) -> TranscriptDocument {
        TranscriptDocument {
            id: format!("t-{session}"),
            session_id: session.into(),
            raw_text: "hello there".into(),
            normalized_text: "Hello there".into(),
            polished_text: None,
            edited_text: None,
            language: None,
            segments: vec![],
            provider_id: "mock-stt".into(),
            model_id: None,
            processing_location: ProcessingLocation::Local,
            created_at: "2026-12-04T10:00:00Z".into(),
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
            started_at: "2026-12-04T10:00:00Z",
            duration_ms: 1500,
            doc: d,
            insertion: Some(sayai_core::domain::InsertOutcome::Pasted),
            note_id: None,
        }
    }

    fn active() -> ActiveProvider {
        ActiveProvider {
            provider: Arc::new(MockSttProvider::new("x")),
            language: Some("en".into()),
            prompt_allowed: true,
            model_id: Some("whisper-base-en".into()),
            text: Default::default(),
            keep_audio_in: None,
            hook: None,
        }
    }

    #[test]
    fn parakeet_refuses_hindi_and_hinglish_only() {
        for l in ["hi", "hinglish", "HI", "hi-IN"] {
            let e = check_parakeet_language(Some(l)).unwrap_err();
            assert_eq!(e.code, ErrorCode::SettingsInvalid, "{l}");
            assert!(e.message.contains("Hindi") && e.message.contains("Whisper"));
            assert_eq!(e.action, Some(ErrorAction::InstallModel));
        }
        for l in [None, Some("en"), Some("de"), Some("hr")] {
            assert!(check_parakeet_language(l).is_ok(), "{l:?}");
        }
    }

    #[test]
    fn disclosure_check_refuses_cloud_until_accepted() {
        use crate::speech_providers::{accept_disclosure, save, SpeechProviderInput};
        use sayai_platform::secrets::MemoryStore;
        let db = db();
        let conn = db.lock().unwrap();
        let (store, registry) = (MemoryStore::default(), ProviderRegistry::new());
        let input = |url: &str| SpeechProviderInput {
            id: Some("p1".into()),
            preset: "custom".into(),
            display_name: "P1".into(),
            base_url: Some(url.into()),
            model: "m".into(),
            response_format: None,
            timeout_ms: None,
            api_key: None,
        };
        save(
            &conn,
            &store,
            &registry,
            "x",
            input("https://api.example.com/v1"),
        )
        .unwrap();
        let err = check_disclosure(&conn, "p1").unwrap_err();
        assert_eq!(err.code, ErrorCode::CloudDisclosureRequired);
        assert_eq!(err.action, Some(ErrorAction::OpenSettings));
        assert_eq!(err.details["providerId"], "p1");
        accept_disclosure(&conn, "p1").unwrap();
        assert!(check_disclosure(&conn, "p1").is_ok());
        assert!(check_disclosure(&conn, WHISPER_PROVIDER_ID).is_ok());
        save(
            &conn,
            &store,
            &registry,
            "x",
            input("http://127.0.0.1:9/v1"),
        )
        .unwrap();
        assert!(check_disclosure(&conn, "p1").is_ok(), "loopback needs none");
    }

    #[test]
    fn dictation_is_saved_unless_retention_is_none() {
        let db = db();
        let a = active();
        let d1 = doc("s1");
        save_finished(
            &db,
            HistoryRetention::Forever,
            &finished("s1", CaptureMode::Dictation, &a, &d1),
        )
        .unwrap();
        let d2 = doc("s2");
        save_finished(
            &db,
            HistoryRetention::None,
            &finished("s2", CaptureMode::Dictation, &a, &d2),
        )
        .unwrap();
        let conn = db.lock().unwrap();
        assert_eq!(history::count(&conn).unwrap(), 1);
        assert!(history::get(&conn, "t-s1").unwrap().is_some());
        assert!(history::get(&conn, "t-s2").unwrap().is_none());
    }

    #[test]
    fn notes_are_kept_even_with_retention_none_and_become_a_note() {
        let db = db();
        let a = active();
        let d = doc("n1");
        save_finished(
            &db,
            HistoryRetention::None,
            &finished("n1", CaptureMode::Note, &a, &d),
        )
        .unwrap();
        let conn = db.lock().unwrap();
        let list = notes::list(&conn, 10, 0).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "Note 2026-12-04");
        assert_eq!(list[0].body_markdown, "Hello there");
        assert_eq!(list[0].transcript_id.as_deref(), Some("t-n1"));
    }

    #[test]
    fn a_recording_from_an_open_note_attaches_to_it_and_keeps_its_body() {
        let db = db();
        notes::create(
            &db.lock().unwrap(),
            "n-open",
            None,
            "Standup",
            "typed notes",
            None,
        )
        .unwrap();
        let a = active();
        let d = doc("r1");
        let mut f = finished("r1", CaptureMode::Note, &a, &d);
        f.note_id = Some("n-open");
        save_finished(&db, HistoryRetention::Days30, &f).unwrap();
        let conn = db.lock().unwrap();
        let list = notes::list(&conn, 10, 0).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].body_markdown, "typed notes");
        assert_eq!(list[0].session_id.as_deref(), Some("r1"));
        assert_eq!(list[0].transcript_id.as_deref(), Some("t-r1"));
    }

    #[test]
    fn a_recording_into_a_new_untitled_note_fills_title_and_body() {
        // "New note" in the app creates "Untitled note" with no text, then records into it.
        let db = db();
        notes::create(
            &db.lock().unwrap(),
            "n-new",
            None,
            crate::notes_commands::UNTITLED,
            "",
            None,
        )
        .unwrap();
        let a = active();
        let d = doc("r3");
        let mut f = finished("r3", CaptureMode::Note, &a, &d);
        f.note_id = Some("n-new");
        save_finished(&db, HistoryRetention::Days30, &f).unwrap();
        let conn = db.lock().unwrap();
        let list = notes::list(&conn, 10, 0).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(
            list[0].title, "Note 2026-12-04",
            "same title as a tray note"
        );
        assert_eq!(
            list[0].body_markdown, d.normalized_text,
            "the list preview has text"
        );
    }

    #[test]
    fn a_recording_for_a_deleted_note_becomes_a_new_note() {
        let db = db();
        let a = active();
        let d = doc("r2");
        let mut f = finished("r2", CaptureMode::Note, &a, &d);
        f.note_id = Some("gone");
        save_finished(&db, HistoryRetention::Days30, &f).unwrap();
        let conn = db.lock().unwrap();
        let list = notes::list(&conn, 10, 0).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].transcript_id.as_deref(), Some("t-r2"));
    }
}

#[cfg(test)]
mod pick_model_tests {
    use super::*;

    fn active() -> (String, PathBuf, bool) {
        ("whisper-base".into(), PathBuf::from("/m/base.bin"), false)
    }

    fn swift() -> Option<(String, PathBuf, bool)> {
        Some(("swift".into(), PathBuf::from("/m/swift.bin"), true))
    }

    #[test]
    fn hinglish_with_the_model_installed_uses_it_without_a_prompt() {
        let (id, path, prompt_allowed) = pick_model(Some("hinglish"), active(), swift());
        assert_eq!(id, "swift");
        assert_eq!(path, PathBuf::from("/m/swift.bin"));
        assert!(!prompt_allowed);
    }

    #[test]
    fn hinglish_without_the_model_keeps_the_active_model_and_prompts() {
        let (id, path, prompt_allowed) = pick_model(Some("hinglish"), active(), None);
        assert_eq!(
            (id.as_str(), path),
            ("whisper-base", PathBuf::from("/m/base.bin"))
        );
        assert!(prompt_allowed);
    }

    #[test]
    fn other_languages_ignore_the_hinglish_model() {
        for lang in [Some("en"), Some("hi"), None] {
            let (id, _, prompt_allowed) = pick_model(lang, active(), swift());
            assert_eq!(id, "whisper-base", "{lang:?}");
            assert!(prompt_allowed);
        }
    }

    #[test]
    fn an_active_no_prompt_model_never_gets_a_prompt() {
        let mut a = active();
        a.2 = true;
        let (id, _, prompt_allowed) = pick_model(Some("en"), a, None);
        assert_eq!(id, "whisper-base");
        assert!(!prompt_allowed);
    }
}
