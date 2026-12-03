//! Opening SQLite connections with the pragmas from `docs/DATA_MODEL.md`.

use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;
use sayai_core::error::{ErrorCode, SayAIError};

/// Map a rusqlite error to a `DbError` with a fixed context prefix.
pub(crate) fn db_err(context: &str, err: &rusqlite::Error) -> SayAIError {
    SayAIError::new(ErrorCode::DbError, format!("{context}: {err}"))
}

fn configure(conn: &Connection) -> Result<(), SayAIError> {
    conn.busy_timeout(Duration::from_millis(5000))
        .map_err(|e| db_err("could not set busy timeout", &e))?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| db_err("could not enable foreign keys", &e))?;
    // journal_mode returns a row, so it must be read back.
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0))
        .map_err(|e| db_err("could not enable WAL", &e))?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .map_err(|e| db_err("could not set synchronous mode", &e))?;
    Ok(())
}

/// Open (creating if needed) the database file with the standard pragmas.
pub fn open(path: &Path) -> Result<Connection, SayAIError> {
    let conn = Connection::open(path).map_err(|e| db_err("could not open database", &e))?;
    configure(&conn)?;
    Ok(conn)
}

/// Open a private in-memory database with the standard pragmas (for tests).
pub fn open_in_memory() -> Result<Connection, SayAIError> {
    let conn = Connection::open_in_memory().map_err(|e| db_err("could not open database", &e))?;
    configure(&conn)?;
    Ok(conn)
}
