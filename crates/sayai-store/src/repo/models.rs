//! `model_installs` and `model_benchmarks` repository. The active model is
//! not stored here (the table has no such column); it lives in `AppSettings`.

use rusqlite::{Connection, OptionalExtension, Row};
use sayai_core::error::{ErrorCode, SayAIError};
use serde::{Deserialize, Serialize};

use crate::db::db_err;

/// Allowed values of `model_installs.status`.
pub const STATUSES: [&str; 3] = ["installed", "missing", "incompatible"];

/// One row of `model_installs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModelRow {
    pub artifact_id: String,
    pub catalogue_version: String,
    pub runtime_id: String,
    pub file_path: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub status: String,
    pub installed_at: String,
    pub last_verified_at: Option<String>,
}

/// One row of `model_benchmarks`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkRow {
    pub id: String,
    pub artifact_id: String,
    pub backend: String,
    pub audio_ms: i64,
    pub load_ms: i64,
    pub process_ms: i64,
    pub rtf: f64,
    pub peak_rss_bytes: Option<i64>,
    pub measured_at: String,
}

const COLS: &str = "artifact_id, catalogue_version, runtime_id, file_path, size_bytes, sha256, \
                    status, installed_at, last_verified_at";

fn to_row(r: &Row<'_>) -> rusqlite::Result<InstalledModelRow> {
    Ok(InstalledModelRow {
        artifact_id: r.get(0)?,
        catalogue_version: r.get(1)?,
        runtime_id: r.get(2)?,
        file_path: r.get(3)?,
        size_bytes: r.get(4)?,
        sha256: r.get(5)?,
        status: r.get(6)?,
        installed_at: r.get(7)?,
        last_verified_at: r.get(8)?,
    })
}

fn check_status(status: &str) -> Result<(), SayAIError> {
    if STATUSES.contains(&status) {
        Ok(())
    } else {
        Err(SayAIError::new(
            ErrorCode::Internal,
            "unknown model install status",
        ))
    }
}

/// Record a model install. Call only after a verified download; replaces any
/// existing row for the same artifact. `installed_at` on `row` is ignored.
pub fn insert(conn: &Connection, row: &InstalledModelRow) -> Result<(), SayAIError> {
    check_status(&row.status)?;
    conn.execute(
        "INSERT INTO model_installs (artifact_id, catalogue_version, runtime_id, file_path,
            size_bytes, sha256, status, installed_at, last_verified_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7,
            strftime('%Y-%m-%dT%H:%M:%fZ','now'),
            strftime('%Y-%m-%dT%H:%M:%fZ','now'))
         ON CONFLICT(artifact_id) DO UPDATE SET
            catalogue_version = excluded.catalogue_version,
            runtime_id = excluded.runtime_id, file_path = excluded.file_path,
            size_bytes = excluded.size_bytes, sha256 = excluded.sha256,
            status = excluded.status, installed_at = excluded.installed_at,
            last_verified_at = excluded.last_verified_at",
        (
            &row.artifact_id,
            &row.catalogue_version,
            &row.runtime_id,
            &row.file_path,
            row.size_bytes,
            &row.sha256,
            &row.status,
        ),
    )
    .map_err(|e| db_err("could not record model install", &e))?;
    Ok(())
}

/// Fetch one install.
pub fn get(conn: &Connection, artifact_id: &str) -> Result<Option<InstalledModelRow>, SayAIError> {
    conn.query_row(
        &format!("SELECT {COLS} FROM model_installs WHERE artifact_id = ?1"),
        [artifact_id],
        to_row,
    )
    .optional()
    .map_err(|e| db_err("could not read model install", &e))
}

/// All installs ordered by artifact id.
pub fn list(conn: &Connection) -> Result<Vec<InstalledModelRow>, SayAIError> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {COLS} FROM model_installs ORDER BY artifact_id"
        ))
        .map_err(|e| db_err("could not list model installs", &e))?;
    let rows = stmt
        .query_map([], to_row)
        .map_err(|e| db_err("could not list model installs", &e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| db_err("could not list model installs", &e))
}

/// Change status and stamp `last_verified_at`. Unknown artifact -> `Internal`.
pub fn set_status(conn: &Connection, artifact_id: &str, status: &str) -> Result<(), SayAIError> {
    check_status(status)?;
    let n = conn
        .execute(
            "UPDATE model_installs SET status = ?2,
                last_verified_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE artifact_id = ?1",
            (artifact_id, status),
        )
        .map_err(|e| db_err("could not update model status", &e))?;
    if n == 0 {
        return Err(SayAIError::new(
            ErrorCode::Internal,
            "model install not found",
        ));
    }
    Ok(())
}

/// Delete an install (its benchmarks cascade); returns whether a row existed.
pub fn delete(conn: &Connection, artifact_id: &str) -> Result<bool, SayAIError> {
    let n = conn
        .execute(
            "DELETE FROM model_installs WHERE artifact_id = ?1",
            [artifact_id],
        )
        .map_err(|e| db_err("could not delete model install", &e))?;
    Ok(n > 0)
}

/// Store a benchmark result; `measured_at` on `row` is ignored.
pub fn insert_benchmark(conn: &Connection, row: &BenchmarkRow) -> Result<(), SayAIError> {
    conn.execute(
        "INSERT INTO model_benchmarks (id, artifact_id, backend, audio_ms, load_ms,
            process_ms, rtf, peak_rss_bytes, measured_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        (
            &row.id,
            &row.artifact_id,
            &row.backend,
            row.audio_ms,
            row.load_ms,
            row.process_ms,
            row.rtf,
            row.peak_rss_bytes,
        ),
    )
    .map_err(|e| db_err("could not record benchmark", &e))?;
    Ok(())
}

/// Most recent benchmark for an artifact.
pub fn latest_benchmark(
    conn: &Connection,
    artifact_id: &str,
) -> Result<Option<BenchmarkRow>, SayAIError> {
    conn.query_row(
        "SELECT id, artifact_id, backend, audio_ms, load_ms, process_ms, rtf,
                peak_rss_bytes, measured_at
         FROM model_benchmarks WHERE artifact_id = ?1
         ORDER BY measured_at DESC, rowid DESC LIMIT 1",
        [artifact_id],
        |r| {
            Ok(BenchmarkRow {
                id: r.get(0)?,
                artifact_id: r.get(1)?,
                backend: r.get(2)?,
                audio_ms: r.get(3)?,
                load_ms: r.get(4)?,
                process_ms: r.get(5)?,
                rtf: r.get(6)?,
                peak_rss_bytes: r.get(7)?,
                measured_at: r.get(8)?,
            })
        },
    )
    .optional()
    .map_err(|e| db_err("could not read benchmark", &e))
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

    fn model(id: &str) -> InstalledModelRow {
        InstalledModelRow {
            artifact_id: id.into(),
            catalogue_version: "1".into(),
            runtime_id: "whisper.cpp".into(),
            file_path: format!("C:\\Models\\{id}.bin"),
            size_bytes: 1234,
            sha256: "ab".repeat(32),
            status: "installed".into(),
            installed_at: String::new(),
            last_verified_at: None,
        }
    }

    fn bench(id: &str, artifact: &str) -> BenchmarkRow {
        BenchmarkRow {
            id: id.into(),
            artifact_id: artifact.into(),
            backend: "cpu".into(),
            audio_ms: 10_000,
            load_ms: 500,
            process_ms: 2_000,
            rtf: 0.2,
            peak_rss_bytes: None,
            measured_at: String::new(),
        }
    }

    #[test]
    fn repo_models_insert_get_list() {
        let c = conn();
        insert(&c, &model("b")).unwrap();
        insert(&c, &model("a")).unwrap();
        let got = get(&c, "a").unwrap().unwrap();
        assert_eq!(got.size_bytes, 1234);
        assert!(!got.installed_at.is_empty());
        let ids: Vec<_> = list(&c)
            .unwrap()
            .into_iter()
            .map(|m| m.artifact_id)
            .collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(get(&c, "zzz").unwrap(), None);
    }

    #[test]
    fn repo_models_reinsert_replaces() {
        let c = conn();
        insert(&c, &model("a")).unwrap();
        let mut m = model("a");
        m.size_bytes = 99;
        insert(&c, &m).unwrap();
        assert_eq!(list(&c).unwrap().len(), 1);
        assert_eq!(get(&c, "a").unwrap().unwrap().size_bytes, 99);
    }

    #[test]
    fn repo_models_set_status() {
        let c = conn();
        insert(&c, &model("a")).unwrap();
        set_status(&c, "a", "missing").unwrap();
        let m = get(&c, "a").unwrap().unwrap();
        assert_eq!(m.status, "missing");
        assert!(m.last_verified_at.is_some());
        let err = set_status(&c, "a", "bogus").unwrap_err();
        assert_eq!(err.code, ErrorCode::Internal);
        let err = set_status(&c, "nope", "missing").unwrap_err();
        assert_eq!(err.code, ErrorCode::Internal);
        let mut bad = model("x");
        bad.status = "bogus".into();
        assert!(insert(&c, &bad).is_err());
    }

    #[test]
    fn repo_models_delete_cascades_benchmarks() {
        let c = conn();
        insert(&c, &model("a")).unwrap();
        insert_benchmark(&c, &bench("1", "a")).unwrap();
        assert!(latest_benchmark(&c, "a").unwrap().is_some());
        assert!(delete(&c, "a").unwrap());
        assert!(!delete(&c, "a").unwrap());
        assert_eq!(latest_benchmark(&c, "a").unwrap(), None);
    }

    #[test]
    fn repo_models_benchmark_latest_and_fk() {
        let c = conn();
        insert(&c, &model("a")).unwrap();
        insert_benchmark(&c, &bench("1", "a")).unwrap();
        let mut second = bench("2", "a");
        second.peak_rss_bytes = Some(7);
        insert_benchmark(&c, &second).unwrap();
        assert_eq!(latest_benchmark(&c, "a").unwrap().unwrap().id, "2");
        let err = insert_benchmark(&c, &bench("3", "ghost")).unwrap_err();
        assert_eq!(err.code, ErrorCode::DbError);
    }
}
