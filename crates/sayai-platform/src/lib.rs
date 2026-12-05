//! OS integration: hotkeys, text insertion, hardware probe.

pub mod control;
pub mod hardware;
pub mod hotkey;
pub mod insertion;
pub mod permissions;
pub mod secrets;
pub mod window;

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-platform";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }
}
