//! History retention: deletes old dictation sessions according to the user's policy.
//!
//! Reading of the rules (docs/DATA_MODEL.md "Retention rules"):
//! - Only `mode = 'dictation'` sessions are ever deleted. Notes, and note-mode capture
//!   sessions (which a note may reference), are never touched.
//! - `Forever` deletes nothing. `Days30` / `Days7` delete dictation sessions that started
//!   before `now - N days`.
//! - `None` means dictation history is not kept: on switching to it, all existing
//!   dictation sessions are removed (cutoff is the far future).
//! - Audio files are not deleted here; their paths are returned for the caller.

use rusqlite::Connection;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::settings::HistoryRetention;

use crate::db::db_err;
use crate::repo::history;

/// Sessions deleted per transaction, so a huge history never holds the write lock for long.
const BATCH: i64 = 500;
/// Cutoff used for `HistoryRetention::None`: later than any real timestamp.
const FAR_FUTURE: &str = "9999-12-31T23:59:59.999Z";

/// Outcome of one retention pass.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RetentionReport {
    pub sessions_deleted: u64,
    /// Retained audio files of the deleted sessions; the caller deletes them from disk.
    pub audio_paths: Vec<String>,
}

/// Sessions that started strictly before the returned `YYYY-MM-DDTHH:MM:SS.fffZ` timestamp
/// are expired. `Ok(None)` for `Forever`. The date arithmetic is done by SQLite.
pub fn cutoff(
    conn: &Connection,
    policy: HistoryRetention,
    now_iso: &str,
) -> Result<Option<String>, SayAIError> {
    let days: i64 = match policy {
        HistoryRetention::Forever => return Ok(None),
        HistoryRetention::None => return Ok(Some(FAR_FUTURE.to_string())),
        HistoryRetention::Days30 => 30,
        HistoryRetention::Days7 => 7,
    };
    let c: Option<String> = conn
        .query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, '-' || ?2 || ' days')",
            rusqlite::params![now_iso, days],
            |r| r.get(0),
        )
        .map_err(|e| db_err("could not compute the retention cutoff", &e))?;
    c.map(Some).ok_or_else(|| {
        SayAIError::new(ErrorCode::DbError, "invalid timestamp for retention cutoff")
    })
}

/// Deletes expired dictation sessions (with transcripts, index entries and AI results).
/// `now_iso` is the current UTC time, injected for tests. Idempotent.
pub fn apply_retention(
    conn: &mut Connection,
    policy: HistoryRetention,
    now_iso: &str,
) -> Result<RetentionReport, SayAIError> {
    let mut report = RetentionReport::default();
    let Some(limit) = cutoff(conn, policy, now_iso)? else {
        return Ok(report);
    };
    loop {
        let tx = conn
            .transaction()
            .map_err(|e| db_err("could not start transaction", &e))?;
        let batch: Vec<(String, Option<String>)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT id, audio_file_path FROM capture_sessions
                     WHERE mode = 'dictation' AND started_at < ?1
                     ORDER BY started_at LIMIT ?2",
                )
                .map_err(|e| db_err("could not read expired sessions", &e))?;
            let rows = stmt
                .query_map(rusqlite::params![limit, BATCH], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .map_err(|e| db_err("could not read expired sessions", &e))?;
            let mut v = Vec::new();
            for row in rows {
                v.push(row.map_err(|e| db_err("could not read expired sessions", &e))?);
            }
            v
        };
        if batch.is_empty() {
            return Ok(report);
        }
        for (id, audio) in batch {
            if history::delete_session_in(&tx, &id)? {
                report.sessions_deleted += 1;
                report.audio_paths.extend(audio.filter(|p| !p.is_empty()));
            }
        }
        tx.commit()
            .map_err(|e| db_err("could not commit retention batch", &e))?;
    }
}

#[cfg(test)]
mod retention_tests {
    use super::*;
    use sayai_core::domain::{CaptureMode, ProcessingLocation, TranscriptDocument};

    use crate::repo::history::{self, NewSession};

    const NOW: &str = "2026-12-04T12:00:00.000Z";

    fn conn() -> Connection {
        let mut c = crate::db::open_in_memory().unwrap();
        crate::migrate::migrate(&mut c, crate::migrate::MIGRATIONS).unwrap();
        c
    }

    fn ago(days: i64) -> String {
        let c = Connection::open_in_memory().unwrap();
        c.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, '-' || ?2 || ' days')",
            rusqlite::params![NOW, days],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn add(c: &mut Connection, id: &str, mode: CaptureMode, days: i64, text: &str) {
        let session = NewSession {
            id: format!("s-{id}"),
            mode,
            provider_id: "whisper".into(),
            processing_location: ProcessingLocation::Local,
            started_at: Some(ago(days)),
            ended_at: None,
            duration_ms: Some(1000),
            model_id: None,
            language: None,
            input_device_name: None,
            insertion_outcome: None,
            target_app: None,
        };
        let doc = TranscriptDocument {
            id: format!("t-{id}"),
            session_id: format!("s-{id}"),
            raw_text: text.into(),
            normalized_text: text.into(),
            polished_text: None,
            edited_text: None,
            language: None,
            segments: vec![],
            provider_id: "whisper".into(),
            model_id: None,
            processing_location: ProcessingLocation::Local,
            created_at: ago(days),
        };
        history::save_completed(c, &session, &doc).unwrap();
        c.execute(
            "UPDATE capture_sessions SET audio_file_path = ?2 WHERE id = ?1",
            rusqlite::params![format!("s-{id}"), format!("audio/{id}.wav")],
        )
        .unwrap();
    }

    /// Dictation sessions at 1, 6, 8, 29, 31, 400 days, a note-mode session 400 days old
    /// referenced by a note, plus an AI result on the 31-day transcript.
    fn setup() -> Connection {
        let mut c = conn();
        for d in [1, 6, 8, 29, 31, 400] {
            let text = format!("zebra{d} word");
            add(&mut c, &format!("d{d}"), CaptureMode::Dictation, d, &text);
        }
        add(&mut c, "note", CaptureMode::Note, 400, "notetext quokka");
        c.execute(
            "INSERT INTO notes (id, session_id, title, body_markdown, transcript_id, created_at, updated_at)
             VALUES ('n1', 's-note', 'Old note', 'body', 't-note', ?1, ?1)",
            [ago(400)],
        )
        .unwrap();
        c.execute(
            "INSERT INTO ai_results (id, source_type, source_id, action, prompt_template,
                provider_id, model_id, processing_location, output_text, created_at)
             VALUES ('a1', 'transcript', 't-d31', 'summary', 'p', 'x', 'm', 'local', 'out', ?1)",
            [ago(1)],
        )
        .unwrap();
        c
    }

    fn remaining(c: &Connection) -> Vec<String> {
        let mut stmt = c
            .prepare("SELECT id FROM capture_sessions WHERE mode='dictation' ORDER BY id")
            .unwrap();
        stmt.query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    fn count(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn assert_note_intact(c: &Connection) {
        assert_eq!(
            count(
                c,
                "SELECT count(*) FROM notes WHERE id='n1' AND session_id='s-note'
                 AND transcript_id='t-note' AND body_markdown='body'"
            ),
            1
        );
        assert_eq!(
            count(c, "SELECT count(*) FROM capture_sessions WHERE id='s-note'"),
            1
        );
        assert_eq!(
            count(c, "SELECT count(*) FROM transcripts WHERE id='t-note'"),
            1
        );
    }

    fn run(policy: HistoryRetention) -> (Connection, RetentionReport) {
        let mut c = setup();
        let r = apply_retention(&mut c, policy, NOW).unwrap();
        assert_note_intact(&c);
        (c, r)
    }

    #[test]
    fn days7_deletes_older_than_a_week() {
        let (c, r) = run(HistoryRetention::Days7);
        assert_eq!(remaining(&c), ["s-d1", "s-d6"]);
        assert_eq!(r.sessions_deleted, 4);
        let mut paths = r.audio_paths.clone();
        paths.sort();
        assert_eq!(
            paths,
            [
                "audio/d29.wav",
                "audio/d31.wav",
                "audio/d400.wav",
                "audio/d8.wav"
            ]
        );
    }

    #[test]
    fn days30_deletes_31_and_400() {
        let (c, r) = run(HistoryRetention::Days30);
        assert_eq!(remaining(&c), ["s-d1", "s-d29", "s-d6", "s-d8"]);
        assert_eq!(r.sessions_deleted, 2);
        assert_eq!(count(&c, "SELECT count(*) FROM ai_results"), 0);
    }

    #[test]
    fn forever_deletes_nothing() {
        let (c, r) = run(HistoryRetention::Forever);
        assert_eq!(remaining(&c).len(), 6);
        assert_eq!(r, RetentionReport::default());
        assert_eq!(count(&c, "SELECT count(*) FROM ai_results"), 1);
    }

    #[test]
    fn none_deletes_all_dictation_but_not_notes() {
        let (c, r) = run(HistoryRetention::None);
        assert!(remaining(&c).is_empty());
        assert_eq!(r.sessions_deleted, 6);
        assert_eq!(r.audio_paths.len(), 6);
    }

    #[test]
    fn fts_rows_are_removed_only_for_deleted() {
        let (c, _) = run(HistoryRetention::Days30);
        let hits = |q: &str| -> i64 {
            c.query_row(
                "SELECT count(*) FROM search_index WHERE search_index MATCH ?1",
                [q],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(hits("zebra31"), 0);
        assert_eq!(hits("zebra400"), 0);
        assert_eq!(hits("zebra29"), 1);
        assert_eq!(hits("quokka"), 1);
    }

    #[test]
    fn running_twice_is_idempotent() {
        let mut c = setup();
        let first = apply_retention(&mut c, HistoryRetention::Days7, NOW).unwrap();
        assert_eq!(first.sessions_deleted, 4);
        let second = apply_retention(&mut c, HistoryRetention::Days7, NOW).unwrap();
        assert_eq!(second, RetentionReport::default());
        assert_eq!(remaining(&c), ["s-d1", "s-d6"]);
    }

    #[test]
    fn invalid_now_is_an_error() {
        let mut c = conn();
        assert!(apply_retention(&mut c, HistoryRetention::Days7, "garbage").is_err());
    }
}
