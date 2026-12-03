//! `provider_configs` repository. API keys never live here: `config_json`
//! is scanned for secret-looking keys and `secret_ref` only names a vault entry.

use rusqlite::{Connection, OptionalExtension, Row};
use sayai_core::error::{ErrorCode, SayAIError};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::db_err;

/// One row of `provider_configs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfigRow {
    pub id: String,
    /// `speech` or `ai`.
    pub provider_type: String,
    pub kind: String,
    pub display_name: String,
    pub config_json: Value,
    /// Credential-vault entry name; never the secret itself.
    pub secret_ref: Option<String>,
    pub is_enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

const COLS: &str = "id, provider_type, kind, display_name, config_json, secret_ref, \
                    is_enabled, created_at, updated_at";
const FORBIDDEN: [&str; 4] = ["api_key", "key", "token", "secret"];

/// Find a forbidden key anywhere in `v`; returns its path (never a value).
fn find_secret_key(v: &Value, path: &str) -> Option<String> {
    match v {
        Value::Object(map) => map.iter().find_map(|(k, child)| {
            let p = if path.is_empty() {
                k.clone()
            } else {
                format!("{path}.{k}")
            };
            if FORBIDDEN.iter().any(|f| k.eq_ignore_ascii_case(f)) {
                Some(p)
            } else {
                find_secret_key(child, &p)
            }
        }),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .find_map(|(i, c)| find_secret_key(c, &format!("{path}[{i}]"))),
        _ => None,
    }
}

fn check_config(config: &Value) -> Result<(), SayAIError> {
    match find_secret_key(config, "") {
        Some(path) => Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            format!("provider config must not contain secrets (key: {path})"),
        )),
        None => Ok(()),
    }
}

fn to_row(r: &Row<'_>) -> rusqlite::Result<ProviderConfigRow> {
    let json: String = r.get(4)?;
    let config_json = serde_json::from_str(&json).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(ProviderConfigRow {
        id: r.get(0)?,
        provider_type: r.get(1)?,
        kind: r.get(2)?,
        display_name: r.get(3)?,
        config_json,
        secret_ref: r.get(5)?,
        is_enabled: r.get::<_, i64>(6)? != 0,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}

fn config_text(config: &Value) -> Result<String, SayAIError> {
    serde_json::to_string(config)
        .map_err(|_| SayAIError::new(ErrorCode::Internal, "could not serialize provider config"))
}

/// Insert a provider; `created_at`/`updated_at` on `row` are ignored.
pub fn insert(conn: &Connection, row: &ProviderConfigRow) -> Result<(), SayAIError> {
    check_config(&row.config_json)?;
    conn.execute(
        "INSERT INTO provider_configs (id, provider_type, kind, display_name, config_json,
            secret_ref, is_enabled, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7,
            strftime('%Y-%m-%dT%H:%M:%fZ','now'), strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        (
            &row.id,
            &row.provider_type,
            &row.kind,
            &row.display_name,
            config_text(&row.config_json)?,
            &row.secret_ref,
            i64::from(row.is_enabled),
        ),
    )
    .map_err(|e| db_err("could not insert provider", &e))?;
    Ok(())
}

/// Update every mutable field of an existing provider. Unknown id -> `Internal`.
pub fn update(conn: &Connection, row: &ProviderConfigRow) -> Result<(), SayAIError> {
    check_config(&row.config_json)?;
    let n = conn
        .execute(
            "UPDATE provider_configs SET provider_type = ?2, kind = ?3, display_name = ?4,
                config_json = ?5, secret_ref = ?6, is_enabled = ?7,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE id = ?1",
            (
                &row.id,
                &row.provider_type,
                &row.kind,
                &row.display_name,
                config_text(&row.config_json)?,
                &row.secret_ref,
                i64::from(row.is_enabled),
            ),
        )
        .map_err(|e| db_err("could not update provider", &e))?;
    if n == 0 {
        return Err(SayAIError::new(ErrorCode::Internal, "provider not found"));
    }
    Ok(())
}

/// Fetch one provider.
pub fn get(conn: &Connection, id: &str) -> Result<Option<ProviderConfigRow>, SayAIError> {
    conn.query_row(
        &format!("SELECT {COLS} FROM provider_configs WHERE id = ?1"),
        [id],
        to_row,
    )
    .optional()
    .map_err(|e| db_err("could not read provider", &e))
}

/// All providers ordered by creation then id.
pub fn list(conn: &Connection) -> Result<Vec<ProviderConfigRow>, SayAIError> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {COLS} FROM provider_configs ORDER BY created_at, id"
        ))
        .map_err(|e| db_err("could not list providers", &e))?;
    let rows = stmt
        .query_map([], to_row)
        .map_err(|e| db_err("could not list providers", &e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| db_err("could not list providers", &e))
}

/// Delete a provider; returns whether a row was removed.
pub fn delete(conn: &Connection, id: &str) -> Result<bool, SayAIError> {
    let n = conn
        .execute("DELETE FROM provider_configs WHERE id = ?1", [id])
        .map_err(|e| db_err("could not delete provider", &e))?;
    Ok(n > 0)
}

#[cfg(test)]
mod repo_tests {
    use super::*;
    use crate::{db, migrate};
    use serde_json::json;

    fn conn() -> Connection {
        let mut c = db::open_in_memory().unwrap();
        migrate::migrate(&mut c, migrate::MIGRATIONS).unwrap();
        c
    }

    fn row(id: &str, config: Value) -> ProviderConfigRow {
        ProviderConfigRow {
            id: id.into(),
            provider_type: "ai".into(),
            kind: "anthropic".into(),
            display_name: "Claude".into(),
            config_json: config,
            secret_ref: Some("sayai/provider/claude".into()),
            is_enabled: true,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn repo_providers_crud() {
        let c = conn();
        let mut r = row("claude", json!({"model":"m","secretRef":"x"}));
        insert(&c, &r).unwrap();
        let got = get(&c, "claude").unwrap().unwrap();
        assert_eq!(got.config_json, r.config_json);
        assert_eq!(got.secret_ref.as_deref(), Some("sayai/provider/claude"));
        assert!(got.is_enabled);
        assert!(!got.created_at.is_empty());

        r.display_name = "Renamed".into();
        r.is_enabled = false;
        update(&c, &r).unwrap();
        let got = get(&c, "claude").unwrap().unwrap();
        assert_eq!(got.display_name, "Renamed");
        assert!(!got.is_enabled);

        insert(&c, &row("other", json!({}))).unwrap();
        assert_eq!(list(&c).unwrap().len(), 2);
        assert!(delete(&c, "claude").unwrap());
        assert!(!delete(&c, "claude").unwrap());
        assert_eq!(get(&c, "claude").unwrap(), None);
    }

    #[test]
    fn repo_providers_update_missing_errors() {
        let err = update(&conn(), &row("nope", json!({}))).unwrap_err();
        assert_eq!(err.code, ErrorCode::Internal);
    }

    #[test]
    fn repo_providers_reject_secret_keys() {
        let c = conn();
        for cfg in [
            json!({"api_key":"sk-123"}),
            json!({"Key":"v"}),
            json!({"token":"v"}),
            json!({"auth":{"API_KEY":"sk-123"}}),
            json!({"list":[{"Secret":"v"}]}),
        ] {
            let err = insert(&c, &row("p", cfg.clone())).unwrap_err();
            assert_eq!(err.code, ErrorCode::SettingsInvalid);
            assert!(!err.message.contains("sk-123"));
            let err = update(&c, &row("p", cfg)).unwrap_err();
            assert_eq!(err.code, ErrorCode::SettingsInvalid);
        }
        assert_eq!(list(&c).unwrap().len(), 0);
    }

    #[test]
    fn repo_providers_error_names_path_not_value() {
        let err = insert(&conn(), &row("p", json!({"auth":{"API_KEY":"sk-123"}}))).unwrap_err();
        assert!(err.message.contains("auth.API_KEY"));
        assert!(!err.message.contains("sk-123"));
    }

    #[test]
    fn repo_providers_allow_secret_ref_and_check_constraint() {
        let c = conn();
        let ok = json!({"secretRef":"sayai/provider/p","baseUrl":"http://x"});
        insert(&c, &row("p", ok)).unwrap();
        let mut bad = row("q", json!({}));
        bad.provider_type = "bogus".into();
        assert_eq!(insert(&c, &bad).unwrap_err().code, ErrorCode::DbError);
    }
}
