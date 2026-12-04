//! The AI provider contract (API_CONTRACTS §3.1).

use async_trait::async_trait;
use sayai_core::ai::{AiModelInfo, TextAction, TokenUsage};
use sayai_core::domain::ProcessingLocation;
use sayai_core::error::SayAIError;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Default output budget (API_CONTRACTS §3.1).
pub const DEFAULT_MAX_OUTPUT_TOKENS: u32 = 2048;

#[derive(Debug, Clone, PartialEq)]
pub struct TextActionRequest {
    pub action: TextAction,
    /// The transcript or note text. Never logged (SECURITY_PRIVACY §5).
    pub text: String,
    /// Rewrite tone or the Custom prompt.
    pub instructions: Option<String>,
    pub language: Option<String>,
    pub model_id: String,
    pub max_output_tokens: u32,
}

/// Streamed output of one run: zero or more deltas, then exactly one `Completed` or `Error`.
#[derive(Debug, Clone, PartialEq)]
pub enum AiEvent {
    Delta {
        text: String,
    },
    Completed {
        text: String,
        usage: Option<TokenUsage>,
    },
    Error {
        error: SayAIError,
    },
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    /// Localhost endpoints (Ollama) count as Local.
    fn location(&self) -> ProcessingLocation;
    async fn list_models(&self) -> Result<Vec<AiModelInfo>, SayAIError>;
    /// Streams the result into `tx`. Returns after the final `Completed`/`Error` event,
    /// or early (sending nothing more) when `cancel` fires. A dropped receiver also ends
    /// the run quietly.
    async fn run(
        &self,
        req: TextActionRequest,
        tx: mpsc::Sender<AiEvent>,
        cancel: CancellationToken,
    ) -> Result<(), SayAIError>;
    /// Used by "Test" in Settings → AI.
    async fn health_check(&self) -> Result<(), SayAIError>;
}

/// Collects a run into the final text (for auto-polish, which does not stream to the UI).
pub async fn run_to_text(
    provider: &dyn AiProvider,
    req: TextActionRequest,
    cancel: CancellationToken,
) -> Result<(String, Option<TokenUsage>), SayAIError> {
    let (tx, mut rx) = mpsc::channel(64);
    let run = provider.run(req, tx, cancel.clone());
    let collect = async {
        let mut streamed = String::new();
        while let Some(ev) = rx.recv().await {
            match ev {
                AiEvent::Delta { text } => streamed.push_str(&text),
                AiEvent::Completed { text, usage } => {
                    let full = if text.is_empty() { streamed } else { text };
                    return Some(Ok((full, usage)));
                }
                AiEvent::Error { error } => return Some(Err(error)),
            }
        }
        None
    };
    let (ran, collected) = tokio::join!(run, collect);
    ran?;
    match collected {
        Some(result) => result,
        None if cancel.is_cancelled() => Err(cancelled()),
        None => Err(SayAIError::new(
            sayai_core::error::ErrorCode::AiProviderUnavailable,
            "the AI provider ended without a result",
        )),
    }
}

/// The error a cancelled run reports to callers that wait for a result.
pub fn cancelled() -> SayAIError {
    SayAIError::new(sayai_core::error::ErrorCode::Internal, "cancelled")
        .with_detail("cancelled", true)
}
