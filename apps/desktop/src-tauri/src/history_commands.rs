//! History IPC commands (T-047): search, read, edit, delete and export transcripts.
//!
//! The logic lives in plain functions over a `Connection` (testable without Tauri); each
//! `#[tauri::command]` only locks the shared database inside `spawn_blocking`.

use std::path::Path;

use sayai_core::domain::{CaptureMode, ProcessingLocation, TranscriptDocument, UsageStats};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::export::{self, ExportMeta};
use sayai_core::settings::is_absolute_path;
use sayai_store::repo::history::{self, Page};
use sayai_store::repo::search::{self, SearchFilters};
use sayai_store::repo::search_index::IndexKind;
use sayai_store::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::app_db::Db;

/// Requested page. Hand-typed in `commands.ts` (this crate does not use ts-rs).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageArg {
    pub limit: u32,
    pub offset: u32,
}

/// One row of the history list or of search results. Hand-typed in `commands.ts`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub transcript_id: String,
    /// Absent for search hits (the index does not hold session data).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<CaptureMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processing_location: Option<ProcessingLocation>,
    /// Preview text for the list, or the snippet for a search hit.
    pub snippet: String,
}

/// Export formats accepted by `export_transcript`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Txt,
    Md,
    Json,
    Srt,
    Vtt,
}

impl ExportFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Md => "md",
            Self::Json => "json",
            Self::Srt => "srt",
            Self::Vtt => "vtt",
        }
    }
}

fn not_found() -> SayAIError {
    SayAIError::new(ErrorCode::DbError, "transcript not found")
}

fn db_error(e: impl std::fmt::Display) -> SayAIError {
    SayAIError::new(ErrorCode::DbError, e.to_string())
}

fn page_of(page: Option<PageArg>) -> Page {
    page.map_or(
        Page {
            limit: 50,
            offset: 0,
        },
        |p| Page {
            limit: p.limit,
            offset: p.offset,
        },
    )
}

/// Empty query: newest first. Otherwise full-text search over transcripts.
pub fn search_entries(
    conn: &Connection,
    query: &str,
    page: Option<PageArg>,
) -> Result<Vec<HistoryEntry>, SayAIError> {
    let page = page_of(page);
    if query.trim().is_empty() {
        let items = history::list(conn, page)?;
        return Ok(items
            .into_iter()
            .map(|i| HistoryEntry {
                transcript_id: i.transcript_id,
                session_id: Some(i.session_id),
                mode: Some(i.mode),
                started_at: Some(i.started_at),
                duration_ms: i.duration_ms,
                processing_location: Some(i.processing_location),
                snippet: i.preview,
            })
            .collect());
    }
    let filters = SearchFilters {
        kind: Some(IndexKind::Transcript),
    };
    let hits = search::search(
        conn,
        query,
        &filters,
        search::Page {
            limit: page.limit,
            offset: page.offset,
        },
    )?;
    Ok(hits
        .into_iter()
        .map(|h| HistoryEntry {
            transcript_id: h.ref_id,
            session_id: None,
            mode: None,
            started_at: None,
            duration_ms: None,
            processing_location: None,
            snippet: h.snippet,
        })
        .collect())
}

pub fn get_doc(conn: &Connection, transcript_id: &str) -> Result<TranscriptDocument, SayAIError> {
    history::get(conn, transcript_id)?.ok_or_else(not_found)
}

/// `None` or blank text clears the edit.
pub fn set_text(
    conn: &mut Connection,
    transcript_id: &str,
    edited: Option<&str>,
) -> Result<(), SayAIError> {
    get_doc(conn, transcript_id)?;
    let edited = edited.filter(|t| !t.trim().is_empty());
    history::update_edited_text(conn, transcript_id, edited)
}

/// Audio file recorded for a session, if any.
fn audio_path(conn: &Connection, session_id: &str) -> Option<String> {
    conn.query_row(
        "SELECT audio_file_path FROM capture_sessions WHERE id = ?1",
        [session_id],
        |r| r.get::<_, Option<String>>(0),
    )
    .ok()
    .flatten()
    .filter(|p| !p.is_empty())
}

fn remove_audio(path: Option<String>) {
    if let Some(p) = path.filter(|p| !p.is_empty()) {
        // Best effort: the file may already be gone.
        let _ = std::fs::remove_file(p);
    }
}

/// Deletes the transcript's whole session (transcripts, segments, index, AI results, audio).
pub fn remove_transcript(conn: &mut Connection, transcript_id: &str) -> Result<(), SayAIError> {
    let doc = get_doc(conn, transcript_id)?;
    let audio = audio_path(conn, &doc.session_id);
    history::delete_session(conn, &doc.session_id)?;
    remove_audio(audio);
    Ok(())
}

/// Deletes every capture session of every mode (dictation, note, caption, command) with
/// its transcripts, index entries and audio. Notes are never deleted: they keep their own
/// text and only lose the link to the removed session/transcript (`ON DELETE SET NULL`).
/// Returns the number of sessions removed.
pub fn remove_all(conn: &mut Connection) -> Result<u64, SayAIError> {
    let rows: Vec<(String, Option<String>)> = {
        let mut stmt = conn
            .prepare("SELECT id, audio_file_path FROM capture_sessions")
            .map_err(db_error)?;
        let mapped = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(db_error)?;
        let mut v = Vec::new();
        for row in mapped {
            v.push(row.map_err(db_error)?);
        }
        v
    };
    let mut n = 0;
    for (id, audio) in rows {
        if history::delete_session(conn, &id)? {
            n += 1;
            remove_audio(audio);
        }
    }
    Ok(n)
}

fn invalid_path(msg: &str) -> SayAIError {
    SayAIError::new(ErrorCode::InvalidPath, msg)
}

/// Validates the target path for an export.
fn check_export_path(path: &str, format: ExportFormat) -> Result<(), SayAIError> {
    if !is_absolute_path(path) {
        return Err(invalid_path("export path must be absolute"));
    }
    let p = Path::new(path);
    if p.is_dir() {
        return Err(invalid_path("export path is a folder"));
    }
    let ext_ok = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(format.extension()));
    if !ext_ok {
        return Err(SayAIError::new(
            ErrorCode::InvalidExport,
            format!("export file must end in .{}", format.extension()),
        ));
    }
    Ok(())
}

/// Renders a transcript in the requested format.
pub fn render(doc: &TranscriptDocument, format: ExportFormat) -> Result<String, SayAIError> {
    match format {
        ExportFormat::Txt => Ok(export::to_txt(doc)),
        ExportFormat::Md => {
            let meta = ExportMeta {
                created_at: doc.created_at.clone(),
                language: doc.language.clone(),
                provider_id: doc.provider_id.clone(),
                model_id: doc.model_id.clone(),
            };
            Ok(export::to_markdown("Transcript", &meta, &doc.segments))
        }
        ExportFormat::Json => export::to_json(doc),
        ExportFormat::Srt => export::to_srt(&doc.segments),
        ExportFormat::Vtt => export::to_vtt(&doc.segments),
    }
}

/// Renders and writes the export atomically (`<path>.tmp`, then rename). Returns the path.
pub fn write_export(
    conn: &Connection,
    transcript_id: &str,
    format: ExportFormat,
    path: &str,
) -> Result<String, SayAIError> {
    check_export_path(path, format)?;
    let doc = get_doc(conn, transcript_id)?;
    let content = render(&doc, format)?;
    let tmp = format!("{path}.tmp");
    let io = |e: std::io::Error| SayAIError::new(ErrorCode::InvalidPath, e.to_string());
    std::fs::write(&tmp, content).map_err(io)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(io(e));
    }
    Ok(path.to_string())
}

/// Runs `f` on the shared connection on a blocking thread.
async fn with_db<T, F>(db: &Db, f: F) -> Result<T, SayAIError>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T, SayAIError> + Send + 'static,
{
    let db = std::sync::Arc::clone(db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = db.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut conn)
    })
    .await
    .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))?
}

#[tauri::command]
pub async fn search_history(
    db: State<'_, Db>,
    query: String,
    page: Option<PageArg>,
) -> Result<Vec<HistoryEntry>, SayAIError> {
    with_db(&db, move |c| search_entries(c, &query, page)).await
}

/// Home screen totals: dictations started at or after `since` (ISO 8601 UTC) and all notes.
pub fn usage_stats(conn: &Connection, since: &str) -> Result<UsageStats, SayAIError> {
    let (words_dictated, dictation_ms, dictations) = history::dictation_totals(conn, since)?;
    Ok(UsageStats {
        words_dictated,
        dictation_ms,
        dictations,
        notes: sayai_store::repo::notes::count(conn)?,
    })
}

#[tauri::command]
pub async fn get_usage_stats(db: State<'_, Db>, since: String) -> Result<UsageStats, SayAIError> {
    with_db(&db, move |c| usage_stats(c, &since)).await
}

#[tauri::command]
pub async fn get_transcript(
    db: State<'_, Db>,
    transcript_id: String,
) -> Result<TranscriptDocument, SayAIError> {
    with_db(&db, move |c| get_doc(c, &transcript_id)).await
}

#[tauri::command]
pub async fn update_transcript_text(
    db: State<'_, Db>,
    transcript_id: String,
    edited_text: Option<String>,
) -> Result<(), SayAIError> {
    with_db(&db, move |c| {
        set_text(c, &transcript_id, edited_text.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn delete_transcript(db: State<'_, Db>, transcript_id: String) -> Result<(), SayAIError> {
    with_db(&db, move |c| remove_transcript(c, &transcript_id)).await
}

/// Returns how many sessions were removed. Notes are kept.
#[tauri::command]
pub async fn delete_all_history(db: State<'_, Db>) -> Result<u64, SayAIError> {
    with_db(&db, remove_all).await
}

/// Writes the export to `path` (chosen by the user in a save dialog); returns the path.
#[tauri::command]
pub async fn export_transcript(
    db: State<'_, Db>,
    transcript_id: String,
    format: ExportFormat,
    path: String,
) -> Result<String, SayAIError> {
    with_db(&db, move |c| write_export(c, &transcript_id, format, &path)).await
}

#[cfg(test)]
mod history_cmd {
    use super::*;

    #[test]
    fn usage_stats_totals_dictations_since_and_counts_notes() {
        let mut c = conn();
        seed(&mut c, 1, "one two", true);
        seed(&mut c, 3, "three four five", true);
        sayai_store::repo::notes::create(&c, "n1", None, "Note", "body", None).unwrap();
        let all = usage_stats(&c, "2026-12-01T00:00:00.000Z").unwrap();
        assert_eq!(
            all,
            UsageStats {
                words_dictated: 5,
                dictation_ms: 2000,
                dictations: 2,
                notes: 1
            }
        );
        let later = usage_stats(&c, "2026-12-02T00:00:00.000Z").unwrap();
        assert_eq!(
            (later.words_dictated, later.dictations, later.notes),
            (3, 1, 1)
        );
    }
    use sayai_core::domain::TranscriptSegment;
    use sayai_store::repo::history::NewSession;

    fn conn() -> Connection {
        let mut c = sayai_store::db::open_in_memory().unwrap();
        sayai_store::migrate::migrate(&mut c, sayai_store::migrate::MIGRATIONS).unwrap();
        c
    }

    fn seed(c: &mut Connection, n: u32, text: &str, times: bool) {
        let sid = format!("s{n}");
        let tid = format!("t{n}");
        let session = NewSession {
            id: sid.clone(),
            mode: CaptureMode::Dictation,
            provider_id: "whisper".into(),
            processing_location: ProcessingLocation::Local,
            started_at: Some(format!("2026-12-0{n}T10:00:00.000Z")),
            ended_at: None,
            duration_ms: Some(1000),
            model_id: None,
            language: Some("en".into()),
            input_device_name: None,
            insertion_outcome: None,
            target_app: None,
        };
        let doc = TranscriptDocument {
            id: tid,
            session_id: sid.clone(),
            raw_text: text.into(),
            normalized_text: text.into(),
            polished_text: None,
            edited_text: None,
            language: Some("en".into()),
            segments: vec![TranscriptSegment {
                id: format!("g{n}"),
                session_id: sid,
                sequence: 0,
                text: text.into(),
                start_ms: times.then_some(0),
                end_ms: times.then_some(1500),
                speaker_id: None,
                confidence: None,
                is_final: true,
            }],
            provider_id: "whisper".into(),
            model_id: None,
            processing_location: ProcessingLocation::Local,
            created_at: format!("2026-12-0{n}T10:00:00.000Z"),
        };
        history::save_completed(c, &session, &doc).unwrap();
    }

    fn seeded() -> Connection {
        let mut c = conn();
        seed(&mut c, 1, "alpha meeting notes", true);
        seed(&mut c, 2, "banana split recipe", true);
        seed(&mut c, 3, "carrot cake", false);
        c
    }

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sayai-hist-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn empty_query_lists_newest_first() {
        let c = seeded();
        let ids: Vec<_> = search_entries(&c, "  ", None)
            .unwrap()
            .into_iter()
            .map(|e| e.transcript_id)
            .collect();
        assert_eq!(ids, ["t3", "t2", "t1"]);
    }

    #[test]
    fn prefix_query_finds_transcript() {
        let c = seeded();
        let hits = search_entries(&c, "banan", None).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].transcript_id, "t2");
        assert!(hits[0].snippet.contains("banana"));
        assert!(search_entries(&c, "zzz", None).unwrap().is_empty());
    }

    #[test]
    fn get_update_delete() {
        let mut c = seeded();
        assert_eq!(get_doc(&c, "t1").unwrap().raw_text, "alpha meeting notes");
        assert_eq!(get_doc(&c, "nope").unwrap_err().code, ErrorCode::DbError);

        set_text(&mut c, "t1", Some("edited words")).unwrap();
        assert_eq!(get_doc(&c, "t1").unwrap().display_text(), "edited words");
        assert_eq!(search_entries(&c, "edited", None).unwrap().len(), 1);
        set_text(&mut c, "t1", Some("   ")).unwrap();
        assert_eq!(
            get_doc(&c, "t1").unwrap().display_text(),
            "alpha meeting notes"
        );
        assert!(set_text(&mut c, "nope", None).is_err());

        remove_transcript(&mut c, "t2").unwrap();
        assert!(get_doc(&c, "t2").is_err());
        assert!(search_entries(&c, "banana", None).unwrap().is_empty());
        assert_eq!(history::count(&c).unwrap(), 2);
        assert!(remove_transcript(&mut c, "t2").is_err());
    }

    #[test]
    fn delete_all_keeps_notes() {
        let mut c = seeded();
        sayai_store::repo::notes::create(&c, "n1", Some("s1"), "My note", "body", Some("t1"))
            .unwrap();
        assert_eq!(remove_all(&mut c).unwrap(), 3);
        assert_eq!(history::count(&c).unwrap(), 0);
        let note = sayai_store::repo::notes::get(&c, "n1").unwrap().unwrap();
        assert_eq!(note.title, "My note");
        assert_eq!(remove_all(&mut c).unwrap(), 0);
    }

    #[test]
    fn export_writes_each_format() {
        let c = seeded();
        let dir = tmp_dir("fmt");
        let cases = [
            (ExportFormat::Txt, "alpha meeting notes"),
            (ExportFormat::Md, "# Transcript"),
            (ExportFormat::Json, "{"),
            (ExportFormat::Srt, "1\n00:00:00,000 --> 00:00:01,500"),
            (ExportFormat::Vtt, "WEBVTT"),
        ];
        for (fmt, start) in cases {
            let path = dir
                .join(format!("out.{}", fmt.extension()))
                .to_string_lossy()
                .into_owned();
            let written = write_export(&c, "t1", fmt, &path).unwrap();
            assert_eq!(written, path);
            let body = std::fs::read_to_string(&path).unwrap();
            assert!(body.starts_with(start), "{fmt:?}: {body}");
            assert!(!Path::new(&format!("{path}.tmp")).exists());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_rejects_bad_paths() {
        let c = seeded();
        let dir = tmp_dir("bad");
        let dir_s = dir.to_string_lossy().into_owned();
        let e = write_export(&c, "t1", ExportFormat::Txt, "out.txt").unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidPath);
        let wrong = dir.join("out.md").to_string_lossy().into_owned();
        let e = write_export(&c, "t1", ExportFormat::Txt, &wrong).unwrap_err();
        assert_eq!(
            e.code,
            ErrorCode::InvalidExport,
            "format problem, not a path problem"
        );
        assert!(!dir.join("out.md").exists());
        let e = write_export(&c, "t1", ExportFormat::Txt, &dir_s).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidPath);
        let missing = dir.join("x.txt").to_string_lossy().into_owned();
        let e = write_export(&c, "nope", ExportFormat::Txt, &missing).unwrap_err();
        assert_eq!(e.code, ErrorCode::DbError);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn srt_without_times_is_invalid_export() {
        let c = seeded();
        let dir = tmp_dir("srt");
        let path = dir.join("o.srt").to_string_lossy().into_owned();
        let e = write_export(&c, "t3", ExportFormat::Srt, &path).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidExport);
        assert!(!Path::new(&path).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
