//! History repository: capture sessions, transcripts and segments. Every write that changes
//! searchable text also updates `search_index` in the same transaction (no triggers).

use rusqlite::{Connection, OptionalExtension};
use sayai_core::domain::{CaptureMode, ProcessingLocation, TranscriptDocument, TranscriptSegment};
use sayai_core::error::{ErrorCode, SayAIError};
use serde::{Deserialize, Serialize};

use super::search_index::{self, IndexKind};
use crate::db::db_err;

/// Max characters of display text in a [`HistoryItem`] preview.
pub const PREVIEW_CHARS: usize = 200;
/// Largest page size accepted by [`list`].
pub const MAX_PAGE_LIMIT: u32 = 200;

/// Session metadata for [`save_completed`] (the `capture_sessions` row).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSession {
    pub id: String,
    pub mode: CaptureMode,
    pub provider_id: String,
    pub processing_location: ProcessingLocation,
    /// RFC 3339 UTC; defaults to "now" when absent.
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub duration_ms: Option<u64>,
    pub model_id: Option<String>,
    pub language: Option<String>,
    pub input_device_name: Option<String>,
    pub insertion_outcome: Option<String>,
    pub target_app: Option<String>,
}

/// Pagination request; `limit` is clamped to `1..=200`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub limit: u32,
    pub offset: u32,
}

/// Summary row for the history screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub session_id: String,
    pub transcript_id: String,
    pub mode: CaptureMode,
    pub started_at: String,
    pub duration_ms: Option<u64>,
    pub preview: String,
    pub processing_location: ProcessingLocation,
}

fn mode_str(m: CaptureMode) -> &'static str {
    match m {
        CaptureMode::Dictation => "dictation",
        CaptureMode::Note => "note",
        CaptureMode::Caption => "caption",
        CaptureMode::Command => "command",
    }
}

fn parse_mode(s: &str) -> Result<CaptureMode, SayAIError> {
    match s {
        "dictation" => Ok(CaptureMode::Dictation),
        "note" => Ok(CaptureMode::Note),
        "caption" => Ok(CaptureMode::Caption),
        "command" => Ok(CaptureMode::Command),
        _ => Err(SayAIError::new(
            ErrorCode::DbError,
            "unknown capture mode in database",
        )),
    }
}

fn loc_str(l: ProcessingLocation) -> &'static str {
    match l {
        ProcessingLocation::Local => "local",
        ProcessingLocation::Cloud => "cloud",
    }
}

fn parse_loc(s: &str) -> Result<ProcessingLocation, SayAIError> {
    match s {
        "local" => Ok(ProcessingLocation::Local),
        "cloud" => Ok(ProcessingLocation::Cloud),
        _ => Err(SayAIError::new(
            ErrorCode::DbError,
            "unknown processing location in database",
        )),
    }
}

fn to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn to_u64(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

/// First `max` characters of `s`, cut on a char boundary.
fn preview(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((idx, _)) => s[..idx].to_string(),
        None => s.to_string(),
    }
}

fn word_count(text: &str) -> i64 {
    i64::try_from(text.split_whitespace().count()).unwrap_or(i64::MAX)
}

fn index_transcript(conn: &Connection, id: &str, text: &str) -> Result<(), SayAIError> {
    search_index::upsert(conn, IndexKind::Transcript, id, "", text)
}

/// Inserts the session, transcript and all segments, and indexes the display text, in one
/// transaction. Any failure rolls everything back.
pub fn save_completed(
    conn: &mut Connection,
    session: &NewSession,
    doc: &TranscriptDocument,
) -> Result<(), SayAIError> {
    let tx = conn
        .transaction()
        .map_err(|e| db_err("could not start transaction", &e))?;
    tx.execute(
        "INSERT INTO capture_sessions (id, mode, status, started_at, ended_at, input_device_name,
            provider_id, model_id, processing_location, language, duration_ms,
            insertion_outcome, target_app)
         VALUES (?1, ?2, 'completed', COALESCE(?3, strftime('%Y-%m-%dT%H:%M:%fZ','now')), ?4, ?5,
            ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            session.id,
            mode_str(session.mode),
            session.started_at,
            session.ended_at,
            session.input_device_name,
            session.provider_id,
            session.model_id,
            loc_str(session.processing_location),
            session.language,
            session.duration_ms.map(to_i64),
            session.insertion_outcome,
            session.target_app,
        ],
    )
    .map_err(|e| db_err("could not save the session", &e))?;
    tx.execute(
        "INSERT INTO transcripts (id, session_id, raw_text, normalized_text, polished_text,
            edited_text, word_count, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        rusqlite::params![
            doc.id,
            doc.session_id,
            doc.raw_text,
            doc.normalized_text,
            doc.polished_text,
            doc.edited_text,
            word_count(doc.display_text()),
            doc.created_at,
        ],
    )
    .map_err(|e| db_err("could not save the transcript", &e))?;
    for seg in &doc.segments {
        tx.execute(
            "INSERT INTO transcript_segments
                (id, transcript_id, sequence, text, start_ms, end_ms, speaker_id, is_final)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                seg.id,
                doc.id,
                seg.sequence,
                seg.text,
                seg.start_ms.map(to_i64),
                seg.end_ms.map(to_i64),
                seg.speaker_id,
                seg.is_final,
            ],
        )
        .map_err(|e| db_err("could not save a transcript segment", &e))?;
    }
    index_transcript(&tx, &doc.id, doc.display_text())?;
    tx.commit()
        .map_err(|e| db_err("could not commit the transcript", &e))
}

/// Sets (or clears, with `None`) the edited text and re-indexes, in one transaction.
pub fn update_edited_text(
    conn: &mut Connection,
    transcript_id: &str,
    edited: Option<&str>,
) -> Result<(), SayAIError> {
    let tx = conn
        .transaction()
        .map_err(|e| db_err("could not start transaction", &e))?;
    let changed = tx
        .execute(
            "UPDATE transcripts SET edited_text = ?2,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
            rusqlite::params![transcript_id, edited],
        )
        .map_err(|e| db_err("could not update the transcript", &e))?;
    if changed == 0 {
        return Err(SayAIError::new(ErrorCode::DbError, "transcript not found"));
    }
    let doc = load(&tx, transcript_id)?
        .ok_or_else(|| SayAIError::new(ErrorCode::DbError, "transcript not found"))?;
    index_transcript(&tx, transcript_id, doc.display_text())?;
    tx.commit()
        .map_err(|e| db_err("could not commit the transcript", &e))
}

fn load(conn: &Connection, transcript_id: &str) -> Result<Option<TranscriptDocument>, SayAIError> {
    let head = conn
        .query_row(
            "SELECT t.id, t.session_id, t.raw_text, t.normalized_text, t.polished_text,
                    t.edited_text, t.created_at, s.language, s.provider_id, s.model_id,
                    s.processing_location
             FROM transcripts t JOIN capture_sessions s ON s.id = t.session_id
             WHERE t.id = ?1",
            [transcript_id],
            |r| {
                Ok((
                    TranscriptDocument {
                        id: r.get(0)?,
                        session_id: r.get(1)?,
                        raw_text: r.get(2)?,
                        normalized_text: r.get(3)?,
                        polished_text: r.get(4)?,
                        edited_text: r.get(5)?,
                        created_at: r.get(6)?,
                        language: r.get(7)?,
                        provider_id: r.get(8)?,
                        model_id: r.get(9)?,
                        processing_location: ProcessingLocation::Local,
                        segments: Vec::new(),
                    },
                    r.get::<_, String>(10)?,
                ))
            },
        )
        .optional()
        .map_err(|e| db_err("could not read the transcript", &e))?;
    let Some((mut doc, loc)) = head else {
        return Ok(None);
    };
    doc.processing_location = parse_loc(&loc)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, sequence, text, start_ms, end_ms, speaker_id, is_final
             FROM transcript_segments WHERE transcript_id = ?1 ORDER BY sequence, id",
        )
        .map_err(|e| db_err("could not read segments", &e))?;
    let session_id = doc.session_id.clone();
    let rows = stmt
        .query_map([transcript_id], |r| {
            Ok(TranscriptSegment {
                id: r.get(0)?,
                session_id: session_id.clone(),
                sequence: r.get(1)?,
                text: r.get(2)?,
                start_ms: r.get::<_, Option<i64>>(3)?.map(to_u64),
                end_ms: r.get::<_, Option<i64>>(4)?.map(to_u64),
                speaker_id: r.get(5)?,
                confidence: None,
                is_final: r.get(6)?,
            })
        })
        .map_err(|e| db_err("could not read segments", &e))?;
    for row in rows {
        doc.segments
            .push(row.map_err(|e| db_err("could not read segments", &e))?);
    }
    Ok(Some(doc))
}

/// One transcript with its segments in sequence order, or `None`.
pub fn get(
    conn: &Connection,
    transcript_id: &str,
) -> Result<Option<TranscriptDocument>, SayAIError> {
    load(conn, transcript_id)
}

/// History summaries, newest session first.
pub fn list(conn: &Connection, page: Page) -> Result<Vec<HistoryItem>, SayAIError> {
    let limit = page.limit.clamp(1, MAX_PAGE_LIMIT);
    let mut stmt = conn
        .prepare(
            "SELECT s.id, t.id, s.mode, s.started_at, s.duration_ms, s.processing_location,
                    COALESCE(NULLIF(trim(t.edited_text), ''), NULLIF(trim(t.polished_text), ''),
                             t.normalized_text)
             FROM transcripts t JOIN capture_sessions s ON s.id = t.session_id
             ORDER BY s.started_at DESC, s.id DESC, t.id DESC
             LIMIT ?1 OFFSET ?2",
        )
        .map_err(|e| db_err("could not list history", &e))?;
    let rows = stmt
        .query_map([i64::from(limit), i64::from(page.offset)], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
            ))
        })
        .map_err(|e| db_err("could not list history", &e))?;
    let mut out = Vec::new();
    for row in rows {
        let (session_id, transcript_id, mode, started_at, dur, loc, text) =
            row.map_err(|e| db_err("could not list history", &e))?;
        out.push(HistoryItem {
            session_id,
            transcript_id,
            mode: parse_mode(&mode)?,
            started_at,
            duration_ms: dur.map(to_u64),
            preview: preview(&text, PREVIEW_CHARS),
            processing_location: parse_loc(&loc)?,
        });
    }
    Ok(out)
}

/// Session details of one transcript (for search hits), or `None`.
pub fn item(conn: &Connection, transcript_id: &str) -> Result<Option<HistoryItem>, SayAIError> {
    let row = conn
        .query_row(
            "SELECT s.id, s.mode, s.started_at, s.duration_ms, s.processing_location
             FROM transcripts t JOIN capture_sessions s ON s.id = t.session_id
             WHERE t.id = ?1",
            [transcript_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()
        .map_err(|e| db_err("could not read history item", &e))?;
    let Some((session_id, mode, started_at, dur, loc)) = row else {
        return Ok(None);
    };
    Ok(Some(HistoryItem {
        session_id,
        transcript_id: transcript_id.to_owned(),
        mode: parse_mode(&mode)?,
        started_at,
        duration_ms: dur.map(to_u64),
        preview: String::new(),
        processing_location: parse_loc(&loc)?,
    }))
}

/// Deletes a session (cascading to transcripts and segments) and its index entries.
/// Returns whether a session existed.
pub fn delete_session(conn: &mut Connection, session_id: &str) -> Result<bool, SayAIError> {
    let tx = conn
        .transaction()
        .map_err(|e| db_err("could not start transaction", &e))?;
    let existed = delete_session_in(&tx, session_id)?;
    tx.commit()
        .map_err(|e| db_err("could not commit the deletion", &e))?;
    Ok(existed)
}

/// Body of [`delete_session`] for callers that already hold a transaction.
pub(crate) fn delete_session_in(tx: &Connection, session_id: &str) -> Result<bool, SayAIError> {
    let ids: Vec<String> = {
        let mut stmt = tx
            .prepare("SELECT id FROM transcripts WHERE session_id = ?1")
            .map_err(|e| db_err("could not read transcripts", &e))?;
        let rows = stmt
            .query_map([session_id], |r| r.get(0))
            .map_err(|e| db_err("could not read transcripts", &e))?;
        let mut v = Vec::new();
        for row in rows {
            v.push(row.map_err(|e| db_err("could not read transcripts", &e))?);
        }
        v
    };
    for id in &ids {
        search_index::remove(tx, IndexKind::Transcript, id)?;
        // ai_results has no FK to transcripts; remove them explicitly so nothing orphans.
        super::notes::delete_for_source(tx, "transcript", id)?;
    }
    let n = tx
        .execute("DELETE FROM capture_sessions WHERE id = ?1", [session_id])
        .map_err(|e| db_err("could not delete the session", &e))?;
    Ok(n > 0)
}

/// Number of transcripts in history.
pub fn count(conn: &Connection) -> Result<u64, SayAIError> {
    let n: i64 = conn
        .query_row("SELECT count(*) FROM transcripts", [], |r| r.get(0))
        .map_err(|e| db_err("could not count history", &e))?;
    Ok(to_u64(n))
}

/// Words, recording time and count of dictations started at or after `since`
/// (ISO 8601 UTC, same format as `started_at`, so text order is time order).
pub fn dictation_totals(conn: &Connection, since: &str) -> Result<(u64, u64, u64), SayAIError> {
    let (words, ms, n): (i64, i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(t.word_count), 0), COALESCE(SUM(s.duration_ms), 0), COUNT(t.id)
             FROM transcripts t JOIN capture_sessions s ON s.id = t.session_id
             WHERE s.mode = 'dictation' AND s.started_at >= ?1",
            [since],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|e| db_err("could not total dictations", &e))?;
    Ok((to_u64(words), to_u64(ms), to_u64(n)))
}

#[cfg(test)]
mod history_tests {
    use super::*;

    fn conn() -> Connection {
        let mut c = crate::db::open_in_memory().unwrap();
        crate::migrate::migrate(&mut c, crate::migrate::MIGRATIONS).unwrap();
        c
    }

    fn session(n: u32) -> NewSession {
        NewSession {
            id: format!("s{n}"),
            mode: CaptureMode::Dictation,
            provider_id: "whisper".into(),
            processing_location: ProcessingLocation::Local,
            started_at: Some(format!("2026-01-01T00:00:{n:02}.000Z")),
            ended_at: None,
            duration_ms: Some(1500),
            model_id: Some("base".into()),
            language: Some("en".into()),
            input_device_name: None,
            insertion_outcome: None,
            target_app: None,
        }
    }

    fn seg(id: &str, session: &str, seq: u32) -> TranscriptSegment {
        TranscriptSegment {
            id: id.into(),
            session_id: session.into(),
            sequence: seq,
            text: format!("part {seq}"),
            start_ms: Some(u64::from(seq) * 100),
            end_ms: None,
            speaker_id: None,
            confidence: None,
            is_final: true,
        }
    }

    fn doc(n: u32, text: &str) -> TranscriptDocument {
        TranscriptDocument {
            id: format!("t{n}"),
            session_id: format!("s{n}"),
            raw_text: text.into(),
            normalized_text: text.into(),
            polished_text: None,
            edited_text: None,
            language: Some("en".into()),
            segments: vec![
                seg(&format!("g{n}b"), &format!("s{n}"), 1),
                seg(&format!("g{n}a"), &format!("s{n}"), 0),
            ],
            provider_id: "whisper".into(),
            model_id: Some("base".into()),
            processing_location: ProcessingLocation::Local,
            created_at: "2026-01-01T00:00:00.000Z".into(),
        }
    }

    fn hits(c: &Connection, q: &str) -> i64 {
        c.query_row(
            "SELECT count(*) FROM search_index WHERE search_index MATCH ?1",
            [q],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn rows(c: &Connection, table: &str) -> i64 {
        c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn dictation_totals_count_dictations_since_a_time() {
        let mut c = conn();
        assert_eq!(
            dictation_totals(&c, "2026-01-01T00:00:00.000Z").unwrap(),
            (0, 0, 0)
        );
        save_completed(&mut c, &session(1), &doc(1, "one two three")).unwrap();
        save_completed(&mut c, &session(5), &doc(5, "four five")).unwrap();
        let mut note = session(9);
        note.mode = CaptureMode::Note;
        save_completed(&mut c, &note, &doc(9, "a note is not a dictation")).unwrap();
        // Sessions started at :01, :05 and :09; each lasted 1500 ms.
        assert_eq!(
            dictation_totals(&c, "2026-01-01T00:00:00.000Z").unwrap(),
            (5, 3000, 2)
        );
        assert_eq!(
            dictation_totals(&c, "2026-01-01T00:00:02.000Z").unwrap(),
            (2, 1500, 1)
        );
        assert_eq!(
            dictation_totals(&c, "2026-01-02T00:00:00.000Z").unwrap(),
            (0, 0, 0)
        );
    }

    #[test]
    fn item_returns_session_details_by_transcript() {
        let mut c = conn();
        save_completed(&mut c, &session(1), &doc(1, "hello")).unwrap();
        let it = item(&c, "t1").unwrap().unwrap();
        assert_eq!(it.session_id, "s1");
        assert_eq!(it.mode, CaptureMode::Dictation);
        assert_eq!(it.duration_ms, Some(1500));
        assert_eq!(it.processing_location, ProcessingLocation::Local);
        assert!(item(&c, "missing").unwrap().is_none());
    }

    #[test]
    fn save_and_get_round_trip() {
        let mut c = conn();
        let d = doc(1, "hello world");
        save_completed(&mut c, &session(1), &d).unwrap();
        let got = get(&c, "t1").unwrap().unwrap();
        assert_eq!(got.segments.len(), 2);
        assert_eq!(got.segments[0].sequence, 0);
        assert_eq!(got.segments[1].sequence, 1);
        assert_eq!(got.segments[0].start_ms, Some(0));
        assert_eq!(got.segments[0].end_ms, None);
        assert_eq!(got.language.as_deref(), Some("en"));
        assert_eq!(got.model_id.as_deref(), Some("base"));
        assert_eq!(got.polished_text, None);
        assert_eq!(got.processing_location, ProcessingLocation::Local);
        assert_eq!(got.raw_text, "hello world");
        assert_eq!(count(&c).unwrap(), 1);
        assert_eq!(hits(&c, "hello"), 1);
        assert!(get(&c, "nope").unwrap().is_none());
    }

    #[test]
    fn failure_rolls_back_everything() {
        let mut c = conn();
        let mut d = doc(1, "hello world");
        d.segments[1].id = d.segments[0].id.clone(); // duplicate primary key
        assert!(save_completed(&mut c, &session(1), &d).is_err());
        assert_eq!(rows(&c, "capture_sessions"), 0);
        assert_eq!(rows(&c, "transcripts"), 0);
        assert_eq!(rows(&c, "transcript_segments"), 0);
        assert_eq!(hits(&c, "hello"), 0);
    }

    #[test]
    fn edit_updates_display_text_and_index() {
        let mut c = conn();
        save_completed(&mut c, &session(1), &doc(1, "alpha beta")).unwrap();
        update_edited_text(&mut c, "t1", Some("gamma delta")).unwrap();
        assert_eq!(hits(&c, "alpha"), 0);
        assert_eq!(hits(&c, "gamma"), 1);
        assert_eq!(
            get(&c, "t1").unwrap().unwrap().edited_text.as_deref(),
            Some("gamma delta")
        );
        update_edited_text(&mut c, "t1", None).unwrap();
        assert_eq!(hits(&c, "alpha"), 1);
        assert_eq!(hits(&c, "gamma"), 0);
        assert!(update_edited_text(&mut c, "missing", Some("x")).is_err());
    }

    #[test]
    fn delete_removes_rows_and_index() {
        let mut c = conn();
        save_completed(&mut c, &session(1), &doc(1, "alpha")).unwrap();
        save_completed(&mut c, &session(2), &doc(2, "beta")).unwrap();
        assert!(delete_session(&mut c, "s1").unwrap());
        assert!(!delete_session(&mut c, "s1").unwrap());
        assert_eq!(count(&c).unwrap(), 1);
        assert_eq!(rows(&c, "transcript_segments"), 2);
        assert_eq!(hits(&c, "alpha"), 0);
        assert_eq!(hits(&c, "beta"), 1);
    }

    #[test]
    fn delete_also_removes_ai_results_of_its_transcripts() {
        let mut c = conn();
        save_completed(&mut c, &session(1), &doc(1, "alpha")).unwrap();
        save_completed(&mut c, &session(2), &doc(2, "beta")).unwrap();
        for t in ["t1", "t2"] {
            crate::repo::notes::insert(
                &c,
                &crate::repo::notes::AiResultRow {
                    id: format!("ai-{t}"),
                    source_type: "transcript".into(),
                    source_id: t.into(),
                    action: "summarize".into(),
                    prompt_template: "v1".into(),
                    instructions: None,
                    provider_id: "p".into(),
                    model_id: "m".into(),
                    processing_location: "local".into(),
                    output_text: "out".into(),
                    input_tokens: None,
                    output_tokens: None,
                    created_at: String::new(),
                },
            )
            .unwrap();
        }
        delete_session(&mut c, "s1").unwrap();
        assert_eq!(rows(&c, "ai_results"), 1, "only s2's result is left");
    }

    #[test]
    fn pagination_newest_first() {
        let mut c = conn();
        for n in 1..=25 {
            save_completed(&mut c, &session(n), &doc(n, &format!("text {n}"))).unwrap();
        }
        let p1 = list(
            &c,
            Page {
                limit: 10,
                offset: 0,
            },
        )
        .unwrap();
        let p2 = list(
            &c,
            Page {
                limit: 10,
                offset: 10,
            },
        )
        .unwrap();
        let p3 = list(
            &c,
            Page {
                limit: 10,
                offset: 20,
            },
        )
        .unwrap();
        assert_eq!((p1.len(), p2.len(), p3.len()), (10, 10, 5));
        assert_eq!(p1[0].session_id, "s25");
        assert_eq!(p3[4].session_id, "s1");
        assert_eq!(p1[0].duration_ms, Some(1500));
        assert_eq!(p1[0].mode, CaptureMode::Dictation);
    }

    #[test]
    fn preview_truncates_on_char_boundary() {
        let mut c = conn();
        let long = "\u{e9}".repeat(300);
        save_completed(&mut c, &session(1), &doc(1, &long)).unwrap();
        let items = list(
            &c,
            Page {
                limit: 5,
                offset: 0,
            },
        )
        .unwrap();
        assert_eq!(items[0].preview.chars().count(), PREVIEW_CHARS);
        assert_eq!(preview("h\u{e9}llo", 2), "h\u{e9}");
        assert_eq!(preview("hi", 10), "hi");
    }

    #[test]
    fn limit_is_clamped() {
        let mut c = conn();
        for n in 1..=3 {
            save_completed(&mut c, &session(n), &doc(n, "x")).unwrap();
        }
        assert_eq!(
            list(
                &c,
                Page {
                    limit: 0,
                    offset: 0
                }
            )
            .unwrap()
            .len(),
            1
        );
        assert_eq!(
            list(
                &c,
                Page {
                    limit: 9999,
                    offset: 0
                }
            )
            .unwrap()
            .len(),
            3
        );
    }
}
