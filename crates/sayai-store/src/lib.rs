//! SQLite persistence and migrations.

pub mod db;
pub mod migrate;
pub mod repo;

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
