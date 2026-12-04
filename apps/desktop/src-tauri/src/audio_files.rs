//! Kept recordings on disk (T-105): `<app data>/audio/<session id>.wav`.
//!
//! The coordinator writes them (only with "Keep audio recordings" on). This module finds
//! them for playback and removes those whose session left History — after a delete, a
//! "Delete all", a retention pass, and at start-up — so no audio outlives its history.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_store::Connection;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::app_db::Db;

pub fn audio_dir<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("audio"))
}

fn db_err(e: impl std::fmt::Display) -> SayAIError {
    SayAIError::new(ErrorCode::DbError, e.to_string())
}

/// Session ids still in History.
pub fn live_sessions(conn: &Connection) -> Result<HashSet<String>, SayAIError> {
    let mut stmt = conn
        .prepare("SELECT id FROM capture_sessions")
        .map_err(db_err)?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(db_err)?
        .collect::<Result<HashSet<_>, _>>()
        .map_err(db_err)?;
    Ok(ids)
}

/// Deletes recordings whose session is gone. Errors only skip the sweep.
pub fn sweep(conn: &Connection, dir: &Path) -> usize {
    match live_sessions(conn) {
        Ok(live) => sayai_audio::keep::sweep(dir, &live),
        Err(_) => 0,
    }
}

/// Sweeps using the app's folder and database (after deletes).
pub fn sweep_app<R: Runtime>(app: &AppHandle<R>) {
    let (Some(dir), Some(db)) = (audio_dir(app), app.try_state::<Db>()) else {
        return;
    };
    let db = std::sync::Arc::clone(&db);
    tauri::async_runtime::spawn_blocking(move || {
        let conn = db.lock().unwrap_or_else(|p| p.into_inner());
        sweep(&conn, &dir);
    });
}

/// The recording of a session as WAV bytes; empty when none was kept.
#[tauri::command]
pub async fn get_session_audio<R: Runtime>(
    app: AppHandle<R>,
    db: State<'_, Db>,
    session_id: String,
) -> Result<tauri::ipc::Response, SayAIError> {
    let dir =
        audio_dir(&app).ok_or_else(|| SayAIError::new(ErrorCode::Internal, "no data folder"))?;
    let path = sayai_audio::keep::path_for(&dir, &session_id)
        .ok_or_else(|| SayAIError::new(ErrorCode::InvalidPath, "invalid session id"))?;
    let db = std::sync::Arc::clone(&db);
    let id = session_id.clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        let conn = db.lock().unwrap_or_else(|p| p.into_inner());
        // Only sessions still in History are served.
        if !live_sessions(&conn)?.contains(&id) {
            return Ok(Vec::new());
        }
        Ok::<_, SayAIError>(std::fs::read(&path).unwrap_or_default())
    })
    .await
    .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_keeps_only_live_sessions() {
        let mut conn = sayai_store::db::open_in_memory().unwrap();
        sayai_store::migrate::migrate(&mut conn, sayai_store::migrate::MIGRATIONS).unwrap();
        conn.execute(
            "INSERT INTO capture_sessions (id, mode, status, started_at, provider_id, processing_location) \
             VALUES ('aaaa-1', 'dictation', 'completed', '2026-12-05T00:00:00Z', 'p', 'local')",
            [],
        )
        .unwrap();
        let dir = std::env::temp_dir().join(format!("sayai-audiofiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("aaaa-1.wav"), b"x").unwrap();
        std::fs::write(dir.join("bbbb-2.wav"), b"x").unwrap();
        assert_eq!(sweep(&conn, &dir), 1);
        assert!(dir.join("aaaa-1.wav").exists());
        assert!(!dir.join("bbbb-2.wav").exists());
        conn.execute("DELETE FROM capture_sessions", []).unwrap();
        assert_eq!(sweep(&conn, &dir), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
