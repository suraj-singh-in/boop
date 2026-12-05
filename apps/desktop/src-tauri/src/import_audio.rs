//! "Import audio…" (T-106): transcribe an audio file into a new note.
//!
//! The file is decoded to 16 kHz mono, split into ≤ 28 s pieces at quiet moments, and each
//! piece with speech is sent to the active speech provider (same Local-only gate as live
//! capture). Progress is emitted as `import_progress`; one import runs at a time and can be
//! cancelled. The result is saved like a note recording, so it appears in Notes and History.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sayai_audio::decode::{decode_file, split_pieces, SUPPORTED_EXTENSIONS};
use sayai_audio::STT_SAMPLE_RATE_HZ;
use sayai_core::domain::{CaptureMode, TranscriptDocument, TranscriptSegment};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_stt::TranscribeRequest;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tokio_util::sync::CancellationToken;

use crate::app_db::Db;
use crate::model_root::SettingsState;
use crate::session::coordinator::{now_iso, FinishedSession, ProviderResolver};
use crate::session::wiring::AppProviders;

pub const IMPORT_PROGRESS: &str = "import_progress";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    pub done: u32,
    pub total: u32,
}

/// The running import's cancel token.
#[derive(Default)]
pub struct ImportState(Mutex<Option<CancellationToken>>);

fn invalid(msg: impl Into<String>) -> SayAIError {
    SayAIError::new(ErrorCode::InvalidPath, msg)
}

/// Only existing files with a supported extension are read.
pub fn check_path(path: &str) -> Result<PathBuf, SayAIError> {
    let p = PathBuf::from(path);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(invalid(
            "This file type isn't supported. Try WAV, MP3, M4A, OGG or FLAC.",
        ));
    }
    if !p.is_file() {
        return Err(invalid("The file can't be found."));
    }
    Ok(p)
}

/// Note title from the file name: "Team call 3 Dec.mp3" → "Team call 3 Dec".
pub fn title_for(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Imported audio");
    stem.chars().take(120).collect()
}

/// Transcribes `path` into a new note; returns the note id.
#[tauri::command]
pub async fn import_audio<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, ImportState>,
    path: String,
) -> Result<String, SayAIError> {
    let path = check_path(&path)?;
    let cancel = CancellationToken::new();
    {
        let mut running = state.0.lock().unwrap_or_else(|p| p.into_inner());
        if running.as_ref().is_some_and(|c| !c.is_cancelled()) {
            return Err(SayAIError::new(
                ErrorCode::CaptureAlreadyActive,
                "Another file is being imported.",
            ));
        }
        *running = Some(cancel.clone());
    }
    let result = run_import(&app, &path, &cancel).await;
    *state.0.lock().unwrap_or_else(|p| p.into_inner()) = None;
    tracing::info!(target: "import", ok = result.is_ok(), "audio import");
    result
}

#[tauri::command]
pub fn cancel_import(state: State<'_, ImportState>) {
    if let Some(c) = state.0.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
        c.cancel();
    }
}

async fn run_import<R: Runtime>(
    app: &AppHandle<R>,
    path: &Path,
    cancel: &CancellationToken,
) -> Result<String, SayAIError> {
    let file = path.to_path_buf();
    let audio = tauri::async_runtime::spawn_blocking(move || decode_file(&file))
        .await
        .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))??;
    let duration_ms = audio.len() as u64 * 1000 / u64::from(STT_SAMPLE_RATE_HZ);
    let pieces = split_pieces(&audio);
    drop(audio);

    let providers = app
        .try_state::<Arc<AppProviders<R>>>()
        .ok_or_else(|| SayAIError::new(ErrorCode::Internal, "speech is not ready"))?;
    let active = providers.resolve()?;
    let policy = app
        .try_state::<Arc<crate::policy::PolicyGate>>()
        .ok_or_else(|| SayAIError::new(ErrorCode::Internal, "policy is not ready"))?;
    // PRIV-01: the gate decides before the provider is ever called.
    policy.check(crate::policy::NetworkOp::Stt {
        provider_id: active.provider.id(),
        location: active.provider.location(),
    })?;

    let session_id = uuid::Uuid::new_v4().to_string();
    let started_at = now_iso();
    let total = u32::try_from(pieces.len()).unwrap_or(u32::MAX);
    let (language, prompt) =
        sayai_stt::provider::speech_prompt(active.language.as_deref(), &active.text.vocabulary);
    let mut segments: Vec<TranscriptSegment> = Vec::new();
    for (i, (offset_ms, samples)) in pieces.into_iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(SayAIError::new(
                ErrorCode::DownloadCancelled,
                "Import cancelled.",
            ));
        }
        // T-102: silent stretches are never sent (no invented text).
        if sayai_core::vad::has_speech(&samples, STT_SAMPLE_RATE_HZ) {
            let req = TranscribeRequest {
                session_id: session_id.clone(),
                audio: samples,
                sample_rate_hz: STT_SAMPLE_RATE_HZ,
                language: language.clone(),
                prompt: prompt.clone(),
                offset_ms,
            };
            for mut seg in active.provider.transcribe(req, cancel.clone()).await? {
                seg.text = sayai_core::normalize::normalize_transcript(&seg.text);
                if active.text.remove_fillers {
                    seg.text = sayai_core::fillers::remove_fillers(&seg.text);
                }
                if seg.text.is_empty() {
                    continue;
                }
                seg.sequence = u32::try_from(segments.len()).unwrap_or(u32::MAX);
                seg.id = format!("{session_id}-{}", seg.sequence);
                segments.push(seg);
            }
        }
        let _ = app.emit(
            IMPORT_PROGRESS,
            ImportProgress {
                done: u32::try_from(i + 1).unwrap_or(u32::MAX),
                total,
            },
        );
    }
    if segments.is_empty() {
        return Err(SayAIError::new(
            ErrorCode::SttProviderRejected,
            "No speech was found in this file.",
        ));
    }
    let raw = segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let doc = TranscriptDocument {
        id: uuid::Uuid::new_v4().to_string(),
        session_id: session_id.clone(),
        raw_text: raw.clone(),
        normalized_text: raw,
        polished_text: None,
        edited_text: None,
        language: active.language.clone(),
        segments,
        provider_id: active.provider.id().to_string(),
        model_id: active.model_id.clone(),
        processing_location: active.provider.location(),
        created_at: now_iso(),
    };

    let db = app
        .try_state::<Db>()
        .ok_or_else(|| SayAIError::new(ErrorCode::Internal, "database is not ready"))?;
    let db = Arc::clone(&db);
    let retention = app.state::<SettingsState>().get().retention.history;
    let title = title_for(path);
    let note_id = uuid::Uuid::new_v4().to_string();
    let nid = note_id.clone();
    tauri::async_runtime::spawn_blocking(move || {
        {
            let conn = db.lock().unwrap_or_else(|p| p.into_inner());
            sayai_store::repo::notes::create(&conn, &nid, None, &title, "", None)?;
        }
        crate::session::wiring::save_finished(
            &db,
            retention,
            &FinishedSession {
                id: &session_id,
                mode: CaptureMode::Note,
                active: &active,
                started_at: &started_at,
                duration_ms,
                doc: &doc,
                insertion: None,
                note_id: Some(&nid),
            },
        )
    })
    .await
    .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))??;
    Ok(note_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_titles() {
        assert!(check_path(r"C:\x\notes.txt").is_err());
        assert!(check_path(r"C:\nope\missing.mp3").is_err());
        let wav = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../tests/fixtures/hello_en_3s.wav"
        );
        assert!(check_path(wav).is_ok());
        assert_eq!(
            title_for(Path::new(r"C:\a\Team call 3 Dec.mp3")),
            "Team call 3 Dec"
        );
        assert_eq!(title_for(Path::new(r"C:\a\.mp3")), ".mp3");
        assert_eq!(title_for(Path::new(&"x".repeat(300))).chars().count(), 120);
    }

    #[test]
    fn timestamp_shape() {
        let t = now_iso();
        assert_eq!(t.len(), 20, "{t}");
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T');
        assert!(t.starts_with("20"));
    }
}
