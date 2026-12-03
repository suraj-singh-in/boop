//! SQLite persistence and migrations.

pub mod db;
pub mod migrate;
pub mod repo;
pub mod retention;

/// Re-exported so callers can hold a connection without depending on rusqlite.
pub use rusqlite::types as rusqlite_types;
pub use rusqlite::Connection;

#[cfg(test)]
mod schema_tests;

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-store";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }
}
