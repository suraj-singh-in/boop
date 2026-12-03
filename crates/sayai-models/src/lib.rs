//! Model catalogue, downloads and verification.

pub mod download;
pub mod preflight;

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-models";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }
}
