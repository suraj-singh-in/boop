//! Pure SayAI domain logic: no I/O, no OS calls, no network.

// serde, serde_json and ts-rs are declared up front so worker tasks never add dependencies;
// these anchors go away once T-010 uses them.
use serde as _;
use serde_json as _;
use ts_rs as _;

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
