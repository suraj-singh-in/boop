//! Notes IPC commands (T-048): list, read, create, update, delete and export.
//! Logic lives in plain functions over `&Connection`; the `#[tauri::command]` wrappers
//! only take the shared database lock on a blocking thread.

use std::path::Path;

use sayai_core::error::{ErrorCode, SayAIError};
pub use sayai_core::ipc::{NoteListItem, NotesPage};
use sayai_core::settings::is_absolute_path;
use sayai_store::repo::notes::{self, NoteRow};
use sayai_store::repo::search::{self, Page, SearchFilters};
use sayai_store::repo::search_index::IndexKind;
use sayai_store::Connection;
use tauri::State;

use crate::app_db::Db;

const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_BYTES: usize = 1_000_000;
const PREVIEW_CHARS: usize = 160;
const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;
pub(crate) const UNTITLED: &str = "Untitled note";

fn item(n: &NoteRow) -> NoteListItem {
    NoteListItem {
        id: n.id.clone(),
        title: n.title.clone(),
        preview: preview(&n.body_markdown),
        updated_at: n.updated_at.clone(),
    }
}

/// First ~160 characters of the body, with leading markdown marks and newlines flattened.
fn preview(body: &str) -> String {
    let flat = body
        .lines()
        .map(|l| l.trim_start_matches(['#', '*', '-', '>', ' ']).trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    flat.chars().take(PREVIEW_CHARS).collect()
}

fn not_found() -> SayAIError {
    SayAIError::new(ErrorCode::DbError, "note not found")
}

/// Trims the title; empty becomes "Untitled note". Over-long titles and bodies are
/// refused with `SettingsInvalid` (the closest existing "invalid input" code).
fn check_input(title: &str, body: &str) -> Result<String, SayAIError> {
    let title = title.trim();
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            format!("title is longer than {MAX_TITLE_CHARS} characters"),
        ));
    }
    if body.len() > MAX_BODY_BYTES {
        return Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            "note text is too large",
        ));
    }
    Ok(if title.is_empty() { UNTITLED } else { title }.to_string())
}

pub fn list_notes_db(
    conn: &Connection,
    query: Option<&str>,
    page: NotesPage,
) -> Result<Vec<NoteListItem>, SayAIError> {
    let limit = page.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let offset = page.offset.unwrap_or(0);
    let q = query.map(str::trim).filter(|q| !q.is_empty());
    let Some(q) = q else {
        return Ok(notes::list(conn, limit, offset)?.iter().map(item).collect());
    };
    let filters = SearchFilters {
        kind: Some(IndexKind::Note),
    };
    let hits = search::search(conn, q, &filters, Page { limit, offset })?;
    let mut out = Vec::with_capacity(hits.len());
    for h in hits {
        if let Some(n) = notes::get(conn, &h.ref_id)? {
            out.push(item(&n));
        }
    }
    Ok(out)
}

pub fn get_note_db(conn: &Connection, id: &str) -> Result<NoteRow, SayAIError> {
    notes::get(conn, id)?.ok_or_else(not_found)
}

pub fn create_note_db(
    conn: &Connection,
    title: &str,
    body: &str,
    session_id: Option<&str>,
    transcript_id: Option<&str>,
) -> Result<NoteRow, SayAIError> {
    let title = check_input(title, body)?;
    let id = uuid::Uuid::new_v4().to_string();
    notes::create(conn, &id, session_id, &title, body, transcript_id)?;
    get_note_db(conn, &id)
}

pub fn update_note_db(
    conn: &Connection,
    id: &str,
    title: &str,
    body: &str,
) -> Result<NoteRow, SayAIError> {
    let title = check_input(title, body)?;
    notes::update(conn, id, &title, body)?;
    get_note_db(conn, id)
}

pub fn delete_note_db(conn: &Connection, id: &str) -> Result<(), SayAIError> {
    notes::delete(conn, id)
}

fn export_err(msg: impl Into<String>) -> SayAIError {
    SayAIError::new(ErrorCode::InvalidExport, msg)
}

/// The export text for a note (T-089): title, metadata, the linked recording's
/// timestamped transcript, typed notes, and the chosen AI results (`None` = all).
pub fn render_note(
    conn: &Connection,
    note: &NoteRow,
    format: &str,
    ai_result_ids: Option<&[String]>,
) -> Result<String, SayAIError> {
    use sayai_core::export::{note_markdown, note_text, ExportMeta, NoteAiSection, NoteExport};
    let doc = match &note.transcript_id {
        Some(t) => sayai_store::repo::history::get(conn, t)?,
        None => None,
    };
    let meta = doc.as_ref().map(|d| ExportMeta {
        created_at: d.created_at.clone(),
        language: d.language.clone(),
        provider_id: d.provider_id.clone(),
        model_id: d.model_id.clone(),
    });
    let mut segments = doc.as_ref().map(|d| d.segments.clone()).unwrap_or_default();
    segments.sort_by_key(|s| s.sequence);
    let mut results = crate::ai_actions::results_for(conn, "note", &note.id)?;
    // Oldest first reads like the note grew.
    results.reverse();
    let ai: Vec<NoteAiSection> = results
        .into_iter()
        .filter(|r| ai_result_ids.is_none_or(|ids| ids.contains(&r.id)))
        .map(|r| NoteAiSection {
            label: action_label(r.action).to_string(),
            model_id: r.model_id,
            text: r.output_text,
        })
        .collect();
    let export = NoteExport {
        title: &note.title,
        created_at: &note.created_at,
        updated_at: &note.updated_at,
        recording: meta.as_ref(),
        transcript: &segments,
        typed_notes: &note.body_markdown,
        ai: &ai,
    };
    match format {
        "md" => Ok(note_markdown(&export)),
        "txt" => Ok(note_text(&export)),
        other => Err(export_err(format!("unknown export format: {other}"))),
    }
}

fn action_label(a: sayai_core::ai::TextAction) -> &'static str {
    use sayai_core::ai::TextAction;
    match a {
        TextAction::Cleanup => "Clean up",
        TextAction::Summarize => "Summary",
        TextAction::ExtractActions => "Action items",
        TextAction::Rewrite => "Rewrite",
        TextAction::Outline => "Outline",
        TextAction::Custom => "AI result",
        TextAction::Command => "Command",
        TextAction::VoiceControl => "Voice control",
    }
}

/// Writes the note as `md` or `txt` to an absolute path (atomically); returns the path.
pub fn export_note_db(
    conn: &Connection,
    id: &str,
    format: &str,
    path: &str,
) -> Result<String, SayAIError> {
    export_note_with(conn, id, format, path, None)
}

/// Like [`export_note_db`], with only the chosen AI results.
pub fn export_note_with(
    conn: &Connection,
    id: &str,
    format: &str,
    path: &str,
    ai_result_ids: Option<&[String]>,
) -> Result<String, SayAIError> {
    let note = get_note_db(conn, id)?;
    let text = render_note(conn, &note, format, ai_result_ids)?;
    if !is_absolute_path(path) {
        return Err(SayAIError::new(
            ErrorCode::InvalidPath,
            "export path must be absolute",
        ));
    }
    let p = Path::new(path);
    let ext_ok = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(format));
    if !ext_ok {
        return Err(export_err(format!("file name must end in .{format}")));
    }
    if p.is_dir() {
        return Err(SayAIError::new(
            ErrorCode::InvalidPath,
            "export path is a folder",
        ));
    }
    let tmp = format!("{path}.tmp");
    let write = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, p));
    if let Err(e) = write {
        let _ = std::fs::remove_file(&tmp);
        return Err(export_err(format!("could not write the file: {e}")));
    }
    Ok(path.to_string())
}

/// Runs `f` with the shared connection on a blocking thread.
async fn with_db<T: Send + 'static>(
    db: &Db,
    f: impl FnOnce(&Connection) -> Result<T, SayAIError> + Send + 'static,
) -> Result<T, SayAIError> {
    let db = std::sync::Arc::clone(db);
    tauri::async_runtime::spawn_blocking(move || {
        let conn = db.lock().unwrap_or_else(|p| p.into_inner());
        f(&conn)
    })
    .await
    .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))?
}

#[tauri::command]
pub async fn list_notes(
    db: State<'_, Db>,
    query: Option<String>,
    page: Option<NotesPage>,
) -> Result<Vec<NoteListItem>, SayAIError> {
    with_db(&db, move |c| {
        list_notes_db(c, query.as_deref(), page.unwrap_or_default())
    })
    .await
}

#[tauri::command]
pub async fn get_note(db: State<'_, Db>, id: String) -> Result<NoteRow, SayAIError> {
    with_db(&db, move |c| get_note_db(c, &id)).await
}

#[tauri::command]
pub async fn create_note(
    db: State<'_, Db>,
    title: String,
    body_markdown: String,
    session_id: Option<String>,
    transcript_id: Option<String>,
) -> Result<NoteRow, SayAIError> {
    with_db(&db, move |c| {
        create_note_db(
            c,
            &title,
            &body_markdown,
            session_id.as_deref(),
            transcript_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub async fn update_note(
    db: State<'_, Db>,
    id: String,
    title: String,
    body_markdown: String,
) -> Result<NoteRow, SayAIError> {
    with_db(&db, move |c| update_note_db(c, &id, &title, &body_markdown)).await
}

#[tauri::command]
pub async fn delete_note(db: State<'_, Db>, id: String) -> Result<(), SayAIError> {
    with_db(&db, move |c| delete_note_db(c, &id)).await
}

#[tauri::command]
pub async fn export_note(
    db: State<'_, Db>,
    id: String,
    format: String,
    path: String,
    ai_result_ids: Option<Vec<String>>,
) -> Result<String, SayAIError> {
    with_db(&db, move |c| {
        export_note_with(c, &id, &format, &path, ai_result_ids.as_deref())
    })
    .await
}

#[cfg(test)]
mod notes_cmd {
    use super::*;

    fn conn() -> Connection {
        let mut c = sayai_store::db::open_in_memory().unwrap();
        sayai_store::migrate::migrate(&mut c, sayai_store::migrate::MIGRATIONS).unwrap();
        c
    }

    fn make(c: &Connection, t: &str, b: &str) -> NoteRow {
        create_note_db(c, t, b, None, None).unwrap()
    }

    fn touch(c: &Connection, id: &str, ts: &str) {
        c.execute("UPDATE notes SET updated_at = ?2 WHERE id = ?1", (id, ts))
            .unwrap();
    }

    fn temp_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sayai-notes-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn crud_roundtrip() {
        let c = conn();
        let n = make(&c, "  Plan  ", "body");
        assert_eq!(n.title, "Plan");
        assert_eq!(get_note_db(&c, &n.id).unwrap(), n);
        let u = update_note_db(&c, &n.id, "New", "changed").unwrap();
        assert_eq!(
            (u.title.as_str(), u.body_markdown.as_str()),
            ("New", "changed")
        );
        delete_note_db(&c, &n.id).unwrap();
        assert_eq!(get_note_db(&c, &n.id).unwrap_err().code, ErrorCode::DbError);
        assert!(update_note_db(&c, &n.id, "x", "y").is_err());
    }

    #[test]
    fn untitled_default() {
        let c = conn();
        assert_eq!(make(&c, "   ", "x").title, "Untitled note");
    }

    #[test]
    fn limits_enforced() {
        let c = conn();
        let long = "a".repeat(201);
        assert_eq!(
            create_note_db(&c, &long, "x", None, None).unwrap_err().code,
            ErrorCode::SettingsInvalid
        );
        assert!(create_note_db(&c, &"a".repeat(200), "x", None, None).is_ok());
        let big = "b".repeat(1_000_001);
        assert_eq!(
            create_note_db(&c, "t", &big, None, None).unwrap_err().code,
            ErrorCode::SettingsInvalid
        );
        let n = make(&c, "t", "x");
        assert!(update_note_db(&c, &n.id, &long, "x").is_err());
    }

    #[test]
    fn list_order_paging_preview() {
        let c = conn();
        let a = make(&c, "a", "first");
        let b = make(&c, "b", "# Heading\n\nsecond");
        let d = make(&c, "d", &"é".repeat(300));
        touch(&c, &a.id, "2026-01-03T00:00:00.000Z");
        touch(&c, &b.id, "2026-01-02T00:00:00.000Z");
        touch(&c, &d.id, "2026-01-01T00:00:00.000Z");
        let all = list_notes_db(&c, None, NotesPage::default()).unwrap();
        let ids: Vec<_> = all.iter().map(|i| i.id.clone()).collect();
        assert_eq!(ids, [a.id.clone(), b.id.clone(), d.id.clone()]);
        assert_eq!(all[1].preview, "Heading second");
        assert_eq!(all[2].preview.chars().count(), 160);
        let page = NotesPage {
            limit: Some(1),
            offset: Some(1),
        };
        let p = list_notes_db(&c, Some("  "), page).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].id, b.id);
    }

    #[test]
    fn query_search_by_prefix() {
        let c = conn();
        let a = make(&c, "Groceries", "buy bananas");
        make(&c, "Work", "write report");
        let r = list_notes_db(&c, Some("banan"), NotesPage::default()).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].id, a.id);
        assert!(list_notes_db(&c, Some("zzz"), NotesPage::default())
            .unwrap()
            .is_empty());
    }

    #[test]
    fn export_md_and_txt() {
        let c = conn();
        let n = make(&c, "Title", "Body text");
        let dir = temp_dir();
        let md = dir.join("n.md").to_string_lossy().into_owned();
        assert_eq!(export_note_db(&c, &n.id, "md", &md).unwrap(), md);
        let written = std::fs::read_to_string(&md).unwrap();
        assert!(written.starts_with("# Title\n\n- Created: "), "{written}");
        assert!(written.ends_with("\n## Notes\n\nBody text\n"), "{written}");
        let txt = dir.join("n.txt").to_string_lossy().into_owned();
        export_note_db(&c, &n.id, "txt", &txt).unwrap();
        assert_eq!(
            std::fs::read_to_string(&txt).unwrap(),
            "Title\n\nNotes\n\nBody text\n"
        );
        assert!(!dir.join("n.txt.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_note_includes_recording_and_chosen_ai_results() {
        use sayai_core::ai::TextAction;
        use sayai_core::domain::{
            CaptureMode, ProcessingLocation, TranscriptDocument, TranscriptSegment,
        };
        use sayai_store::repo::history::{self, NewSession};
        let mut c = conn();
        let session = NewSession {
            id: "s1".into(),
            mode: CaptureMode::Note,
            provider_id: "whisper-local".into(),
            processing_location: ProcessingLocation::Local,
            started_at: Some("2026-12-04T10:00:00.000Z".into()),
            ended_at: None,
            duration_ms: Some(70_000),
            model_id: Some("whisper-small-en".into()),
            language: Some("en".into()),
            input_device_name: None,
            insertion_outcome: None,
            target_app: None,
        };
        let seg = |seq: u32, text: &str, ms: u64| TranscriptSegment {
            id: format!("g{seq}"),
            session_id: "s1".into(),
            sequence: seq,
            text: text.into(),
            start_ms: Some(ms),
            end_ms: None,
            speaker_id: None,
            confidence: None,
            is_final: true,
        };
        let doc = TranscriptDocument {
            id: "t1".into(),
            session_id: "s1".into(),
            raw_text: "we met ship friday".into(),
            normalized_text: "We met. Ship Friday.".into(),
            polished_text: None,
            edited_text: None,
            language: Some("en".into()),
            segments: vec![seg(1, "Ship Friday.", 65_000), seg(0, "We met.", 0)],
            provider_id: "whisper-local".into(),
            model_id: Some("whisper-small-en".into()),
            processing_location: ProcessingLocation::Local,
            created_at: "2026-12-04T10:01:10.000Z".into(),
        };
        history::save_completed(&mut c, &session, &doc).unwrap();
        let n = create_note_db(&c, "Standup", "- typed", Some("s1"), Some("t1")).unwrap();
        let args = |action: TextAction| crate::ai_actions::RunTextActionArgs {
            provider_id: None,
            action,
            text: "x".into(),
            instructions: None,
            model_id: None,
            source_type: Some("note".into()),
            source_id: Some(n.id.clone()),
        };
        let out = |t: &str| crate::ai_actions::Outcome {
            text: t.into(),
            usage: None,
        };
        let keep = crate::ai_actions::save_result(
            &c,
            &args(TextAction::Summarize),
            "ollama",
            "gpt-oss:20b",
            ProcessingLocation::Local,
            &out("- Ship on Friday"),
        )
        .unwrap()
        .unwrap();
        crate::ai_actions::save_result(
            &c,
            &args(TextAction::Outline),
            "ollama",
            "gpt-oss:20b",
            ProcessingLocation::Local,
            &out("# Outline"),
        )
        .unwrap();

        let all = render_note(&c, &n, "md", None).unwrap();
        assert!(all.contains("- Recorded with: whisper-local (whisper-small-en)"));
        assert!(all.contains("## Transcript\n\n**[00:00]** We met.\n\n**[01:05]** Ship Friday.\n"));
        assert!(all.contains("## Notes\n\n- typed\n"));
        assert!(
            all.contains("## Summary (gpt-oss:20b)") && all.contains("## Outline (gpt-oss:20b)")
        );
        let chosen = render_note(&c, &n, "md", Some(&[keep])).unwrap();
        assert!(chosen.contains("## Summary (gpt-oss:20b)\n\n- Ship on Friday\n"));
        assert!(!chosen.contains("## Outline"));
    }

    #[test]
    fn export_path_checks() {
        let c = conn();
        let n = make(&c, "T", "B");
        let dir = temp_dir();
        let code = |f: &str, p: &str| export_note_db(&c, &n.id, f, p).unwrap_err().code;
        assert_eq!(code("md", "relative.md"), ErrorCode::InvalidPath);
        let wrong = dir.join("n.txt").to_string_lossy().into_owned();
        assert_eq!(code("md", &wrong), ErrorCode::InvalidExport);
        let sub = dir.join("sub.md");
        std::fs::create_dir(&sub).unwrap();
        assert_eq!(code("md", &sub.to_string_lossy()), ErrorCode::InvalidPath);
        let ok = dir.join("a.md").to_string_lossy().into_owned();
        assert_eq!(code("pdf", &ok), ErrorCode::InvalidExport);
        assert_eq!(
            export_note_db(&c, "missing", "md", &ok).unwrap_err().code,
            ErrorCode::DbError
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
