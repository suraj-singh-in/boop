//! Notes IPC commands (T-048): list, read, create, update, delete and export.
//! Logic lives in plain functions over `&Connection`; the `#[tauri::command]` wrappers
//! only take the shared database lock on a blocking thread.

use std::path::Path;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::settings::is_absolute_path;
use sayai_store::repo::notes::{self, NoteRow};
use sayai_store::repo::search::{self, Page, SearchFilters};
use sayai_store::repo::search_index::IndexKind;
use sayai_store::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::app_db::Db;

const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_BYTES: usize = 1_000_000;
const PREVIEW_CHARS: usize = 160;
const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;
const UNTITLED: &str = "Untitled note";

/// Paging for `list_notes`. `limit` is clamped to 1..=100 (default 50).
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesPage {
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

/// One row of the notes list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteListItem {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub updated_at: String,
}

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

/// Writes the note as `md` or `txt` to an absolute path (atomically); returns the path.
pub fn export_note_db(
    conn: &Connection,
    id: &str,
    format: &str,
    path: &str,
) -> Result<String, SayAIError> {
    let note = get_note_db(conn, id)?;
    let text = match format {
        "md" => format!("# {}\n\n{}", note.title, note.body_markdown),
        "txt" => format!("{}\n\n{}", note.title, note.body_markdown),
        other => return Err(export_err(format!("unknown export format: {other}"))),
    };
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
) -> Result<String, SayAIError> {
    with_db(&db, move |c| export_note_db(c, &id, &format, &path)).await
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
        assert_eq!(
            std::fs::read_to_string(&md).unwrap(),
            "# Title\n\nBody text"
        );
        let txt = dir.join("n.txt").to_string_lossy().into_owned();
        export_note_db(&c, &n.id, "txt", &txt).unwrap();
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), "Title\n\nBody text");
        assert!(!dir.join("n.txt.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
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
