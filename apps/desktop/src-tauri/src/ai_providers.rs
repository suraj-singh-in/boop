//! AI provider settings (T-084, API_CONTRACTS §3.2): Ollama on this computer (built in)
//! and Claude or other OpenAI-compatible chat services. Keys live only in the vault.

use std::sync::Arc;

use sayai_ai::anthropic::{
    AnthropicConfig, AnthropicProvider, ANTHROPIC_BASE_URL, DEFAULT_CLEANUP_MODEL,
    DEFAULT_GENERAL_MODEL,
};
use sayai_ai::openai_chat::{OpenAiChatConfig, OpenAiChatProvider, OLLAMA_BASE_URL};
use sayai_ai::{AiProvider, AiRegistry};
use sayai_core::ai::{AiModelInfo, TextAction};
use sayai_core::domain::ProcessingLocation;
use sayai_core::error::{ErrorCode, SayAIError};
pub use sayai_core::ipc::{AiProviderInfo, AiProviderInput};
use sayai_core::policy::classify_endpoint;
use sayai_core::secrets::validate_secret_ref;
use sayai_platform::secrets::{self as vault, SecretStore};
use sayai_store::repo::providers::{self, ProviderConfigRow};
use sayai_store::Connection;
use serde_json::{json, Value};
use tauri::State;

use crate::app_db::Db;
use crate::model_root::SettingsState;
use crate::policy::{NetworkOp, PolicyGate};
use crate::settings_commands::Secrets;

pub const KIND_CHAT: &str = "openai_compatible_chat";
pub const KIND_ANTHROPIC: &str = "anthropic";
/// The built-in Ollama entry; exists without a saved row.
pub const OLLAMA_ID: &str = "ollama";
const OLLAMA_CLEANUP: &str = "gemma4:12b";
const OLLAMA_GENERAL: &str = "gpt-oss:20b";
const DISCLOSURE_KEY: &str = "disclosureAcceptedAt";

fn invalid(msg: &str) -> SayAIError {
    SayAIError::new(ErrorCode::SettingsInvalid, msg)
}

fn secret_ref_for(id: &str) -> String {
    format!("ai/{id}")
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn ollama_row() -> ProviderConfigRow {
    ProviderConfigRow {
        id: OLLAMA_ID.into(),
        provider_type: "ai".into(),
        kind: KIND_CHAT.into(),
        display_name: "Ollama (this computer)".into(),
        config_json: json!({
            "baseUrl": OLLAMA_BASE_URL,
            "cleanupModel": OLLAMA_CLEANUP,
            "generalModel": OLLAMA_GENERAL,
        }),
        secret_ref: None,
        is_enabled: true,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

/// Saved AI rows plus the built-in Ollama entry when it has no row of its own.
fn ai_rows(conn: &Connection) -> Result<Vec<ProviderConfigRow>, SayAIError> {
    let mut rows: Vec<_> = providers::list(conn)?
        .into_iter()
        .filter(|r| r.provider_type == "ai")
        .collect();
    if !rows.iter().any(|r| r.id == OLLAMA_ID) {
        rows.insert(0, ollama_row());
    }
    Ok(rows)
}

pub fn ai_row(conn: &Connection, id: &str) -> Result<ProviderConfigRow, SayAIError> {
    ai_rows(conn)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| {
            SayAIError::new(
                ErrorCode::AiProviderUnavailable,
                "That AI provider is not set up. Add it in Settings → AI.",
            )
        })
}

pub fn row_location(row: &ProviderConfigRow) -> ProcessingLocation {
    if row.kind == KIND_ANTHROPIC {
        return ProcessingLocation::Cloud;
    }
    classify_endpoint(&str_field(&row.config_json, "baseUrl").unwrap_or_default())
}

pub fn row_disclosed(row: &ProviderConfigRow) -> bool {
    row_location(row) == ProcessingLocation::Local
        || str_field(&row.config_json, DISCLOSURE_KEY).is_some()
}

/// The model for an action: Cleanup uses the cleanup model, the rest the general one.
pub fn model_for(row: &ProviderConfigRow, action: TextAction) -> String {
    let key = if action == TextAction::Cleanup {
        "cleanupModel"
    } else {
        "generalModel"
    };
    str_field(&row.config_json, key).unwrap_or_default()
}

pub fn provider_from_row(
    row: &ProviderConfigRow,
    key: Option<String>,
) -> Result<Arc<dyn AiProvider>, SayAIError> {
    match row.kind.as_str() {
        KIND_ANTHROPIC => Ok(Arc::new(AnthropicProvider::new(
            AnthropicConfig {
                id: row.id.clone(),
                base_url: str_field(&row.config_json, "baseUrl")
                    .unwrap_or_else(|| ANTHROPIC_BASE_URL.into()),
            },
            key.unwrap_or_default(),
        )?)),
        KIND_CHAT => Ok(Arc::new(OpenAiChatProvider::new(
            OpenAiChatConfig {
                id: row.id.clone(),
                display_name: row.display_name.clone(),
                base_url: str_field(&row.config_json, "baseUrl")
                    .unwrap_or_else(|| OLLAMA_BASE_URL.into()),
            },
            key,
        )?)),
        _ => Err(invalid("unknown AI provider kind")),
    }
}

fn key_of(row: &ProviderConfigRow, store: &dyn SecretStore) -> Result<Option<String>, SayAIError> {
    match &row.secret_ref {
        Some(r) => store.get(r),
        None => Ok(None),
    }
}

fn info_for_row(
    row: &ProviderConfigRow,
    store: &dyn SecretStore,
    active_id: Option<&str>,
) -> Result<AiProviderInfo, SayAIError> {
    let (has_key, key_mask) = match &row.secret_ref {
        Some(r) => {
            let st = vault::secret_status(store, r)?;
            (st.exists, st.mask)
        }
        None => (false, None),
    };
    let location = row_location(row);
    Ok(AiProviderInfo {
        id: row.id.clone(),
        kind: row.kind.clone(),
        display_name: row.display_name.clone(),
        base_url: str_field(&row.config_json, "baseUrl"),
        cleanup_model: model_for(row, TextAction::Cleanup),
        general_model: model_for(row, TextAction::Summarize),
        location: if location == ProcessingLocation::Local {
            "local"
        } else {
            "cloud"
        }
        .into(),
        has_key,
        key_mask,
        is_active: active_id == Some(row.id.as_str()),
        disclosure_accepted: row_disclosed(row),
    })
}

pub fn list(
    conn: &Connection,
    store: &dyn SecretStore,
    active_id: Option<&str>,
) -> Result<Vec<AiProviderInfo>, SayAIError> {
    ai_rows(conn)?
        .iter()
        .map(|r| info_for_row(r, store, active_id))
        .collect()
}

fn generate_id(kind: &str, conn: &Connection) -> Result<String, SayAIError> {
    let base = if kind == KIND_ANTHROPIC {
        "claude"
    } else {
        "chat"
    };
    let existing = ai_rows(conn)?;
    let mut n = 1;
    loop {
        let id = if n == 1 {
            base.to_string()
        } else {
            format!("{base}-{n}")
        };
        if !existing.iter().any(|r| r.id == id) {
            return Ok(id);
        }
        n += 1;
    }
}

/// Validates, stores the key (if given) in the vault, saves the row, and registers it.
pub fn save(
    conn: &Connection,
    store: &dyn SecretStore,
    registry: &AiRegistry,
    active_id: Option<&str>,
    input: AiProviderInput,
) -> Result<AiProviderInfo, SayAIError> {
    if input.kind != KIND_CHAT && input.kind != KIND_ANTHROPIC {
        return Err(invalid("kind must be openai_compatible_chat or anthropic"));
    }
    let id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => id.to_string(),
        None => generate_id(&input.kind, conn)?,
    };
    let existing = ai_rows(conn)?.into_iter().find(|r| r.id == id);
    if let Some(e) = &existing {
        if e.kind != input.kind {
            return Err(invalid("that id belongs to a different AI provider"));
        }
    }
    let display_name = input.display_name.trim();
    if display_name.is_empty() {
        return Err(invalid("give the provider a name"));
    }
    let (cleanup, general) = (input.cleanup_model.trim(), input.general_model.trim());
    let (cleanup, general) = match input.kind.as_str() {
        KIND_ANTHROPIC => (
            if cleanup.is_empty() {
                DEFAULT_CLEANUP_MODEL
            } else {
                cleanup
            },
            if general.is_empty() {
                DEFAULT_GENERAL_MODEL
            } else {
                general
            },
        ),
        _ if cleanup.is_empty() || general.is_empty() => {
            return Err(invalid("choose a model for clean-up and for other actions"))
        }
        _ => (cleanup, general),
    };
    let base_url = match input.kind.as_str() {
        KIND_ANTHROPIC => ANTHROPIC_BASE_URL.to_string(),
        _ => input
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .unwrap_or(OLLAMA_BASE_URL)
            .trim_end_matches('/')
            .to_string(),
    };
    // A confirmation survives edits unless the host changes.
    let kept = existing.as_ref().and_then(|e| {
        let same = str_field(&e.config_json, "baseUrl")
            .is_some_and(|u| u.trim_end_matches('/') == base_url);
        str_field(&e.config_json, DISCLOSURE_KEY).filter(|_| same)
    });
    let mut config_json = json!({
        "baseUrl": base_url,
        "cleanupModel": cleanup,
        "generalModel": general,
    });
    if let (Some(stamp), Some(o)) = (kept, config_json.as_object_mut()) {
        o.insert(DISCLOSURE_KEY.into(), Value::String(stamp));
    }
    let new_key = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty());
    let needs_ref = input.kind == KIND_ANTHROPIC
        || new_key.is_some()
        || existing.as_ref().is_some_and(|e| e.secret_ref.is_some());
    let secret_ref = needs_ref.then(|| secret_ref_for(&id));
    if let Some(r) = &secret_ref {
        validate_secret_ref(r)?;
    }
    let row = ProviderConfigRow {
        id: id.clone(),
        provider_type: "ai".into(),
        kind: input.kind.clone(),
        display_name: display_name.to_string(),
        config_json,
        secret_ref: secret_ref.clone(),
        is_enabled: true,
        created_at: String::new(),
        updated_at: String::new(),
    };
    if input.kind == KIND_ANTHROPIC && new_key.is_none() {
        let stored = match &secret_ref {
            Some(r) => vault::secret_status(store, r)?.exists,
            None => false,
        };
        if !stored {
            return Err(SayAIError::new(
                ErrorCode::CloudProviderAuthFailed,
                "Paste your Claude API key (from console.anthropic.com).",
            ));
        }
    }
    // Validates the URL before anything is stored (key not needed for that).
    if input.kind == KIND_CHAT {
        provider_from_row(&row, None)?;
    }
    if let (Some(key), Some(r)) = (new_key, &secret_ref) {
        vault::set_secret(store, r, key)?;
    }
    let in_db = providers::get(conn, &id)?.is_some();
    let saved = if in_db {
        providers::update(conn, &row)
    } else {
        providers::insert(conn, &row)
    };
    if let Err(e) = saved {
        if !in_db && new_key.is_some() {
            if let Some(r) = &secret_ref {
                let _ = vault::delete_secret(store, r);
            }
        }
        return Err(e);
    }
    registry.register(provider_from_row(&row, key_of(&row, store)?)?)?;
    info_for_row(&row, store, active_id)
}

/// Removes a saved provider and its key. The built-in Ollama entry and the default stay.
pub fn delete(
    conn: &Connection,
    store: &dyn SecretStore,
    registry: &AiRegistry,
    active_id: Option<&str>,
    id: &str,
) -> Result<(), SayAIError> {
    if id == OLLAMA_ID {
        return Err(invalid("Ollama on this computer can't be removed"));
    }
    if active_id == Some(id) {
        return Err(invalid(
            "choose another default AI provider before removing this one",
        ));
    }
    let Some(row) = providers::get(conn, id)?.filter(|r| r.provider_type == "ai") else {
        return Ok(());
    };
    providers::delete(conn, id)?;
    if let Some(r) = &row.secret_ref {
        let _ = vault::delete_secret(store, r);
    }
    registry.remove(id);
    Ok(())
}

pub fn accept_disclosure(conn: &Connection, id: &str) -> Result<(), SayAIError> {
    let mut row = providers::get(conn, id)?
        .filter(|r| r.provider_type == "ai")
        .ok_or_else(|| invalid("that AI provider is not set up"))?;
    let stamp: String = conn
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
            r.get(0)
        })
        .map_err(|e| SayAIError::new(ErrorCode::DbError, e.to_string()))?;
    match row.config_json.as_object_mut() {
        Some(o) => o.insert(DISCLOSURE_KEY.into(), Value::String(stamp)),
        None => return Err(invalid("provider settings are malformed")),
    };
    providers::update(conn, &row)
}

/// Sets the default AI provider (`activeAiProviderId`).
pub fn select(conn: &Connection, settings: &SettingsState, id: &str) -> Result<(), SayAIError> {
    ai_row(conn, id)?;
    set_active(settings, id)
}

/// Like [`select`], for the app's shared database. The database lock is held only for
/// the check: saving settings locks the same database again, and holding the lock
/// across it deadlocked the app ("Use" in the Ollama card never finished).
pub fn select_in(db: &Db, settings: &SettingsState, id: &str) -> Result<(), SayAIError> {
    ai_row(&lock(db), id)?;
    set_active(settings, id)
}

fn set_active(settings: &SettingsState, id: &str) -> Result<(), SayAIError> {
    let mut next = settings.get();
    next.active_ai_provider_id = Some(id.to_string());
    settings.replace(next)
}

/// Registers Ollama and every saved provider whose key can be read (startup).
pub fn load_registry(
    conn: &Connection,
    store: &dyn SecretStore,
    registry: &AiRegistry,
) -> Result<usize, SayAIError> {
    let mut n = 0;
    for row in ai_rows(conn)? {
        let built = key_of(&row, store).and_then(|k| provider_from_row(&row, k));
        if let Ok(p) = built {
            if registry.register(p).is_ok() {
                n += 1;
            }
        }
    }
    Ok(n)
}

/// What an action needs to run: the provider, its row (models, location) and the
/// policy decision. No network I/O.
pub fn prepare(
    conn: &Connection,
    registry: &AiRegistry,
    policy: &PolicyGate,
    id: &str,
    require_disclosure: bool,
) -> Result<(Arc<dyn AiProvider>, ProviderConfigRow), SayAIError> {
    let row = ai_row(conn, id)?;
    policy.check(NetworkOp::Ai {
        provider_id: &row.id,
        location: row_location(&row),
    })?;
    if require_disclosure && !row_disclosed(&row) {
        return Err(SayAIError::new(
            ErrorCode::CloudDisclosureRequired,
            "Confirm what is sent to this AI provider in Settings → AI before using it.",
        ));
    }
    Ok((registry.get(&row.id)?, row))
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SayAIError> + Send + 'static,
) -> Result<T, SayAIError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))?
}

fn lock(db: &Db) -> std::sync::MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(|p| p.into_inner())
}

#[tauri::command]
pub async fn list_ai_providers(
    db: State<'_, Db>,
    secrets: State<'_, Secrets>,
    settings: State<'_, SettingsState>,
) -> Result<Vec<AiProviderInfo>, SayAIError> {
    let (db, store) = (Arc::clone(&db), Arc::clone(&secrets.0));
    let active = settings.get().active_ai_provider_id;
    blocking(move || list(&lock(&db), store.as_ref(), active.as_deref())).await
}

#[tauri::command]
pub async fn save_ai_provider(
    db: State<'_, Db>,
    secrets: State<'_, Secrets>,
    registry: State<'_, Arc<AiRegistry>>,
    settings: State<'_, SettingsState>,
    input: AiProviderInput,
) -> Result<AiProviderInfo, SayAIError> {
    let (db, store, registry) = (
        Arc::clone(&db),
        Arc::clone(&secrets.0),
        Arc::clone(&registry),
    );
    let active = settings.get().active_ai_provider_id;
    blocking(move || {
        save(
            &lock(&db),
            store.as_ref(),
            &registry,
            active.as_deref(),
            input,
        )
    })
    .await
}

#[tauri::command]
pub async fn delete_ai_provider(
    db: State<'_, Db>,
    secrets: State<'_, Secrets>,
    registry: State<'_, Arc<AiRegistry>>,
    settings: State<'_, SettingsState>,
    id: String,
) -> Result<(), SayAIError> {
    let (db, store, registry) = (
        Arc::clone(&db),
        Arc::clone(&secrets.0),
        Arc::clone(&registry),
    );
    let active = settings.get().active_ai_provider_id;
    blocking(move || {
        delete(
            &lock(&db),
            store.as_ref(),
            &registry,
            active.as_deref(),
            &id,
        )
    })
    .await
}

#[tauri::command]
pub async fn accept_ai_disclosure(db: State<'_, Db>, id: String) -> Result<(), SayAIError> {
    let db = Arc::clone(&db);
    blocking(move || accept_disclosure(&lock(&db), &id)).await
}

#[tauri::command]
pub async fn select_ai_provider(
    db: State<'_, Db>,
    settings: State<'_, SettingsState>,
    id: String,
) -> Result<(), SayAIError> {
    select_in(&db, &settings, &id)
}

/// "Test": lists the provider's models. Blocked in Local-only for online providers;
/// allowed before the disclosure because it sends no user text.
#[tauri::command]
pub async fn test_ai_provider(
    db: State<'_, Db>,
    registry: State<'_, Arc<AiRegistry>>,
    policy: State<'_, Arc<PolicyGate>>,
    id: String,
) -> Result<(), SayAIError> {
    let (db, registry, policy) = (Arc::clone(&db), Arc::clone(&registry), Arc::clone(&policy));
    let (provider, _) =
        blocking(move || prepare(&lock(&db), &registry, &policy, &id, false)).await?;
    provider.health_check().await
}

#[tauri::command]
pub async fn list_ai_models(
    db: State<'_, Db>,
    registry: State<'_, Arc<AiRegistry>>,
    policy: State<'_, Arc<PolicyGate>>,
    id: String,
) -> Result<Vec<AiModelInfo>, SayAIError> {
    let (db, registry, policy) = (Arc::clone(&db), Arc::clone(&registry), Arc::clone(&policy));
    let (provider, _) =
        blocking(move || prepare(&lock(&db), &registry, &policy, &id, false)).await?;
    provider.list_models().await
}
