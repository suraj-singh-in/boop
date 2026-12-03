//! Pure SayAI domain logic: no I/O, no OS calls, no network.

pub mod catalogue;
pub mod domain;
pub mod error;
pub mod hotkey;
pub mod settings;

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-core";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }
}
