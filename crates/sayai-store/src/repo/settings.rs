//! `app_settings` repository: the full `AppSettings` JSON under the key `app`.

use rusqlite::{Connection, OptionalExtension};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::settings::AppSettings;

use crate::db::db_err;

const KEY: &str = "app";

/// Load the stored settings, or `None` if none were saved yet.
pub fn load(conn: &Connection) -> Result<Option<AppSettings>, SayAIError> {
    let json: Option<String> = conn
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            [KEY],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| db_err("could not read settings", &e))?;
    match json {
        None => Ok(None),
        Some(j) => serde_json::from_str(&j).map(Some).map_err(|_| {
            SayAIError::new(ErrorCode::SettingsInvalid, "stored settings are unreadable")
        }),
    }
}

/// Validate and upsert the settings.
pub fn save(conn: &Connection, settings: &AppSettings) -> Result<(), SayAIError> {
    settings.validate()?;
    let json = serde_json::to_string(settings)
        .map_err(|_| SayAIError::new(ErrorCode::Internal, "could not serialize settings"))?;
    conn.execute(
        "INSERT INTO app_settings (key, value_json, updated_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json,
                                        updated_at = excluded.updated_at",
        (KEY, json),
    )
    .map_err(|e| db_err("could not save settings", &e))?;
    Ok(())
}

#[cfg(test)]
mod repo_tests {
    use super::*;
    use crate::{db, migrate};

    fn conn() -> Connection {
        let mut c = db::open_in_memory().unwrap();
        migrate::migrate(&mut c, migrate::MIGRATIONS).unwrap();
        c
    }

    fn defaults() -> AppSettings {
        AppSettings::defaults("C:\\Models", "en")
    }

    #[test]
    fn repo_settings_missing_is_none() {
        assert_eq!(load(&conn()).unwrap(), None);
    }

    #[test]
    fn repo_settings_round_trip_and_upsert() {
        let c = conn();
        let mut s = defaults();
        save(&c, &s).unwrap();
        assert_eq!(load(&c).unwrap(), Some(s.clone()));
        s.language = "hi".into();
        save(&c, &s).unwrap();
        assert_eq!(load(&c).unwrap().unwrap().language, "hi");
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM app_settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn repo_settings_invalid_rejected_and_not_stored() {
        let c = conn();
        let mut s = defaults();
        s.model_root = "relative/path".into();
        let err = save(&c, &s).unwrap_err();
        assert_eq!(err.code, ErrorCode::SettingsInvalid);
        assert_eq!(load(&c).unwrap(), None);
    }
}
