//! Full-text search over `search_index` (HIST-01): quoted prefix terms, bm25 ranking.
//! Filters: `kind` only. A date range would need a join to `notes`/`transcripts` per kind
//! (the FTS table holds no dates), so it is intentionally left out.

use rusqlite::Connection;
use sayai_core::error::SayAIError;

use crate::db::db_err;
use crate::repo::search_index::IndexKind;

/// Turns user text into a safe FTS5 query: every whitespace-separated token becomes a
/// quoted prefix phrase (`"hel"*`), joined by spaces (implicit AND). Double quotes are
/// stripped so input can never close the phrase or inject operators. `None` if nothing
/// searchable remains.
pub fn fts_query(user: &str) -> Option<String> {
    let terms: Vec<String> = user
        .split_whitespace()
        .map(|t| t.replace('"', ""))
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}

/// Optional restrictions on a search.
#[derive(Debug, Clone, Copy, Default)]
pub struct SearchFilters {
    pub kind: Option<IndexKind>,
}

/// Pagination: `limit` is clamped to 1..=100.
#[derive(Debug, Clone, Copy)]
pub struct Page {
    pub limit: u32,
    pub offset: u32,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            limit: 50,
            offset: 0,
        }
    }
}

impl Page {
    fn clamped_limit(self) -> u32 {
        self.limit.clamp(1, 100)
    }
}

/// One search result. `snippet` is the body excerpt with matches wrapped in `[` `]`.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub kind: String,
    pub ref_id: String,
    pub title: String,
    pub snippet: String,
    /// bm25 score: lower is a better match.
    pub rank: f64,
}

/// Search notes and transcripts, best match first.
pub fn search(
    conn: &Connection,
    query: &str,
    filters: &SearchFilters,
    page: Page,
) -> Result<Vec<SearchHit>, SayAIError> {
    let Some(q) = fts_query(query) else {
        return Ok(vec![]);
    };
    let kind = filters.kind.map(IndexKind::as_str);
    let mut stmt = conn
        .prepare(
            "SELECT kind, ref_id, title, snippet(search_index, 3, '[', ']', '…', 12),
                    bm25(search_index)
             FROM search_index
             WHERE search_index MATCH ?1 AND (?2 IS NULL OR kind = ?2)
             ORDER BY bm25(search_index), rowid
             LIMIT ?3 OFFSET ?4",
        )
        .map_err(|e| db_err("could not search", &e))?;
    let hits = stmt
        .query_map((&q, kind, page.clamped_limit(), page.offset), |r| {
            Ok(SearchHit {
                kind: r.get(0)?,
                ref_id: r.get(1)?,
                title: r.get(2)?,
                snippet: r.get(3)?,
                rank: r.get(4)?,
            })
        })
        .map_err(|e| db_err("could not search", &e))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| db_err("could not search", &e))?;
    Ok(hits)
}

#[cfg(test)]
mod search_tests {
    use super::*;
    use crate::repo::search_index::upsert;

    fn conn() -> Connection {
        let mut c = crate::db::open_in_memory().unwrap();
        crate::migrate::migrate(&mut c, crate::migrate::MIGRATIONS).unwrap();
        c
    }

    fn ids(c: &Connection, q: &str) -> Vec<String> {
        search(c, q, &SearchFilters::default(), Page::default())
            .unwrap()
            .into_iter()
            .map(|h| h.ref_id)
            .collect()
    }

    #[test]
    fn search_fts_query_quotes_and_prefixes() {
        assert_eq!(fts_query("hel"), Some("\"hel\"*".into()));
        assert_eq!(
            fts_query("  hello   world "),
            Some("\"hello\"* \"world\"*".into())
        );
        assert_eq!(fts_query("a\"b"), Some("\"ab\"*".into()));
        assert_eq!(fts_query("   "), None);
        assert_eq!(fts_query(""), None);
        assert_eq!(fts_query("\"\" \""), None);
        assert_eq!(fts_query("a OR b"), Some("\"a\"* \"OR\"* \"b\"*".into()));
    }

    #[test]
    fn search_prefix_case_and_diacritics() {
        let c = conn();
        upsert(&c, IndexKind::Note, "n1", "Plan", "My dictation notes").unwrap();
        upsert(&c, IndexKind::Note, "n2", "Café", "menu").unwrap();
        assert_eq!(ids(&c, "dict"), ["n1"]);
        assert_eq!(ids(&c, "DICT"), ["n1"]);
        assert_eq!(ids(&c, "cafe"), ["n2"]);
        assert_eq!(ids(&c, "CAFÉ"), ["n2"]);
        assert!(ids(&c, "zzz").is_empty());
        assert!(ids(&c, "").is_empty());
    }

    #[test]
    fn search_multiple_terms_are_anded() {
        let c = conn();
        upsert(&c, IndexKind::Note, "n1", "", "red apple").unwrap();
        upsert(&c, IndexKind::Note, "n2", "", "red car").unwrap();
        assert_eq!(ids(&c, "red app"), ["n1"]);
    }

    #[test]
    fn search_ranks_title_and_body_hit_first() {
        let c = conn();
        upsert(&c, IndexKind::Note, "single", "Other", "budget review").unwrap();
        upsert(
            &c,
            IndexKind::Note,
            "double",
            "Budget",
            "budget budget review",
        )
        .unwrap();
        let hits = search(&c, "budget", &SearchFilters::default(), Page::default()).unwrap();
        assert_eq!(hits[0].ref_id, "double");
        assert_eq!(hits[1].ref_id, "single");
        assert!(hits[0].rank <= hits[1].rank);
        assert!(hits[0].snippet.contains("[budget]"));
    }

    #[test]
    fn search_kind_filter() {
        let c = conn();
        upsert(&c, IndexKind::Note, "n1", "", "hello there").unwrap();
        upsert(&c, IndexKind::Transcript, "t1", "", "hello again").unwrap();
        let run = |kind| {
            search(&c, "hello", &SearchFilters { kind }, Page::default())
                .unwrap()
                .into_iter()
                .map(|h| (h.kind, h.ref_id))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(None).len(), 2);
        assert_eq!(run(Some(IndexKind::Note)), [("note".into(), "n1".into())]);
        assert_eq!(
            run(Some(IndexKind::Transcript)),
            [("transcript".into(), "t1".into())]
        );
    }

    #[test]
    fn search_pagination_and_limit_clamp() {
        let c = conn();
        for i in 0..5 {
            upsert(&c, IndexKind::Note, &format!("n{i}"), "", "common word").unwrap();
        }
        let p = |limit, offset| {
            search(
                &c,
                "common",
                &SearchFilters::default(),
                Page { limit, offset },
            )
            .unwrap()
            .into_iter()
            .map(|h| h.ref_id)
            .collect::<Vec<_>>()
        };
        let all = p(100, 0);
        assert_eq!(all.len(), 5);
        assert_eq!(p(2, 0), all[0..2]);
        assert_eq!(p(2, 2), all[2..4]);
        assert_eq!(p(2, 4), all[4..5]);
        assert_eq!(p(0, 0).len(), 1, "limit 0 clamps to 1");
        assert!(p(2, 10).is_empty());
    }

    #[test]
    fn search_hostile_queries_never_error_or_broaden() {
        let c = conn();
        upsert(&c, IndexKind::Note, "n1", "title", "alpha beta").unwrap();
        upsert(&c, IndexKind::Note, "n2", "other", "gamma").unwrap();
        for q in [
            "\"",
            "\"\"",
            "NOT",
            "a OR b",
            "title:x",
            "(",
            ")",
            "-x",
            "*",
            "^",
            "NEAR(a b)",
            "alpha AND",
            "x*",
            "'; DROP TABLE notes;--",
            "{title}: alpha",
        ] {
            let r = search(&c, q, &SearchFilters::default(), Page::default());
            assert!(r.is_ok(), "query {q:?} errored: {r:?}");
        }
        // Operators are plain terms ANDed with the rest, so they narrow, never widen.
        assert!(ids(&c, "alpha OR gamma").is_empty());
        assert!(ids(&c, "alpha NOT beta").is_empty());
        assert!(ids(&c, "title:alpha").is_empty());
        assert_eq!(ids(&c, "alpha beta"), ["n1"]);
        assert!(ids(&c, "*").len() <= 2);
    }
}
