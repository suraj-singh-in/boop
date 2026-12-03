//! Speech provider commands (T-055, API_CONTRACTS §2.2): list, save, delete, test and
//! select OpenAI-compatible providers. API keys live only in the credential vault;
//! saved rows carry a `secret_ref`, and nothing returned to the UI contains a key.

use std::fmt;
use std::sync::Arc;

use sayai_core::domain::ProcessingLocation;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::secrets::validate_secret_ref;
use sayai_platform::secrets::{self as vault, SecretStore};
use sayai_store::repo::providers::{self, ProviderConfigRow};
use sayai_store::Connection;
use sayai_stt::openai_compat::{
    OpenAiCompatConfig, OpenAiCompatProvider, ResponseFormat, DEFAULT_TIMEOUT_MS, PRESETS,
};
use sayai_stt::{ProviderRegistry, SpeechProvider, TranscribeRequest};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;
use tokio_util::sync::CancellationToken;

use crate::app_db::Db;
use crate::model_manager::WHISPER_PROVIDER_ID;
use crate::model_root::SettingsState;
use crate::policy::{NetworkOp, PolicyGate};
use crate::settings_commands::Secrets;

const KIND_OPENAI: &str = "openai_compatible";
const KIND_WHISPER: &str = "whisper_local";
const MIN_TIMEOUT_MS: u64 = 100;
const MAX_TIMEOUT_MS: u64 = 600_000;
/// Connection test audio: 2 s of silence at 16 kHz.
const TEST_SAMPLES: usize = 32_000;

/// What the UI sends when saving a provider. `api_key` is write-only.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechProviderInput {
    pub id: Option<String>,
    /// `openai`, `groq` or `custom`.
    pub preset: String,
    pub display_name: String,
    pub base_url: Option<String>,
    pub model: String,
    /// `verbose_json` or `json`.
    pub response_format: Option<String>,
    pub timeout_ms: Option<u64>,
    /// `None` or empty keeps the stored key.
    pub api_key: Option<String>,
}

impl fmt::Debug for SpeechProviderInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpeechProviderInput")
            .field("id", &self.id)
            .field("preset", &self.preset)
            .field("display_name", &self.display_name)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .finish_non_exhaustive()
    }
}

/// What the UI gets back. Never the key.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechProviderInfo {
    pub id: String,
    pub kind: String,
    pub display_name: String,
    pub preset: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    /// `local` or `cloud`.
    pub location: String,
    pub has_key: bool,
    pub key_mask: Option<String>,
    pub is_active: bool,
    /// True when no disclosure is needed (local) or the user accepted it (SECURITY_PRIVACY §6).
    pub disclosure_accepted: bool,
}

fn invalid(msg: &str) -> SayAIError {
    SayAIError::new(ErrorCode::SettingsInvalid, msg)
}

fn internal(e: impl fmt::Display) -> SayAIError {
    SayAIError::new(ErrorCode::Internal, e.to_string())
}

fn secret_ref_for(id: &str) -> String {
    format!("provider/{id}")
}

fn format_name(f: ResponseFormat) -> &'static str {
    match f {
        ResponseFormat::VerboseJson => "verbose_json",
        ResponseFormat::Json => "json",
    }
}

fn parse_format(s: &str) -> Result<ResponseFormat, SayAIError> {
    match s {
        "verbose_json" => Ok(ResponseFormat::VerboseJson),
        "json" => Ok(ResponseFormat::Json),
        _ => Err(invalid("response format must be verbose_json or json")),
    }
}

fn location_name(l: ProcessingLocation) -> &'static str {
    match l {
        ProcessingLocation::Local => "local",
        ProcessingLocation::Cloud => "cloud",
    }
}

fn str_field(config: &Value, key: &str) -> Option<String> {
    config.get(key).and_then(Value::as_str).map(str::to_string)
}

/// Builds the provider described by a saved row.
fn provider_from_row(
    row: &ProviderConfigRow,
    api_key: Option<String>,
) -> Result<OpenAiCompatProvider, SayAIError> {
    let c = &row.config_json;
    let base_url = str_field(c, "baseUrl").ok_or_else(|| invalid("provider has no base URL"))?;
    let model = str_field(c, "model").ok_or_else(|| invalid("provider has no model"))?;
    let response_format = match str_field(c, "responseFormat") {
        Some(f) => parse_format(&f)?,
        None => ResponseFormat::VerboseJson,
    };
    let timeout_ms = c
        .get("timeoutMs")
        .and_then(Value::as_u64)
        .unwrap_or(DEFAULT_TIMEOUT_MS);
    OpenAiCompatProvider::new(
        OpenAiCompatConfig {
            id: row.id.clone(),
            display_name: row.display_name.clone(),
            base_url,
            model,
            response_format,
            timeout_ms,
        },
        api_key,
    )
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 24 {
            break;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "stt".to_string()
    } else {
        out
    }
}

fn generate_id(display_name: &str) -> String {
    let suffix: String = uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(6)
        .collect();
    format!("{}-{suffix}", slug(display_name))
}

fn local_info(display_name: &str, is_active: bool) -> SpeechProviderInfo {
    SpeechProviderInfo {
        id: WHISPER_PROVIDER_ID.into(),
        kind: KIND_WHISPER.into(),
        display_name: display_name.into(),
        preset: None,
        base_url: None,
        model: None,
        location: "local".into(),
        has_key: false,
        key_mask: None,
        is_active,
        disclosure_accepted: true,
    }
}

const DISCLOSURE_KEY: &str = "disclosureAcceptedAt";

fn normalized_url(u: &str) -> &str {
    u.trim().trim_end_matches('/')
}

/// Local (loopback) providers never need a disclosure; online ones need the stored stamp.
fn row_disclosed(row: &ProviderConfigRow) -> bool {
    let local =
        provider_from_row(row, None).is_ok_and(|p| p.location() == ProcessingLocation::Local);
    local || str_field(&row.config_json, DISCLOSURE_KEY).is_some()
}

/// Whether `provider_id` may be used: the built-in local provider and loopback
/// endpoints always; online providers only after `accept_disclosure`. A provider that
/// has no saved row (nothing to disclose) counts as accepted.
pub fn disclosure_accepted(conn: &Connection, provider_id: &str) -> Result<bool, SayAIError> {
    if provider_id == WHISPER_PROVIDER_ID {
        return Ok(true);
    }
    Ok(providers::get(conn, provider_id)?
        .filter(|r| r.provider_type == "speech" && r.kind == KIND_OPENAI)
        .is_none_or(|r| row_disclosed(&r)))
}

/// Records that the user confirmed the cloud disclosure (D1) for this provider.
pub fn accept_disclosure(conn: &Connection, provider_id: &str) -> Result<(), SayAIError> {
    let mut row = providers::get(conn, provider_id)?
        .filter(|r| r.provider_type == "speech" && r.kind == KIND_OPENAI)
        .ok_or_else(|| invalid("that speech provider is not set up"))?;
    let stamp: String = conn
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
            r.get(0)
        })
        .map_err(internal)?;
    match row.config_json.as_object_mut() {
        Some(o) => o.insert(DISCLOSURE_KEY.into(), Value::String(stamp)),
        None => return Err(invalid("provider settings are malformed")),
    };
    providers::update(conn, &row)
}

fn info_for_row(
    row: &ProviderConfigRow,
    store: &dyn SecretStore,
    active_id: &str,
) -> Result<SpeechProviderInfo, SayAIError> {
    let (has_key, key_mask) = match &row.secret_ref {
        Some(r) => {
            let st = vault::secret_status(store, r)?;
            (st.exists, st.mask)
        }
        None => (false, None),
    };
    let location = provider_from_row(row, None)
        .map(|p| p.location())
        .unwrap_or(ProcessingLocation::Cloud);
    Ok(SpeechProviderInfo {
        id: row.id.clone(),
        kind: row.kind.clone(),
        display_name: row.display_name.clone(),
        preset: str_field(&row.config_json, "preset"),
        base_url: str_field(&row.config_json, "baseUrl"),
        model: str_field(&row.config_json, "model"),
        location: location_name(location).into(),
        has_key,
        key_mask,
        is_active: row.id == active_id,
        disclosure_accepted: row_disclosed(row),
    })
}

/// Every speech provider: the built-in local one first, then saved online ones.
pub fn list(
    conn: &Connection,
    store: &dyn SecretStore,
    active_id: &str,
) -> Result<Vec<SpeechProviderInfo>, SayAIError> {
    let rows: Vec<_> = providers::list(conn)?
        .into_iter()
        .filter(|r| r.provider_type == "speech")
        .collect();
    let local_name = rows
        .iter()
        .find(|r| r.id == WHISPER_PROVIDER_ID)
        .map_or("On this computer (Whisper)", |r| r.display_name.as_str());
    let mut out = vec![local_info(local_name, active_id == WHISPER_PROVIDER_ID)];
    for r in rows.iter().filter(|r| r.kind == KIND_OPENAI) {
        out.push(info_for_row(r, store, active_id)?);
    }
    Ok(out)
}

/// Validates, stores the key (if given), saves the row without it, and (re)registers.
pub fn save(
    conn: &Connection,
    store: &dyn SecretStore,
    registry: &ProviderRegistry,
    active_id: &str,
    input: SpeechProviderInput,
) -> Result<SpeechProviderInfo, SayAIError> {
    let id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => id.to_string(),
        None => generate_id(&input.display_name),
    };
    if id == WHISPER_PROVIDER_ID {
        return Err(invalid("the built-in provider can't be edited here"));
    }
    let secret_ref = secret_ref_for(&id);
    validate_secret_ref(&secret_ref)?;
    let existing = providers::get(conn, &id)?;
    if let Some(e) = &existing {
        if e.provider_type != "speech" || e.kind != KIND_OPENAI {
            return Err(invalid("that id belongs to a different provider"));
        }
    }
    let display_name = input.display_name.trim();
    if display_name.is_empty() {
        return Err(invalid("give the provider a name"));
    }
    let preset = PRESETS.iter().find(|p| p.id == input.preset);
    if preset.is_none() && input.preset != "custom" {
        return Err(invalid("preset must be openai, groq or custom"));
    }
    let base_url = match (input.base_url.as_deref().map(str::trim), preset) {
        (Some(u), _) if !u.is_empty() => u.to_string(),
        (_, Some(p)) => p.base_url.to_string(),
        _ => return Err(invalid("a custom provider needs a base URL")),
    };
    let model = match (input.model.trim(), preset) {
        (m, _) if !m.is_empty() => m.to_string(),
        (_, Some(p)) => p.default_model.to_string(),
        _ => return Err(invalid("a custom provider needs a model")),
    };
    let response_format = match input.response_format.as_deref() {
        Some(f) => parse_format(f)?,
        None => preset.map_or(ResponseFormat::VerboseJson, |p| p.response_format),
    };
    let timeout_ms = input.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS);
    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
        return Err(invalid("timeout must be between 0.1 and 600 seconds"));
    }
    // An acceptance survives edits, but a different host needs a new disclosure.
    let kept_acceptance = existing.as_ref().and_then(|e| {
        let same_host = str_field(&e.config_json, "baseUrl")
            .is_some_and(|old| normalized_url(&old) == normalized_url(&base_url));
        str_field(&e.config_json, DISCLOSURE_KEY).filter(|_| same_host)
    });
    let mut config_json = json!({
        "preset": input.preset,
        "baseUrl": base_url,
        "model": model,
        "responseFormat": format_name(response_format),
        "timeoutMs": timeout_ms,
    });
    if let (Some(stamp), Some(o)) = (kept_acceptance, config_json.as_object_mut()) {
        o.insert(DISCLOSURE_KEY.into(), Value::String(stamp));
    }
    let row = ProviderConfigRow {
        id: id.clone(),
        provider_type: "speech".into(),
        kind: KIND_OPENAI.into(),
        display_name: display_name.to_string(),
        config_json,
        secret_ref: Some(secret_ref.clone()),
        is_enabled: true,
        created_at: String::new(),
        updated_at: String::new(),
    };
    // Validates the URL before anything is stored.
    provider_from_row(&row, None)?;

    let new_key = input.api_key.as_deref().filter(|k| !k.trim().is_empty());
    if let Some(key) = new_key {
        vault::set_secret(store, &secret_ref, key)?;
    }
    let saved = if existing.is_some() {
        providers::update(conn, &row)
    } else {
        providers::insert(conn, &row)
    };
    if let Err(e) = saved {
        if existing.is_none() && new_key.is_some() {
            // Best effort: don't leave a key behind for a provider that wasn't saved.
            let _ = vault::delete_secret(store, &secret_ref);
        }
        return Err(e);
    }
    register_row(&row, store, registry)?;
    info_for_row(&row, store, active_id)
}

fn register_row(
    row: &ProviderConfigRow,
    store: &dyn SecretStore,
    registry: &ProviderRegistry,
) -> Result<(), SayAIError> {
    let key = match &row.secret_ref {
        Some(r) => store.get(r)?,
        None => None,
    };
    registry.register(Arc::new(provider_from_row(row, key)?))
}

/// Registers every saved online provider (startup). A provider that can't be built or
/// whose key can't be read is skipped. Returns how many were registered.
pub fn load_registry(
    conn: &Connection,
    store: &dyn SecretStore,
    registry: &ProviderRegistry,
) -> Result<usize, SayAIError> {
    let mut n = 0;
    for row in providers::list(conn)? {
        if row.provider_type == "speech"
            && row.kind == KIND_OPENAI
            && row.is_enabled
            && register_row(&row, store, registry).is_ok()
        {
            n += 1;
        }
    }
    Ok(n)
}

/// Removes an online provider with its key. The built-in and the active one stay.
pub fn delete(
    conn: &Connection,
    store: &dyn SecretStore,
    registry: &ProviderRegistry,
    active_id: &str,
    id: &str,
) -> Result<(), SayAIError> {
    if id == WHISPER_PROVIDER_ID {
        return Err(invalid("the built-in provider can't be deleted"));
    }
    if id == active_id {
        return Err(invalid(
            "choose another provider before deleting the one in use",
        ));
    }
    let Some(row) = providers::get(conn, id)? else {
        return Ok(());
    };
    if row.provider_type != "speech" {
        return Err(invalid("that is not a speech provider"));
    }
    providers::delete(conn, id)?;
    if let Some(r) = &row.secret_ref {
        vault::delete_secret(store, r)?;
    }
    registry.remove(id);
    Ok(())
}

/// Makes `id` the provider used for dictation.
pub fn select(conn: &Connection, settings: &SettingsState, id: &str) -> Result<(), SayAIError> {
    let exists = id == WHISPER_PROVIDER_ID
        || providers::get(conn, id)?.is_some_and(|r| r.provider_type == "speech" && r.is_enabled);
    if !exists {
        return Err(invalid("that speech provider is not set up"));
    }
    let mut next = settings.get();
    next.active_speech_provider_id = id.to_string();
    settings.replace(next)
}

/// First half of "Test connection": provider construction and the policy check. No
/// I/O except reading the key.
pub fn prepare_test(
    conn: &Connection,
    store: &dyn SecretStore,
    policy: &PolicyGate,
    id: &str,
) -> Result<OpenAiCompatProvider, SayAIError> {
    let row = providers::get(conn, id)?
        .filter(|r| r.provider_type == "speech" && r.kind == KIND_OPENAI)
        .ok_or_else(|| invalid("that speech provider is not set up"))?;
    let key = match &row.secret_ref {
        Some(r) => store.get(r)?,
        None => None,
    };
    let provider = provider_from_row(&row, key)?;
    policy.check(NetworkOp::Stt {
        provider_id: &row.id,
        location: provider.location(),
    })?;
    Ok(provider)
}

/// Second half: sends 2 s of silence. An empty transcript is success.
pub async fn run_test(provider: &OpenAiCompatProvider) -> Result<(), SayAIError> {
    let req = TranscribeRequest {
        session_id: "connection-test".into(),
        audio: vec![0.0; TEST_SAMPLES],
        sample_rate_hz: 16_000,
        language: None,
        prompt: None,
        offset_ms: 0,
    };
    provider
        .transcribe(req, CancellationToken::new())
        .await
        .map(|_| ())
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SayAIError> + Send + 'static,
) -> Result<T, SayAIError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(internal)?
}

fn lock(db: &Db) -> std::sync::MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(|p| p.into_inner())
}

#[tauri::command]
pub async fn list_speech_providers(
    db: State<'_, Db>,
    secrets: State<'_, Secrets>,
    settings: State<'_, SettingsState>,
) -> Result<Vec<SpeechProviderInfo>, SayAIError> {
    let (db, store) = (Arc::clone(&db), Arc::clone(&secrets.0));
    let active = settings.get().active_speech_provider_id;
    blocking(move || list(&lock(&db), store.as_ref(), &active)).await
}

/// Saves a provider; the key (if any) goes to the vault, never into the database.
#[tauri::command]
pub async fn save_speech_provider(
    db: State<'_, Db>,
    secrets: State<'_, Secrets>,
    registry: State<'_, Arc<ProviderRegistry>>,
    settings: State<'_, SettingsState>,
    input: SpeechProviderInput,
) -> Result<SpeechProviderInfo, SayAIError> {
    let (db, store, registry) = (
        Arc::clone(&db),
        Arc::clone(&secrets.0),
        Arc::clone(&registry),
    );
    let active = settings.get().active_speech_provider_id;
    blocking(move || save(&lock(&db), store.as_ref(), &registry, &active, input)).await
}

#[tauri::command]
pub async fn delete_speech_provider(
    db: State<'_, Db>,
    secrets: State<'_, Secrets>,
    registry: State<'_, Arc<ProviderRegistry>>,
    settings: State<'_, SettingsState>,
    id: String,
) -> Result<(), SayAIError> {
    let (db, store, registry) = (
        Arc::clone(&db),
        Arc::clone(&secrets.0),
        Arc::clone(&registry),
    );
    let active = settings.get().active_speech_provider_id;
    blocking(move || delete(&lock(&db), store.as_ref(), &registry, &active, &id)).await
}

/// Records the user's confirmation of the cloud disclosure dialog (D1).
#[tauri::command]
pub async fn accept_provider_disclosure(db: State<'_, Db>, id: String) -> Result<(), SayAIError> {
    let db = Arc::clone(&db);
    blocking(move || accept_disclosure(&lock(&db), &id)).await
}

/// "Test connection": blocked in Local-only mode for online providers. It is allowed
/// before the disclosure is accepted on purpose: it sends only 2 s of generated
/// silence (no user audio or text), and the user needs a working test before they can
/// sensibly confirm the disclosure for that host. Dictation and notes are gated.
#[tauri::command]
pub async fn test_speech_provider(
    db: State<'_, Db>,
    secrets: State<'_, Secrets>,
    policy: State<'_, Arc<PolicyGate>>,
    id: String,
) -> Result<(), SayAIError> {
    let (db, store, policy) = (Arc::clone(&db), Arc::clone(&secrets.0), Arc::clone(&policy));
    let provider = blocking(move || prepare_test(&lock(&db), store.as_ref(), &policy, &id)).await?;
    run_test(&provider).await
}

#[tauri::command]
pub async fn select_speech_provider(
    db: State<'_, Db>,
    settings: State<'_, SettingsState>,
    id: String,
) -> Result<(), SayAIError> {
    select(&lock(&db), &settings, &id)
}

#[cfg(test)]
mod speech_providers_cmd {
    use super::*;
    use sayai_core::settings::AppSettings;
    use sayai_platform::secrets::MemoryStore;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const KEY: &str = "sk-test-SECRETKEY1234567890abcdef";

    struct Env {
        conn: Connection,
        store: MemoryStore,
        registry: ProviderRegistry,
        policy: PolicyGate,
        settings: SettingsState,
    }

    fn env(local_only: bool) -> Env {
        let mut conn = sayai_store::db::open_in_memory().unwrap();
        sayai_store::migrate::migrate(&mut conn, sayai_store::migrate::MIGRATIONS).unwrap();
        Env {
            conn,
            store: MemoryStore::default(),
            registry: ProviderRegistry::new(),
            policy: PolicyGate::new(local_only),
            settings: SettingsState::new(AppSettings::defaults("C:\\models", "en"), None),
        }
    }

    fn input(base: &str, key: Option<&str>) -> SpeechProviderInput {
        SpeechProviderInput {
            id: Some("custom-one".into()),
            preset: "custom".into(),
            display_name: "Custom One".into(),
            base_url: Some(base.into()),
            model: "whisper-test".into(),
            response_format: None,
            timeout_ms: Some(5_000),
            api_key: key.map(Into::into),
        }
    }

    fn active(e: &Env) -> String {
        e.settings.get().active_speech_provider_id
    }

    fn save_in(e: &Env, i: SpeechProviderInput) -> Result<SpeechProviderInfo, SayAIError> {
        save(&e.conn, &e.store, &e.registry, &active(e), i)
    }

    async fn test_in(e: &Env, id: &str) -> Result<(), SayAIError> {
        let p = prepare_test(&e.conn, &e.store, &e.policy, id)?;
        run_test(&p).await
    }

    #[test]
    fn save_with_key_keeps_key_out_of_row_and_info() {
        let e = env(false);
        let info = save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        assert_eq!(info.id, "custom-one");
        assert!(info.has_key);
        assert_eq!(info.location, "cloud");
        let mask = info.key_mask.clone().unwrap();
        assert!(!mask.contains(KEY));
        assert!(!format!("{info:?}").contains(KEY));
        assert!(!serde_json::to_string(&info).unwrap().contains(KEY));
        let row = providers::get(&e.conn, "custom-one").unwrap().unwrap();
        assert_eq!(row.secret_ref.as_deref(), Some("provider/custom-one"));
        assert!(!row.config_json.to_string().contains(KEY));
        assert_eq!(
            e.store.get("provider/custom-one").unwrap().as_deref(),
            Some(KEY)
        );
        assert!(e.registry.get("custom-one").is_ok());
    }

    #[test]
    fn save_without_key_for_loopback_and_keep_key_on_edit() {
        let e = env(false);
        let info = save_in(&e, input("http://127.0.0.1:8000/v1", None)).unwrap();
        assert!(!info.has_key);
        assert_eq!(info.location, "local");
        save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        let mut again = input("https://api.example.com/v1", None);
        again.display_name = "Renamed".into();
        let info = save_in(&e, again).unwrap();
        assert!(info.has_key, "an edit without a key keeps the stored key");
        assert_eq!(info.display_name, "Renamed");
    }

    #[test]
    fn save_validates_and_generates_ids() {
        let e = env(false);
        assert_eq!(
            save_in(&e, input("http://example.com/v1", None))
                .unwrap_err()
                .code,
            ErrorCode::SettingsInvalid
        );
        let mut bad = input("https://api.example.com/v1", None);
        bad.id = Some("whisper-local".into());
        assert!(save_in(&e, bad).is_err());
        let mut no_url = input("", None);
        no_url.base_url = None;
        assert!(save_in(&e, no_url).is_err());
        let mut generated = input("https://api.example.com/v1", None);
        generated.id = None;
        generated.display_name = "My Groq  Box!".into();
        let id = save_in(&e, generated).unwrap().id;
        assert!(id.starts_with("my-groq-box-"), "{id}");
        assert!(validate_secret_ref(&secret_ref_for(&id)).is_ok());
        let mut preset = input("", None);
        preset.id = Some("groq-1".into());
        preset.preset = "groq".into();
        preset.base_url = None;
        preset.model = String::new();
        let info = save_in(&e, preset).unwrap();
        assert_eq!(
            info.base_url.as_deref(),
            Some("https://api.groq.com/openai/v1")
        );
        assert_eq!(info.model.as_deref(), Some("whisper-large-v3-turbo"));
    }

    #[test]
    fn list_includes_whisper_local_and_marks_active() {
        let e = env(false);
        save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        let all = list(&e.conn, &e.store, &active(&e)).unwrap();
        assert_eq!(all[0].id, WHISPER_PROVIDER_ID);
        assert_eq!(all[0].location, "local");
        assert!(all[0].is_active);
        assert_eq!(all.len(), 2);
        assert!(!all[1].is_active);
        assert!(!format!("{all:?}").contains(KEY));
    }

    #[test]
    fn select_and_delete_rules() {
        let e = env(false);
        save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        assert!(select(&e.conn, &e.settings, "nope").is_err());
        select(&e.conn, &e.settings, "custom-one").unwrap();
        assert_eq!(active(&e), "custom-one");
        let del = |id: &str| delete(&e.conn, &e.store, &e.registry, &active(&e), id);
        assert!(del("custom-one").is_err(), "active provider stays");
        assert!(del(WHISPER_PROVIDER_ID).is_err());
        select(&e.conn, &e.settings, WHISPER_PROVIDER_ID).unwrap();
        delete(&e.conn, &e.store, &e.registry, &active(&e), "custom-one").unwrap();
        assert!(providers::get(&e.conn, "custom-one").unwrap().is_none());
        assert!(e.store.get("provider/custom-one").unwrap().is_none());
        assert!(e.registry.get("custom-one").is_err());
    }

    #[test]
    fn load_registry_restores_saved_providers() {
        let e = env(false);
        save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        let fresh = ProviderRegistry::new();
        assert_eq!(load_registry(&e.conn, &e.store, &fresh).unwrap(), 1);
        assert_eq!(fresh.ids(), vec!["custom-one".to_string()]);
    }

    async fn status_case(status: u16, body: &str) -> Result<(), SayAIError> {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/audio/transcriptions"))
            .respond_with(ResponseTemplate::new(status).set_body_string(body))
            .mount(&server)
            .await;
        let e = env(false);
        save_in(&e, input(&server.uri(), Some(KEY))).unwrap();
        test_in(&e, "custom-one").await
    }

    #[tokio::test]
    async fn test_ok_with_empty_result() {
        status_case(200, r#"{"text":""}"#).await.unwrap();
    }

    #[tokio::test]
    async fn test_maps_statuses_and_hides_key() {
        let cases = [
            (401, ErrorCode::CloudProviderAuthFailed, false),
            (403, ErrorCode::CloudProviderAuthFailed, false),
            (404, ErrorCode::SttProviderRejected, false),
            (429, ErrorCode::CloudProviderRateLimited, true),
        ];
        for (status, code, retryable) in cases {
            // A provider that echoes the key back must not leak it.
            let body = format!(r#"{{"error":{{"message":"bad key {KEY}"}}}}"#);
            let err = status_case(status, &body).await.unwrap_err();
            assert_eq!(err.code, code, "status {status}");
            assert_eq!(err.retryable, retryable, "status {status}");
            assert!(!err.message.contains(KEY), "{}", err.message);
            assert!(!format!("{err:?}").contains(KEY));
        }
    }

    #[tokio::test]
    async fn test_timeout_and_refused() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(3)))
            .mount(&server)
            .await;
        let e = env(false);
        let mut slow = input(&server.uri(), Some(KEY));
        slow.timeout_ms = Some(200);
        save_in(&e, slow).unwrap();
        let err = test_in(&e, "custom-one").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::SttProviderTimeout);
        assert!(!format!("{err:?}").contains(KEY));

        let mut refused = input("http://127.0.0.1:1", Some(KEY));
        refused.id = Some("refused".into());
        save_in(&e, refused).unwrap();
        let err = test_in(&e, "refused").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::SttProviderUnavailable);
        assert!(!format!("{err:?}").contains(KEY));
    }

    #[tokio::test]
    async fn local_only_blocks_cloud_test_without_a_request() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200))
            .expect(0)
            .mount(&server)
            .await;
        let e = env(true);
        save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        let err = test_in(&e, "custom-one").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::LocalOnlyPolicyBlocked);
        assert!(!format!("{err:?}").contains(KEY));
        assert!(server.received_requests().await.unwrap().is_empty());
        // Loopback endpoints are local, so they may still be tested in Local-only mode.
        let mut local = input(&server.uri(), None);
        local.id = Some("loop".into());
        save_in(&e, local).unwrap();
        assert!(prepare_test(&e.conn, &e.store, &e.policy, "loop").is_ok());
    }

    #[test]
    fn disclosure_new_cloud_provider_is_not_accepted_until_accepted() {
        let e = env(false);
        let info = save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        assert!(!info.disclosure_accepted);
        assert!(!disclosure_accepted(&e.conn, "custom-one").unwrap());
        accept_disclosure(&e.conn, "custom-one").unwrap();
        assert!(disclosure_accepted(&e.conn, "custom-one").unwrap());
        let all = list(&e.conn, &e.store, &active(&e)).unwrap();
        assert!(all.iter().all(|i| i.disclosure_accepted));
        let row = providers::get(&e.conn, "custom-one").unwrap().unwrap();
        let stamp = str_field(&row.config_json, DISCLOSURE_KEY).unwrap();
        assert!(stamp.ends_with('Z') && stamp.contains('T'), "{stamp}");
    }

    #[test]
    fn disclosure_list_reports_the_flag_per_provider() {
        let e = env(false);
        save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        let all = list(&e.conn, &e.store, &active(&e)).unwrap();
        assert!(all[0].disclosure_accepted, "whisper-local");
        assert!(!all[1].disclosure_accepted);
        assert!(accept_disclosure(&e.conn, "nope").is_err());
    }

    #[test]
    fn disclosure_loopback_and_local_need_no_acceptance() {
        let e = env(false);
        let info = save_in(&e, input("http://127.0.0.1:8000/v1", None)).unwrap();
        assert!(info.disclosure_accepted);
        assert!(disclosure_accepted(&e.conn, "custom-one").unwrap());
        assert!(disclosure_accepted(&e.conn, WHISPER_PROVIDER_ID).unwrap());
    }

    #[test]
    fn disclosure_survives_model_edit_but_not_a_new_host() {
        let e = env(false);
        save_in(&e, input("https://api.example.com/v1", Some(KEY))).unwrap();
        accept_disclosure(&e.conn, "custom-one").unwrap();
        let mut edit = input("https://api.example.com/v1/", None);
        edit.model = "other-model".into();
        assert!(save_in(&e, edit).unwrap().disclosure_accepted);
        let moved = save_in(&e, input("https://other.example.org/v1", None)).unwrap();
        assert!(!moved.disclosure_accepted);
        assert!(!disclosure_accepted(&e.conn, "custom-one").unwrap());
    }

    #[test]
    fn input_debug_hides_key() {
        let i = input("https://api.example.com/v1", Some(KEY));
        assert!(!format!("{i:?}").contains(KEY));
    }
}
