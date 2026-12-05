//! Speech-to-text providers (local whisper and OpenAI-compatible).

pub mod contract_tests;
pub mod device;
pub mod mock;
pub mod openai_compat;
#[cfg(feature = "parakeet")]
pub mod parakeet;
pub mod provider;
pub mod registry;
pub mod tuning;
#[cfg(feature = "whisper")]
pub mod whisper_local;

pub use mock::MockSttProvider;
pub use provider::{SpeechCapabilities, SpeechProvider, TranscribeRequest};
pub use registry::ProviderRegistry;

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
