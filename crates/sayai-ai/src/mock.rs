//! Deterministic AI provider for tests and the app's no-network mode.

use std::time::Duration;

use async_trait::async_trait;
use sayai_core::ai::{AiModelInfo, TokenUsage};
use sayai_core::domain::ProcessingLocation;
use sayai_core::error::SayAIError;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::provider::{AiEvent, AiProvider, TextActionRequest};

/// Streams a fixed reply word by word (or fails with a set error).
pub struct MockAiProvider {
    reply: String,
    delay_per_word: Duration,
    fail_with: Option<SayAIError>,
}

impl MockAiProvider {
    pub fn new(reply: impl Into<String>) -> Self {
        Self {
            reply: reply.into(),
            delay_per_word: Duration::ZERO,
            fail_with: None,
        }
    }

    pub fn with_delay(mut self, per_word: Duration) -> Self {
        self.delay_per_word = per_word;
        self
    }

    pub fn failing(error: SayAIError) -> Self {
        Self {
            reply: String::new(),
            delay_per_word: Duration::ZERO,
            fail_with: Some(error),
        }
    }
}

#[async_trait]
impl AiProvider for MockAiProvider {
    fn id(&self) -> &str {
        "mock-ai"
    }

    fn display_name(&self) -> &str {
        "Mock AI"
    }

    fn location(&self) -> ProcessingLocation {
        ProcessingLocation::Local
    }

    async fn list_models(&self) -> Result<Vec<AiModelInfo>, SayAIError> {
        Ok(vec![AiModelInfo {
            id: "mock-1".into(),
            display_name: "Mock 1".into(),
        }])
    }

    async fn run(
        &self,
        req: TextActionRequest,
        tx: mpsc::Sender<AiEvent>,
        cancel: CancellationToken,
    ) -> Result<(), SayAIError> {
        if let Some(e) = &self.fail_with {
            let _ = tx.send(AiEvent::Error { error: e.clone() }).await;
            return Ok(());
        }
        let mut out = String::new();
        for (i, word) in self.reply.split_inclusive(' ').enumerate() {
            if cancel.is_cancelled() {
                return Ok(());
            }
            if !self.delay_per_word.is_zero() && i > 0 {
                tokio::select! {
                    () = cancel.cancelled() => return Ok(()),
                    () = tokio::time::sleep(self.delay_per_word) => {}
                }
            }
            out.push_str(word);
            if tx
                .send(AiEvent::Delta {
                    text: word.to_string(),
                })
                .await
                .is_err()
            {
                return Ok(()); // receiver gone
            }
        }
        let usage = TokenUsage {
            input_tokens: u32::try_from(req.text.split_whitespace().count()).unwrap_or(u32::MAX),
            output_tokens: u32::try_from(out.split_whitespace().count()).unwrap_or(u32::MAX),
        };
        let _ = tx
            .send(AiEvent::Completed {
                text: out,
                usage: Some(usage),
            })
            .await;
        Ok(())
    }

    async fn health_check(&self) -> Result<(), SayAIError> {
        match &self.fail_with {
            Some(e) => Err(e.clone()),
            None => Ok(()),
        }
    }
}
