//! Speech provider contract (API_CONTRACTS §2.1). The registry and the shared
//! contract tests arrive with T-050; the trait and the mock come first because the
//! session coordinator (T-026) needs them.

use async_trait::async_trait;
use sayai_core::domain::{ProcessingLocation, TranscriptSegment};
use sayai_core::error::SayAIError;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpeechCapabilities {
    pub streaming: bool,
    pub partial_results: bool,
    pub word_timestamps: bool,
    pub language_detection: bool,
    pub diarization: bool,
    pub offline: bool,
    pub cancellation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TranscribeRequest {
    pub session_id: String,
    /// Mono samples at `sample_rate_hz`.
    pub audio: Vec<f32>,
    pub sample_rate_hz: u32,
    /// `None` = auto-detect if supported.
    pub language: Option<String>,
    /// Vocabulary hint (P1 dictionary).
    pub prompt: Option<String>,
    /// Chunk start within the session (notes).
    pub offset_ms: u64,
}

#[async_trait]
pub trait SpeechProvider: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    /// Localhost endpoints count as Local.
    fn location(&self) -> ProcessingLocation;
    fn capabilities(&self) -> SpeechCapabilities;
    async fn transcribe(
        &self,
        req: TranscribeRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<TranscriptSegment>, SayAIError>;
    /// Used by "Test connection".
    async fn health_check(&self) -> Result<(), SayAIError>;
    /// Compute backend of a loaded local model (e.g. `vulkan`, `cpu`); `None` for
    /// online providers or before the first transcription.
    fn runtime_backend(&self) -> Option<&'static str> {
        None
    }
}

/// Hinglish: Hindi and English mixed, written in Roman script the way people type it in
/// chats. Whisper has no such language code, so it is sent as Hindi with a Roman-script
/// example as the initial prompt, which steers the output away from Devanagari.
pub const HINGLISH: &str = "hinglish";
const HINGLISH_PROMPT: &str =
    "Haan, main kal office aa raha hoon. Meeting 3 baje hai, please slides ready rakhna. Thank you!";

/// Maps the Spoken-language setting to the request's `(language, prompt)`.
/// `None`/`auto` = let the model detect.
pub fn speech_language(setting: Option<&str>) -> (Option<String>, Option<String>) {
    match setting {
        None | Some("") | Some("auto") => (None, None),
        Some(HINGLISH) => (Some("hi".into()), Some(HINGLISH_PROMPT.into())),
        Some(code) => (Some(code.into()), None),
    }
}

#[cfg(test)]
mod language_tests {
    use super::*;

    #[test]
    fn hinglish_is_hindi_with_a_roman_script_prompt() {
        let (lang, prompt) = speech_language(Some("hinglish"));
        assert_eq!(lang.as_deref(), Some("hi"));
        let prompt = prompt.unwrap_or_default();
        assert!(prompt.is_ascii(), "prompt must be Roman script");
        assert!(prompt.contains("Haan"));
    }

    #[test]
    fn other_settings_pass_through() {
        assert_eq!(speech_language(None), (None, None));
        assert_eq!(speech_language(Some("auto")), (None, None));
        assert_eq!(speech_language(Some("hi")), (Some("hi".into()), None));
        assert_eq!(speech_language(Some("en")), (Some("en".into()), None));
    }
}
