//! Database wiring (T-046): one SQLite connection for the app, opened in the app-data
//! folder at startup, migrated, and shared by settings, models and history.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::settings::AppSettings;
use sayai_store::repo::settings as settings_repo;
use sayai_store::retention::{apply_retention, RetentionReport};
use sayai_store::Connection;

pub type Db = Arc<Mutex<Connection>>;

/// How often history retention runs after the startup pass (DATA_MODEL).
pub const RETENTION_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
pub const DB_FILE: &str = "sayai.db";

fn lock(db: &Db) -> std::sync::MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(|p| p.into_inner())
}

/// Opens (or creates) `<dir>/sayai.db` and applies migrations. A database written by
/// a newer Boop is refused untouched (the caller shows the error and exits).
pub fn open(dir: &Path) -> Result<Db, SayAIError> {
    std::fs::create_dir_all(dir).map_err(|e| {
        SayAIError::new(
            ErrorCode::DbError,
            format!("cannot create the app data folder: {e}"),
        )
    })?;
    let mut conn = sayai_store::db::open(&dir.join(DB_FILE))?;
    sayai_store::migrate::migrate(&mut conn, sayai_store::migrate::MIGRATIONS)?;
    Ok(Arc::new(Mutex::new(conn)))
}

/// Saved settings, or first-run defaults (with the suggested model folder) which are
/// saved straight away so the next start sees the same folder.
pub fn load_or_init_settings(
    db: &Db,
    suggested_root: impl FnOnce() -> String,
) -> Result<AppSettings, SayAIError> {
    let conn = lock(db);
    if let Some(mut saved) = settings_repo::load(&conn)? {
        let before = saved.clone();
        saved.upgrade();
        if saved != before {
            settings_repo::save(&conn, &saved)?;
        }
        return Ok(saved);
    }
    let defaults = AppSettings::defaults(suggested_root(), "en");
    settings_repo::save(&conn, &defaults)?;
    Ok(defaults)
}

pub fn save_settings(db: &Db, settings: &AppSettings) -> Result<(), SayAIError> {
    settings_repo::save(&lock(db), settings)
}

/// One retention pass with the saved policy; deletes retained audio files it reports.
pub fn retention_pass(db: &Db) -> Result<RetentionReport, SayAIError> {
    let mut conn = lock(db);
    let policy = settings_repo::load(&conn)?
        .map(|s| s.retention.history)
        .unwrap_or(sayai_core::settings::HistoryRetention::Forever);
    let now: String = conn
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
            r.get(0)
        })
        .map_err(|e| SayAIError::new(ErrorCode::DbError, format!("clock: {e}")))?;
    let report = apply_retention(&mut conn, policy, &now)?;
    drop(conn);
    for path in &report.audio_paths {
        // Already gone is fine; a locked file is retried on the next pass.
        let _ = std::fs::remove_file(path);
    }
    Ok(report)
}

/// Runs retention now and then every [`RETENTION_INTERVAL`] for the app's lifetime.
/// Each pass also removes kept recordings whose session left History (T-105).
pub fn start_retention_task(db: Db, audio_dir: Option<std::path::PathBuf>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let pass_db = Arc::clone(&db);
            // Failures are retried on the next pass; history is never lost by a failure.
            let dir = audio_dir.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let r = retention_pass(&pass_db);
                if let Some(dir) = dir {
                    crate::audio_files::sweep(&lock(&pass_db), &dir);
                }
                r
            })
            .await;
            tokio::time::sleep(RETENTION_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod app_db_tests {
    use super::*;

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let d = std::env::temp_dir().join(format!("sayai-appdb-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            Self(d)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn app_starts_twice_with_the_same_db() {
        let dir = TempDir::new("twice");
        {
            let db = open(&dir.0).unwrap();
            let s = load_or_init_settings(&db, || r"D:\SayAI\models".into()).unwrap();
            assert_eq!(s.model_root, r"D:\SayAI\models");
            let mut changed = s.clone();
            changed.model_root = r"E:\models".into();
            save_settings(&db, &changed).unwrap();
        }
        // Second start: migrations are a no-op and the saved folder wins over a new suggestion.
        let db = open(&dir.0).unwrap();
        let s = load_or_init_settings(&db, || r"F:\other".into()).unwrap();
        assert_eq!(s.model_root, r"E:\models");
        let version = sayai_store::migrate::current_version(&lock(&db)).unwrap();
        assert_eq!(version as usize, sayai_store::migrate::MIGRATIONS.len());
    }

    #[test]
    fn first_run_saves_defaults_once() {
        let dir = TempDir::new("first");
        let db = open(&dir.0).unwrap();
        let mut calls = 0;
        load_or_init_settings(&db, || {
            calls += 1;
            r"D:\SayAI\models".into()
        })
        .unwrap();
        let again = load_or_init_settings(&db, || unreachable!("already saved")).unwrap();
        assert_eq!(calls, 1);
        assert_eq!(again.hotkeys.dictate, "CapsLock");
    }

    #[test]
    fn retention_pass_with_default_policy_deletes_nothing() {
        let dir = TempDir::new("ret");
        let db = open(&dir.0).unwrap();
        load_or_init_settings(&db, || r"D:\SayAI\models".into()).unwrap();
        let report = retention_pass(&db).unwrap();
        assert_eq!(report.sessions_deleted, 0);
    }

    #[test]
    fn newer_database_is_refused() {
        let dir = TempDir::new("newer");
        {
            let db = open(&dir.0).unwrap();
            lock(&db)
                .execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (999, 'future', 'x')",
                    [],
                )
                .unwrap();
        }
        let err = open(&dir.0).unwrap_err();
        assert_eq!(err.code, ErrorCode::DbError);
    }
}
