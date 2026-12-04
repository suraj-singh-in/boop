//! AI providers for polish and notes actions (API_CONTRACTS §3).

pub mod anthropic;
pub mod contract_tests;
pub mod http;
pub mod mock;
pub mod openai_chat;
pub mod provider;
pub mod registry;
pub mod sse;

pub use mock::MockAiProvider;
pub use provider::{
    cancelled, run_to_text, AiEvent, AiProvider, TextActionRequest, DEFAULT_MAX_OUTPUT_TOKENS,
};
pub use registry::AiRegistry;

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-ai";

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sayai_core::error::{ErrorCode, SayAIError};
    use tokio::sync::mpsc;
    use tokio_util::sync::CancellationToken;

    use super::*;
    use crate::contract_tests::cleanup_request;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }

    #[tokio::test]
    async fn run_to_text_returns_the_full_reply_and_usage() {
        let p = MockAiProvider::new("Hello there, friend.");
        let (text, usage) = run_to_text(
            &p,
            cleanup_request("um hello there friend"),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(text, "Hello there, friend.");
        let usage = usage.unwrap();
        assert_eq!((usage.input_tokens, usage.output_tokens), (4, 3));
    }

    #[tokio::test]
    async fn run_to_text_surfaces_provider_errors() {
        let p = MockAiProvider::failing(SayAIError::new(ErrorCode::AiProviderTimeout, "slow"));
        let err = run_to_text(&p, cleanup_request("x"), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::AiProviderTimeout);
        assert_eq!(
            p.health_check().await.unwrap_err().code,
            ErrorCode::AiProviderTimeout
        );
    }

    #[tokio::test]
    async fn cancelling_mid_stream_stops_without_completing() {
        let p = MockAiProvider::new("one two three four five six")
            .with_delay(Duration::from_millis(30));
        let (tx, mut rx) = mpsc::channel(64);
        let cancel = CancellationToken::new();
        let c2 = cancel.clone();
        let runner = tokio::spawn(async move { p.run(cleanup_request("x"), tx, c2).await });
        // Let a word or two through, then cancel.
        let first = rx.recv().await;
        assert!(matches!(first, Some(AiEvent::Delta { .. })));
        cancel.cancel();
        runner.await.unwrap().unwrap();
        while let Some(e) = rx.recv().await {
            assert!(
                matches!(e, AiEvent::Delta { .. }),
                "no Completed after cancel: {e:?}"
            );
        }
    }

    #[tokio::test]
    async fn run_to_text_reports_cancellation() {
        let p = MockAiProvider::new("a b c d").with_delay(Duration::from_millis(50));
        let cancel = CancellationToken::new();
        let c2 = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            c2.cancel();
        });
        let err = run_to_text(&p, cleanup_request("x"), cancel)
            .await
            .unwrap_err();
        assert_eq!(
            err.details.get("cancelled"),
            Some(&serde_json::Value::Bool(true))
        );
    }
}
