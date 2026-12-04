//! Behaviour every `AiProvider` must show. Adapters run the same suite with
//! `ai_provider_contract!(name, || make_provider())` against a mock server.

use sayai_core::ai::TextAction;

use crate::provider::{TextActionRequest, DEFAULT_MAX_OUTPUT_TOKENS};

/// A small Cleanup request.
pub fn cleanup_request(text: &str) -> TextActionRequest {
    TextActionRequest {
        action: TextAction::Cleanup,
        text: text.to_string(),
        instructions: None,
        language: Some("en".into()),
        model_id: "test-model".into(),
        max_output_tokens: DEFAULT_MAX_OUTPUT_TOKENS,
    }
}

/// Generates the contract tests for a provider factory. The provider must answer
/// a Cleanup request with a non-empty text.
#[macro_export]
macro_rules! ai_provider_contract {
    ($name:ident, $factory:expr) => {
        mod $name {
            #[allow(unused_imports)]
            use super::*;
            use tokio::sync::mpsc;
            use tokio_util::sync::CancellationToken;
            use $crate::contract_tests::cleanup_request;
            use $crate::provider::{AiEvent, AiProvider};

            async fn make() -> impl AiProvider {
                ($factory)().await
            }

            #[tokio::test]
            async fn contract_identity() {
                let p = make().await;
                assert!(!p.id().is_empty());
                assert!(!p.display_name().is_empty());
            }

            #[tokio::test]
            async fn contract_run_streams_then_completes_once() {
                let p = make().await;
                let (tx, mut rx) = mpsc::channel(256);
                p.run(
                    cleanup_request("um so hello there"),
                    tx,
                    CancellationToken::new(),
                )
                .await
                .unwrap();
                let mut events = Vec::new();
                while let Some(e) = rx.recv().await {
                    events.push(e);
                }
                let last = events.last().expect("at least one event");
                let streamed: String = events
                    .iter()
                    .filter_map(|e| match e {
                        AiEvent::Delta { text } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                match last {
                    AiEvent::Completed { text, .. } => {
                        assert!(!text.is_empty());
                        assert_eq!(&streamed, text, "deltas add up to the final text");
                    }
                    other => panic!("last event must be Completed, got {other:?}"),
                }
                let finals = events
                    .iter()
                    .filter(|e| !matches!(e, AiEvent::Delta { .. }))
                    .count();
                assert_eq!(finals, 1, "exactly one final event");
            }

            #[tokio::test]
            async fn contract_cancel_before_start_sends_no_result() {
                let p = make().await;
                let (tx, mut rx) = mpsc::channel(256);
                let cancel = CancellationToken::new();
                cancel.cancel();
                p.run(cleanup_request("hello"), tx, cancel).await.unwrap();
                while let Some(e) = rx.recv().await {
                    assert!(
                        !matches!(e, AiEvent::Completed { .. }),
                        "a cancelled run must not complete"
                    );
                }
            }

            #[tokio::test]
            async fn contract_dropped_receiver_ends_quietly() {
                let p = make().await;
                let (tx, rx) = mpsc::channel(1);
                drop(rx);
                let out = p
                    .run(cleanup_request("hello there"), tx, CancellationToken::new())
                    .await;
                assert!(out.is_ok(), "{out:?}");
            }

            #[tokio::test]
            async fn contract_list_models_and_health() {
                let p = make().await;
                assert!(p.health_check().await.is_ok());
                let models = p.list_models().await.unwrap();
                assert!(models.iter().all(|m| !m.id.is_empty()));
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use crate::mock::MockAiProvider;

    crate::ai_provider_contract!(mock_contract, || async {
        MockAiProvider::new("So, hello there.")
    });
}
