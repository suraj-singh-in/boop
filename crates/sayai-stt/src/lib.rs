//! Speech-to-text providers (local whisper and OpenAI-compatible).

pub mod mock;
pub mod provider;

pub use mock::MockSttProvider;
pub use provider::{SpeechCapabilities, SpeechProvider, TranscribeRequest};

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-stt";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }
}
