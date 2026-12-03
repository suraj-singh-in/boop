//! AI providers for polish and notes actions.

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-ai";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }
}
