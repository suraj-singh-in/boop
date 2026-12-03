//! Deterministic provider for tests and for the app before a model is installed.

use std::time::Duration;

use async_trait::async_trait;
use sayai_core::domain::{ProcessingLocation, TranscriptSegment};
use sayai_core::error::{ErrorCode, SayAIError};
use tokio_util::sync::CancellationToken;

use crate::provider::{SpeechCapabilities, SpeechProvider, TranscribeRequest};

/// Returns `text` as one final segment after `delay`, honouring cancellation.
#[derive(Debug, Clone)]
pub struct MockSttProvider {
    pub text: String,
    pub delay: Duration,
    /// When set, `transcribe` fails with this code instead.
    pub fail_with: Option<ErrorCode>,
}

impl MockSttProvider {
    pub const ID: &'static str = "mock-stt";

    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            delay: Duration::ZERO,
            fail_with: None,
        }
    }

    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn failing(mut self, code: ErrorCode) -> Self {
        self.fail_with = Some(code);
        self
    }
}

#[async_trait]
impl SpeechProvider for MockSttProvider {
    fn id(&self) -> &str {
        Self::ID
    }

    fn display_name(&self) -> &str {
        "Test transcriber"
    }

    fn location(&self) -> ProcessingLocation {
        ProcessingLocation::Local
    }

    fn capabilities(&self) -> SpeechCapabilities {
        SpeechCapabilities {
            offline: true,
            cancellation: true,
            ..SpeechCapabilities::default()
        }
    }

    async fn transcribe(
        &self,
        req: TranscribeRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<TranscriptSegment>, SayAIError> {
        // Empty audio is a valid, empty result (not an error) — answered without work,
        // like every real provider should.
        if req.audio.is_empty() {
            return Ok(Vec::new());
        }
        tokio::select! {
            () = cancel.cancelled() => {
                return Err(SayAIError::new(ErrorCode::Internal, "transcription cancelled"));
            }
            () = tokio::time::sleep(self.delay) => {}
        }
        if let Some(code) = self.fail_with {
            return Err(SayAIError::new(code, "mock provider failure").retryable());
        }
        let duration_ms = req.audio.len() as u64 * 1000 / u64::from(req.sample_rate_hz.max(1));
        Ok(vec![TranscriptSegment {
            id: format!("{}-0", req.session_id),
            session_id: req.session_id,
            sequence: 0,
            text: self.text.clone(),
            start_ms: Some(req.offset_ms),
            end_ms: Some(req.offset_ms + duration_ms),
            speaker_id: None,
            confidence: None,
            is_final: true,
        }])
    }

    async fn health_check(&self) -> Result<(), SayAIError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(samples: usize) -> TranscribeRequest {
        TranscribeRequest {
            session_id: "s1".into(),
            audio: vec![0.0; samples],
            sample_rate_hz: 16_000,
            language: None,
            prompt: None,
            offset_ms: 0,
        }
    }

    #[tokio::test]
    async fn returns_one_final_segment_with_times() {
        let p = MockSttProvider::new("hello");
        let segs = p
            .transcribe(req(16_000), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].text, "hello");
        assert_eq!((segs[0].start_ms, segs[0].end_ms), (Some(0), Some(1000)));
        assert!(segs[0].is_final);
    }

    #[tokio::test]
    async fn empty_audio_is_empty_result() {
        let p = MockSttProvider::new("hello");
        assert!(p
            .transcribe(req(0), CancellationToken::new())
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn cancellation_is_honoured() {
        let p = MockSttProvider::new("hello").with_delay(Duration::from_secs(30));
        let token = CancellationToken::new();
        token.cancel();
        assert!(p.transcribe(req(10), token).await.is_err());
    }

    #[tokio::test]
    async fn failure_is_retryable_with_code() {
        let p = MockSttProvider::new("x").failing(ErrorCode::SttProviderTimeout);
        let err = p
            .transcribe(req(10), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::SttProviderTimeout);
        assert!(err.retryable);
    }
}
