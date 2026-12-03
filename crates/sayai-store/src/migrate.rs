//! Forward-only migration runner. Each migration runs in its own transaction
//! and is recorded in `schema_migrations` (see `docs/DATA_MODEL.md`).

use rusqlite::Connection;
use sayai_core::error::{ErrorCode, SayAIError};

use crate::db::db_err;

/// One embedded SQL migration.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// 1-based, contiguous version number.
    pub version: u32,
    /// File-style name, e.g. `0001_init`.
    pub name: &'static str,
    /// SQL batch to execute.
    pub sql: &'static str,
}

/// The app's migrations, in order.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_init",
        sql: include_str!("../migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        name: "0002_history",
        sql: include_str!("../migrations/0002_history.sql"),
    },
    Migration {
        version: 3,
        name: "0003_notes_ai",
        sql: include_str!("../migrations/0003_notes_ai.sql"),
    },
    Migration {
        version: 4,
        name: "0004_search",
        sql: include_str!("../migrations/0004_search.sql"),
    },
    Migration {
        version: 5,
        name: "0005_benchmarks",
        sql: include_str!("../migrations/0005_benchmarks.sql"),
    },
];

const CREATE_TABLE: &str = "CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL
)";

fn validate(migrations: &[Migration]) -> Result<(), SayAIError> {
    for (i, m) in migrations.iter().enumerate() {
        if u64::from(m.version) != (i as u64) + 1 {
            return Err(
                SayAIError::new(ErrorCode::DbError, "migration list is invalid")
                    .with_detail("version", m.version),
            );
        }
    }
    Ok(())
}

fn table_exists(conn: &Connection) -> Result<bool, SayAIError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_migrations')",
        [],
        |r| r.get::<_, bool>(0),
    )
    .map_err(|e| db_err("could not inspect database", &e))
}

/// Highest applied migration version (0 if none or no bookkeeping table yet).
/// Does not modify the database.
pub fn current_version(conn: &Connection) -> Result<u32, SayAIError> {
    if !table_exists(conn)? {
        return Ok(0);
    }
    conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get::<_, u32>(0),
    )
    .map_err(|e| db_err("could not read schema version", &e))
}

/// Apply all pending `migrations`; returns the resulting schema version.
pub fn migrate(conn: &mut Connection, migrations: &[Migration]) -> Result<u32, SayAIError> {
    validate(migrations)?;
    let app_version = migrations.last().map_or(0, |m| m.version);
    let db_version = current_version(conn)?;
    if db_version > app_version {
        return Err(SayAIError::new(
            ErrorCode::DbError,
            "This database was created by a newer SayAI. Update SayAI to open it.",
        )
        .with_detail("dbVersion", db_version)
        .with_detail("appVersion", app_version));
    }

    conn.execute_batch(CREATE_TABLE)
        .map_err(|e| db_err("could not create schema_migrations", &e))?;

    for m in migrations.iter().filter(|m| m.version > db_version) {
        let fail = |e: &rusqlite::Error| {
            SayAIError::new(
                ErrorCode::DbError,
                format!("migration {} ({}) failed: {e}", m.version, m.name),
            )
            .with_detail("version", m.version)
        };
        let tx = conn.transaction().map_err(|e| fail(&e))?;
        tx.execute_batch(m.sql).map_err(|e| fail(&e))?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at)
             VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
            rusqlite::params![m.version, m.name],
        )
        .map_err(|e| fail(&e))?;
        tx.commit().map_err(|e| fail(&e))?;
    }
    Ok(app_version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const M1: Migration = Migration {
        version: 1,
        name: "0001_a",
        sql: "CREATE TABLE a (id INTEGER PRIMARY KEY);",
    };
    const M2: Migration = Migration {
        version: 2,
        name: "0002_b",
        sql: "CREATE TABLE b (id INTEGER PRIMARY KEY);",
    };
    const BAD: Migration = Migration {
        version: 3,
        name: "0003_bad",
        sql: "CREATE TABLE c (id INTEGER); THIS IS NOT SQL;",
    };

    fn has_table(conn: &Connection, name: &str) -> bool {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name=?1)",
            [name],
            |r| r.get::<_, bool>(0),
        )
        .unwrap()
    }

    fn temp_path(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "sayai-migrate-{tag}-{}-{nanos}.db",
            std::process::id()
        ))
    }

    fn cleanup(path: &std::path::Path) {
        for suffix in ["", "-wal", "-shm"] {
            let mut p = path.as_os_str().to_owned();
            p.push(suffix);
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn fresh_db_applies_and_records() {
        let mut conn = db::open_in_memory().unwrap();
        assert_eq!(current_version(&conn).unwrap(), 0);
        assert_eq!(migrate(&mut conn, &[M1, M2]).unwrap(), 2);
        assert!(has_table(&conn, "a") && has_table(&conn, "b"));
        assert_eq!(current_version(&conn).unwrap(), 2);
        let (name, at): (String, String) = conn
            .query_row(
                "SELECT name, applied_at FROM schema_migrations WHERE version=2",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(name, "0002_b");
        assert!(at.ends_with('Z') && at.contains('T'));
    }

    #[test]
    fn rerun_is_noop() {
        let mut conn = db::open_in_memory().unwrap();
        migrate(&mut conn, &[M1, M2]).unwrap();
        assert_eq!(migrate(&mut conn, &[M1, M2]).unwrap(), 2);
        let n: u32 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn later_migration_applies_only_new() {
        let mut conn = db::open_in_memory().unwrap();
        migrate(&mut conn, &[M1]).unwrap();
        conn.execute("INSERT INTO a (id) VALUES (7)", []).unwrap();
        assert_eq!(migrate(&mut conn, &[M1, M2]).unwrap(), 2);
        let n: u32 = conn
            .query_row("SELECT COUNT(*) FROM a", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        assert!(has_table(&conn, "b"));
    }

    #[test]
    fn failing_migration_rolls_back() {
        let mut conn = db::open_in_memory().unwrap();
        let err = migrate(&mut conn, &[M1, M2, BAD]).unwrap_err();
        assert_eq!(err.code, ErrorCode::DbError);
        assert!(err.message.contains("migration 3"));
        assert_eq!(err.details.get("version"), Some(&3.into()));
        assert!(!has_table(&conn, "c"));
        assert_eq!(current_version(&conn).unwrap(), 2);
        assert!(has_table(&conn, "a") && has_table(&conn, "b"));
    }

    #[test]
    fn newer_database_is_refused_untouched() {
        let mut conn = db::open_in_memory().unwrap();
        migrate(&mut conn, &[M1, M2]).unwrap();
        let err = migrate(&mut conn, &[M1]).unwrap_err();
        assert_eq!(err.code, ErrorCode::DbError);
        assert!(err.message.contains("newer SayAI"));
        assert_eq!(err.details.get("dbVersion"), Some(&2.into()));
        assert_eq!(err.details.get("appVersion"), Some(&1.into()));
        assert_eq!(current_version(&conn).unwrap(), 2);
        assert!(has_table(&conn, "b"));
    }

    #[test]
    fn invalid_lists_rejected() {
        let mut conn = db::open_in_memory().unwrap();
        let starts_at_2 = [Migration { version: 2, ..M2 }];
        let gap = [M1, Migration { version: 3, ..M2 }];
        let dup = [M1, Migration { version: 1, ..M2 }];
        for list in [&starts_at_2[..], &gap[..], &dup[..]] {
            let err = migrate(&mut conn, list).unwrap_err();
            assert_eq!(err.code, ErrorCode::DbError);
            assert!(err.message.contains("migration list is invalid"));
        }
        assert!(!has_table(&conn, "a"));
    }

    #[test]
    fn app_migration_list_is_valid() {
        assert!(validate(MIGRATIONS).is_ok());
    }

    #[test]
    fn fts5_is_available() {
        let conn = db::open_in_memory().unwrap();
        conn.execute_batch("CREATE VIRTUAL TABLE t USING fts5(x);")
            .unwrap();
    }

    #[test]
    fn file_db_has_pragmas_and_persists() {
        let path = temp_path("file");
        {
            let mut conn = db::open(&path).unwrap();
            let mode: String = conn
                .query_row("PRAGMA journal_mode", [], |r| r.get(0))
                .unwrap();
            assert_eq!(mode.to_lowercase(), "wal");
            let fk: i64 = conn
                .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
                .unwrap();
            assert_eq!(fk, 1);
            let bt: i64 = conn
                .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
                .unwrap();
            assert_eq!(bt, 5000);
            migrate(&mut conn, &[M1, M2]).unwrap();
        }
        {
            let mut conn = db::open(&path).unwrap();
            assert_eq!(current_version(&conn).unwrap(), 2);
            assert_eq!(migrate(&mut conn, &[M1, M2]).unwrap(), 2);
        }
        cleanup(&path);
    }
}
