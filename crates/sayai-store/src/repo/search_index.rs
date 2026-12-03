//! Maintains the `search_index` FTS5 table. There are no triggers (DATA_MODEL): every
//! repository that changes searchable text calls these in the SAME transaction.

use rusqlite::Connection;
use sayai_core::error::SayAIError;

use crate::db::db_err;

/// What a search hit points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexKind {
    Transcript,
    Note,
}

impl IndexKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Transcript => "transcript",
            Self::Note => "note",
        }
    }
}

/// Replaces the index entry for (`kind`, `ref_id`).
pub fn upsert(
    conn: &Connection,
    kind: IndexKind,
    ref_id: &str,
    title: &str,
    body: &str,
) -> Result<(), SayAIError> {
    remove(conn, kind, ref_id)?;
    conn.execute(
        "INSERT INTO search_index (kind, ref_id, title, body) VALUES (?1, ?2, ?3, ?4)",
        (kind.as_str(), ref_id, title, body),
    )
    .map_err(|e| db_err("could not update the search index", &e))?;
    Ok(())
}

/// Removes the index entry for (`kind`, `ref_id`), if any.
pub fn remove(conn: &Connection, kind: IndexKind, ref_id: &str) -> Result<(), SayAIError> {
    conn.execute(
        "DELETE FROM search_index WHERE kind = ?1 AND ref_id = ?2",
        (kind.as_str(), ref_id),
    )
    .map_err(|e| db_err("could not update the search index", &e))?;
    Ok(())
}

#[cfg(test)]
mod search_index_tests {
    use super::*;

    fn conn() -> Connection {
        let mut c = crate::db::open_in_memory().unwrap();
        crate::migrate::migrate(&mut c, crate::migrate::MIGRATIONS).unwrap();
        c
    }

    fn hits(c: &Connection, q: &str) -> i64 {
        c.query_row(
            "SELECT count(*) FROM search_index WHERE search_index MATCH ?1",
            [q],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn upsert_replaces_and_remove_deletes() {
        let c = conn();
        upsert(&c, IndexKind::Note, "n1", "Groceries", "milk eggs").unwrap();
        upsert(&c, IndexKind::Note, "n1", "Groceries", "bread").unwrap();
        assert_eq!(hits(&c, "milk"), 0, "old body replaced");
        assert_eq!(hits(&c, "bread"), 1);
        upsert(&c, IndexKind::Transcript, "n1", "", "bread rolls").unwrap();
        remove(&c, IndexKind::Note, "n1").unwrap();
        assert_eq!(hits(&c, "bread"), 1, "only the note entry removed");
    }
}
