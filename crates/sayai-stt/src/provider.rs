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
