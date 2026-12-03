//! Schema tests: tables, indexes, FTS5, constraints and foreign keys.

use rusqlite::Connection;

use crate::db::open_in_memory;
use crate::migrate::{current_version, migrate, MIGRATIONS};

fn fresh() -> Connection {
    let mut conn = open_in_memory().expect("open");
    migrate(&mut conn, MIGRATIONS).expect("migrate");
    conn
}

fn names(conn: &Connection, sql: &str) -> Vec<String> {
    let mut stmt = conn.prepare(sql).expect("prepare");
    stmt.query_map([], |r| r.get::<_, String>(0))
        .expect("query")
        .map(|r| r.expect("row"))
        .collect()
}

fn columns(conn: &Connection, table: &str) -> Vec<String> {
    names(
        conn,
        &format!("SELECT name FROM pragma_table_info('{table}')"),
    )
}

const SESSION: &str = "INSERT INTO capture_sessions (id, mode, status, started_at, provider_id, processing_location) \
     VALUES ('s1','dictation','done','2026-01-01T00:00:00Z','whisper-local','local')";
const TRANSCRIPT: &str = "INSERT INTO transcripts (id, session_id, raw_text, normalized_text, word_count, created_at, updated_at) \
     VALUES ('t1','s1','hello world','Hello world.',2,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')";
const INSTALL: &str = "INSERT INTO model_installs (artifact_id, catalogue_version, runtime_id, file_path, size_bytes, sha256, status, installed_at) \
     VALUES ('a','1','whisper.cpp','/m',1,'x','installed','t')";
const BENCH: &str = "INSERT INTO model_benchmarks (id, artifact_id, backend, audio_ms, load_ms, process_ms, rtf, measured_at) \
     VALUES ('b','a','cpu',1000,10,500,0.5,'t')";

#[test]
fn schema_reaches_version_5_and_is_idempotent() {
    let mut conn = open_in_memory().expect("open");
    assert_eq!(current_version(&conn).expect("v"), 0);
    assert_eq!(migrate(&mut conn, MIGRATIONS).expect("m1"), 5);
    assert_eq!(migrate(&mut conn, MIGRATIONS).expect("m2"), 5);
    assert_eq!(current_version(&conn).expect("v"), 5);
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
        .expect("count");
    assert_eq!(n, 5);
}

#[test]
fn schema_tables_and_columns_exist() {
    let conn = fresh();
    let expected: &[(&str, &[&str])] = &[
        ("schema_migrations", &["version", "name", "applied_at"]),
        ("app_settings", &["key", "value_json", "updated_at"]),
        (
            "provider_configs",
            &[
                "id",
                "provider_type",
                "kind",
                "display_name",
                "config_json",
                "secret_ref",
                "is_enabled",
                "created_at",
                "updated_at",
            ],
        ),
        (
            "model_installs",
            &[
                "artifact_id",
                "catalogue_version",
                "runtime_id",
                "file_path",
                "size_bytes",
                "sha256",
                "status",
                "installed_at",
                "last_verified_at",
            ],
        ),
        (
            "model_benchmarks",
            &[
                "id",
                "artifact_id",
                "backend",
                "audio_ms",
                "load_ms",
                "process_ms",
                "rtf",
                "peak_rss_bytes",
                "measured_at",
            ],
        ),
        (
            "download_jobs",
            &[
                "id",
                "artifact_id",
                "destination_root",
                "state",
                "bytes_downloaded",
                "total_bytes",
                "etag",
                "error_code",
                "created_at",
                "updated_at",
            ],
        ),
        (
            "capture_sessions",
            &[
                "id",
                "mode",
                "status",
                "started_at",
                "ended_at",
                "input_device_name",
                "provider_id",
                "model_id",
                "processing_location",
                "language",
                "duration_ms",
                "insertion_outcome",
                "target_app",
                "audio_file_path",
            ],
        ),
        (
            "transcripts",
            &[
                "id",
                "session_id",
                "raw_text",
                "normalized_text",
                "polished_text",
                "edited_text",
                "word_count",
                "created_at",
                "updated_at",
            ],
        ),
        (
            "transcript_segments",
            &[
                "id",
                "transcript_id",
                "sequence",
                "text",
                "start_ms",
                "end_ms",
                "speaker_id",
                "is_final",
            ],
        ),
        (
            "notes",
            &[
                "id",
                "session_id",
                "title",
                "body_markdown",
                "transcript_id",
                "created_at",
                "updated_at",
            ],
        ),
        (
            "ai_results",
            &[
                "id",
                "source_type",
                "source_id",
                "action",
                "prompt_template",
                "instructions",
                "provider_id",
                "model_id",
                "processing_location",
                "output_text",
                "input_tokens",
                "output_tokens",
                "created_at",
            ],
        ),
        ("search_index", &["kind", "ref_id", "title", "body"]),
    ];
    let tables = names(&conn, "SELECT name FROM sqlite_master WHERE type='table'");
    for (table, cols) in expected {
        assert!(tables.iter().any(|t| t == table), "missing table {table}");
        let mut want: Vec<String> = cols.iter().map(|c| (*c).to_string()).collect();
        want.sort();
        let mut got = columns(&conn, table);
        got.sort();
        assert_eq!(got, want, "columns of {table}");
    }
}

#[test]
fn schema_indexes_exist() {
    let conn = fresh();
    let idx = names(&conn, "SELECT name FROM sqlite_master WHERE type='index'");
    for name in [
        "idx_capture_sessions_started",
        "idx_capture_sessions_mode_started",
        "idx_transcripts_session",
        "idx_transcript_segments_transcript_seq",
        "idx_notes_updated",
        "idx_ai_results_source",
        "idx_download_jobs_state",
    ] {
        assert!(idx.iter().any(|i| i == name), "missing index {name}");
    }
}

#[test]
fn schema_fts5_insert_and_match() {
    let conn = fresh();
    conn.execute(
        "INSERT INTO search_index (kind, ref_id, title, body) VALUES ('transcript','t1','Standup','Hello wonderful cafe\u{301} world')",
        [],
    )
    .expect("insert");
    conn.execute(
        "INSERT INTO search_index (kind, ref_id, title, body) VALUES ('note','n1','Groceries','milk and eggs')",
        [],
    )
    .expect("insert");
    let hit = |q: &str| -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT ref_id FROM search_index WHERE search_index MATCH ?1 ORDER BY bm25(search_index)")
            .expect("prepare");
        stmt.query_map([q], |r| r.get::<_, String>(0))
            .expect("query")
            .map(|r| r.expect("row"))
            .collect()
    };
    assert_eq!(hit("wonder*"), vec!["t1"]);
    assert_eq!(hit("cafe"), vec!["t1"], "diacritics removed");
    assert_eq!(hit("title:groceries"), vec!["n1"]);
    assert!(hit("absent").is_empty());
}

#[test]
fn schema_check_constraints_reject_bad_values() {
    let conn = fresh();
    let bad = [
        "INSERT INTO provider_configs (id, provider_type, kind, display_name, config_json, created_at, updated_at) \
         VALUES ('p','video','k','n','{}','t','t')",
        "INSERT INTO model_installs (artifact_id, catalogue_version, runtime_id, file_path, size_bytes, sha256, status, installed_at) \
         VALUES ('a','1','whisper.cpp','/m',1,'x','bogus','t')",
        "INSERT INTO capture_sessions (id, mode, status, started_at, provider_id, processing_location) \
         VALUES ('s','dictation','done','t','p','mars')",
        "INSERT INTO ai_results (id, source_type, source_id, action, prompt_template, provider_id, model_id, processing_location, output_text, created_at) \
         VALUES ('r','audio','x','cleanup','c@1','p','m','local','o','t')",
    ];
    for sql in bad {
        assert!(conn.execute(sql, []).is_err(), "should reject: {sql}");
    }
    // Valid rows pass, proving the rejections come from the CHECKs.
    conn.execute(SESSION, []).expect("valid session");
    conn.execute(INSTALL, []).expect("valid install");
}

#[test]
fn schema_foreign_keys_enforced_with_documented_actions() {
    let conn = fresh();
    assert!(
        conn.execute(TRANSCRIPT, []).is_err(),
        "transcript without session"
    );

    conn.execute(SESSION, []).expect("session");
    conn.execute(TRANSCRIPT, []).expect("transcript");
    conn.execute(
        "INSERT INTO transcript_segments (id, transcript_id, sequence, text) VALUES ('g1','t1',0,'hello')",
        [],
    )
    .expect("segment");
    conn.execute(
        "INSERT INTO notes (id, session_id, title, transcript_id, created_at, updated_at) \
         VALUES ('n1','s1','Note','t1','t','t')",
        [],
    )
    .expect("note");
    assert!(conn
        .execute(
            "INSERT INTO notes (id, session_id, title, created_at, updated_at) VALUES ('n2','nope','x','t','t')",
            [],
        )
        .is_err());

    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).expect("count") };

    // Deleting the session cascades to transcripts/segments; the note survives with NULLs.
    conn.execute("DELETE FROM capture_sessions WHERE id='s1'", [])
        .expect("delete");
    assert_eq!(count("SELECT COUNT(*) FROM transcripts"), 0);
    assert_eq!(count("SELECT COUNT(*) FROM transcript_segments"), 0);
    assert_eq!(count("SELECT COUNT(*) FROM notes"), 1);
    assert_eq!(
        count("SELECT COUNT(*) FROM notes WHERE session_id IS NULL AND transcript_id IS NULL"),
        1
    );
}

#[test]
fn schema_benchmarks_cascade_with_model_install() {
    let conn = fresh();
    assert!(
        conn.execute(BENCH, []).is_err(),
        "benchmark without install"
    );
    conn.execute(INSTALL, []).expect("install");
    conn.execute(BENCH, []).expect("bench");
    conn.execute("DELETE FROM model_installs WHERE artifact_id='a'", [])
        .expect("delete");
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM model_benchmarks", [], |r| r.get(0))
        .expect("count");
    assert_eq!(n, 0);
}
