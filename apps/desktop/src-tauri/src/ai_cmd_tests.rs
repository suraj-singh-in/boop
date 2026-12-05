//! Tests for the AI provider settings and actions (T-084). Run with
//! `cargo test -p sayai-desktop ai_cmd`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use sayai_ai::{AiRegistry, MockAiProvider, TextActionRequest};
use sayai_core::ai::TextAction;
use sayai_core::domain::ProcessingLocation;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::events::{AiCompleted, AiDelta, AiFailed};
use sayai_core::settings::AppSettings;
use sayai_platform::secrets::{MemoryStore, SecretStore};
use sayai_store::repo::providers;
use sayai_store::Connection;
use tokio_util::sync::CancellationToken;

use crate::ai_actions::{
    self, execute, results_for, save_result, validate, ActionSink, Outcome, RunTextActionArgs,
};
use crate::ai_providers::{self, AiProviderInput, KIND_ANTHROPIC, KIND_CHAT, OLLAMA_ID};
use crate::model_root::SettingsState;
use crate::policy::PolicyGate;

const KEY: &str = "sk-ant-api03-SECRETSECRETSECRETSECRET";

fn conn() -> Connection {
    let mut c = sayai_store::db::open_in_memory().unwrap();
    sayai_store::migrate::migrate(&mut c, sayai_store::migrate::MIGRATIONS).unwrap();
    c
}

fn claude(key: Option<&str>) -> AiProviderInput {
    AiProviderInput {
        id: None,
        kind: KIND_ANTHROPIC.into(),
        display_name: "Claude".into(),
        base_url: None,
        cleanup_model: String::new(),
        general_model: String::new(),
        api_key: key.map(Into::into),
    }
}

#[derive(Default)]
struct Recorder {
    deltas: Mutex<Vec<String>>,
    done: Mutex<Vec<AiCompleted>>,
    failed: Mutex<Vec<AiFailed>>,
}

impl ActionSink for Recorder {
    fn delta(&self, ev: AiDelta) {
        self.deltas.lock().unwrap().push(ev.text);
    }
    fn completed(&self, ev: AiCompleted) {
        self.done.lock().unwrap().push(ev);
    }
    fn failed(&self, ev: AiFailed) {
        self.failed.lock().unwrap().push(ev);
    }
}

fn request(text: &str) -> TextActionRequest {
    TextActionRequest {
        action: TextAction::Summarize,
        text: text.into(),
        instructions: None,
        language: None,
        model_id: "mock-1".into(),
        max_output_tokens: 256,
    }
}

fn args(source: Option<(&str, &str)>) -> RunTextActionArgs {
    RunTextActionArgs {
        provider_id: None,
        action: TextAction::Summarize,
        text: "we agreed to ship on friday".into(),
        instructions: None,
        model_id: None,
        source_type: source.map(|s| s.0.to_string()),
        source_id: source.map(|s| s.1.to_string()),
    }
}

#[test]
fn ai_cmd_ollama_is_built_in_local_and_needs_no_key_or_disclosure() {
    let c = conn();
    let store = MemoryStore::default();
    let list = ai_providers::list(&c, &store, None).unwrap();
    assert_eq!(list.len(), 1);
    let o = &list[0];
    assert_eq!(o.id, OLLAMA_ID);
    assert_eq!(o.location, "local");
    assert!(o.disclosure_accepted);
    assert_eq!(o.cleanup_model, "gemma4:12b");
    let reg = AiRegistry::new();
    assert_eq!(ai_providers::load_registry(&c, &store, &reg).unwrap(), 1);
    assert!(reg.get(OLLAMA_ID).is_ok());
}

#[test]
fn ai_cmd_claude_key_goes_to_the_vault_only() {
    let c = conn();
    let store = MemoryStore::default();
    let reg = AiRegistry::new();
    let info = ai_providers::save(&c, &store, &reg, None, claude(Some(KEY))).unwrap();
    assert_eq!(info.id, "claude");
    assert_eq!(info.location, "cloud");
    assert!(info.has_key && !info.disclosure_accepted);
    assert_eq!(info.cleanup_model, "claude-haiku-5-5");
    assert_eq!(info.general_model, "claude-sonnet-5-5");
    assert!(!format!("{info:?}").contains("SECRETSECRET"));
    let row = providers::get(&c, "claude").unwrap().unwrap();
    assert!(!row.config_json.to_string().contains("SECRETSECRET"));
    assert_eq!(store.get("ai/claude").unwrap().as_deref(), Some(KEY));
    assert!(reg.get("claude").is_ok());
    // Editing without a key keeps the stored one.
    let mut edit = claude(None);
    edit.id = Some("claude".into());
    edit.general_model = "claude-opus-5-5".into();
    let again = ai_providers::save(&c, &store, &reg, None, edit).unwrap();
    assert!(again.has_key);
    assert_eq!(again.general_model, "claude-opus-5-5");
}

#[test]
fn ai_cmd_claude_needs_a_key_and_chat_needs_models() {
    let c = conn();
    let store = MemoryStore::default();
    let reg = AiRegistry::new();
    let err = ai_providers::save(&c, &store, &reg, None, claude(None)).unwrap_err();
    assert_eq!(err.code, ErrorCode::CloudProviderAuthFailed);
    let chat = AiProviderInput {
        id: Some(OLLAMA_ID.into()),
        kind: KIND_CHAT.into(),
        display_name: "Ollama".into(),
        base_url: None,
        cleanup_model: "".into(),
        general_model: "gpt-oss:20b".into(),
        api_key: None,
    };
    assert_eq!(
        ai_providers::save(&c, &store, &reg, None, chat.clone())
            .unwrap_err()
            .code,
        ErrorCode::SettingsInvalid
    );
    let mut ok = chat;
    ok.cleanup_model = "llama3.2:3b".into();
    let saved = ai_providers::save(&c, &store, &reg, None, ok).unwrap();
    assert_eq!(saved.cleanup_model, "llama3.2:3b");
    assert_eq!(
        ai_providers::list(&c, &store, None).unwrap().len(),
        1,
        "edits the built-in"
    );
}

#[test]
fn ai_cmd_plain_http_to_the_internet_is_refused() {
    let c = conn();
    let input = AiProviderInput {
        id: None,
        kind: KIND_CHAT.into(),
        display_name: "Box".into(),
        base_url: Some("http://example.com/v1".into()),
        cleanup_model: "a".into(),
        general_model: "b".into(),
        api_key: None,
    };
    let err = ai_providers::save(&c, &MemoryStore::default(), &AiRegistry::new(), None, input)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::SettingsInvalid);
}

#[test]
fn ai_cmd_local_only_blocks_cloud_and_disclosure_is_required() {
    let c = conn();
    let store = MemoryStore::default();
    let reg = AiRegistry::new();
    ai_providers::save(&c, &store, &reg, None, claude(Some(KEY))).unwrap();
    let blocked = ai_providers::prepare(&c, &reg, &PolicyGate::new(true), "claude", true)
        .err()
        .unwrap();
    assert_eq!(blocked.code, ErrorCode::LocalOnlyPolicyBlocked);
    // Ollama stays allowed in Local-only.
    ai_providers::load_registry(&c, &store, &reg).unwrap();
    assert!(ai_providers::prepare(&c, &reg, &PolicyGate::new(true), OLLAMA_ID, true).is_ok());
    let open = PolicyGate::new(false);
    let undisclosed = ai_providers::prepare(&c, &reg, &open, "claude", true)
        .err()
        .unwrap();
    assert_eq!(undisclosed.code, ErrorCode::CloudDisclosureRequired);
    assert!(
        ai_providers::prepare(&c, &reg, &open, "claude", false).is_ok(),
        "Test is allowed"
    );
    ai_providers::accept_disclosure(&c, "claude").unwrap();
    assert!(ai_providers::prepare(&c, &reg, &open, "claude", true).is_ok());
}

#[test]
fn ai_cmd_select_and_delete_rules() {
    let c = conn();
    let store = MemoryStore::default();
    let reg = AiRegistry::new();
    let settings = SettingsState::new(AppSettings::defaults("C:\\m", "en"), None);
    ai_providers::save(&c, &store, &reg, None, claude(Some(KEY))).unwrap();
    ai_providers::select(&c, &settings, "claude").unwrap();
    assert_eq!(
        settings.get().active_ai_provider_id.as_deref(),
        Some("claude")
    );
    assert!(ai_providers::select(&c, &settings, "nope").is_err());
    let active = settings.get().active_ai_provider_id;
    assert!(ai_providers::delete(&c, &store, &reg, active.as_deref(), "claude").is_err());
    assert!(ai_providers::delete(&c, &store, &reg, None, OLLAMA_ID).is_err());
    ai_providers::delete(&c, &store, &reg, None, "claude").unwrap();
    assert!(store.get("ai/claude").unwrap().is_none(), "key removed");
    assert!(reg.get("claude").is_err());
}

#[test]
fn ai_cmd_validate_arguments() {
    assert!(validate(&args(None)).is_ok());
    assert!(validate(&args(Some(("note", "n1")))).is_ok());
    let mut empty = args(None);
    empty.text = "  ".into();
    assert!(validate(&empty).is_err());
    assert!(validate(&args(Some(("song", "x")))).is_err());
    let mut half = args(None);
    half.source_type = Some("note".into());
    assert!(validate(&half).is_err());
    let mut rewrite = args(None);
    rewrite.action = TextAction::Rewrite;
    assert!(validate(&rewrite).is_err(), "rewrite needs instructions");
    rewrite.instructions = Some("more formal".into());
    assert!(validate(&rewrite).is_ok());
    let mut big = args(None);
    big.text = "x".repeat(ai_actions::MAX_ACTION_CHARS + 1);
    assert!(validate(&big).is_err());
}

#[tokio::test]
async fn ai_cmd_execute_streams_deltas_and_returns_the_text() {
    let p = MockAiProvider::new("Ship on Friday.");
    let rec = Recorder::default();
    let out = execute(&p, "r1", request("x"), &rec, CancellationToken::new())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(out.text, "Ship on Friday.");
    assert_eq!(rec.deltas.lock().unwrap().concat(), "Ship on Friday.");
}

#[tokio::test]
async fn ai_cmd_execute_reports_errors_and_stays_quiet_when_cancelled() {
    let failing =
        MockAiProvider::failing(SayAIError::new(ErrorCode::AiProviderUnavailable, "down"));
    let err = execute(
        &failing,
        "r",
        request("x"),
        &Recorder::default(),
        CancellationToken::new(),
    )
    .await
    .err()
    .unwrap();
    assert_eq!(err.code, ErrorCode::AiProviderUnavailable);

    let slow = MockAiProvider::new("a b c d e f").with_delay(Duration::from_millis(40));
    let cancel = CancellationToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        c2.cancel();
    });
    let out = execute(&slow, "r", request("x"), &Recorder::default(), cancel)
        .await
        .unwrap();
    assert!(out.is_none(), "a cancelled action has no result");
}

#[test]
fn ai_cmd_results_are_saved_for_their_source_and_listed() {
    let c = conn();
    let outcome = Outcome {
        text: "- Ship on Friday".into(),
        usage: Some(sayai_core::ai::TokenUsage {
            input_tokens: 9,
            output_tokens: 4,
        }),
    };
    assert_eq!(
        save_result(
            &c,
            &args(None),
            "ollama",
            "gpt-oss:20b",
            ProcessingLocation::Local,
            &outcome
        )
        .unwrap(),
        None,
        "nothing saved without a source"
    );
    let id = save_result(
        &c,
        &args(Some(("note", "n1"))),
        "ollama",
        "gpt-oss:20b",
        ProcessingLocation::Local,
        &outcome,
    )
    .unwrap()
    .unwrap();
    let list = results_for(&c, "note", "n1").unwrap();
    assert_eq!(list.len(), 1);
    let r = &list[0];
    assert_eq!(r.id, id);
    assert_eq!(r.action, TextAction::Summarize);
    assert_eq!(r.prompt_template, "summarize@1");
    assert_eq!(r.output_text, "- Ship on Friday");
    assert_eq!((r.input_tokens, r.output_tokens), (Some(9), Some(4)));
    assert_eq!(r.processing_location, ProcessingLocation::Local);
    assert!(results_for(&c, "note", "other").unwrap().is_empty());
}

#[test]
fn ai_cmd_running_actions_cancel_by_id() {
    let running = Arc::new(ai_actions::RunningActions::default());
    assert!(!running.cancel("unknown"));
}

/// Regression: choosing a provider with settings saved to the same database must not
/// deadlock ("Use" in the Ollama card hung forever: the database lock was still held
/// while saving settings, which takes it again).
#[test]
fn ai_cmd_select_with_database_backed_settings_does_not_deadlock() {
    let mut c = sayai_store::db::open_in_memory().unwrap();
    sayai_store::migrate::migrate(&mut c, sayai_store::migrate::MIGRATIONS).unwrap();
    let db = std::sync::Arc::new(std::sync::Mutex::new(c));
    let settings = SettingsState::new(AppSettings::defaults(r"C:\m", "en"), Some(db.clone()));
    let (tx, rx) = std::sync::mpsc::channel();
    let worker_db = db.clone();
    std::thread::spawn(move || {
        let ai = ai_providers::select_in(&worker_db, &settings, OLLAMA_ID);
        let speech = crate::speech_providers::select_in(
            &worker_db,
            &settings,
            crate::model_manager::WHISPER_PROVIDER_ID,
        );
        let _ = tx.send((
            ai.is_ok(),
            speech.is_ok(),
            settings.get().active_ai_provider_id,
        ));
    });
    let (ai_ok, speech_ok, active) = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("selecting a provider deadlocked");
    assert!(ai_ok && speech_ok);
    assert_eq!(active.as_deref(), Some(OLLAMA_ID));
    // Saved for the next start too.
    let saved = sayai_store::repo::settings::load(&db.lock().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(saved.active_ai_provider_id.as_deref(), Some(OLLAMA_ID));
}
