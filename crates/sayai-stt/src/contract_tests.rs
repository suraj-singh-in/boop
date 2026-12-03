//! Contract every `SpeechProvider` must satisfy (API_CONTRACTS §2.1). Each provider's
//! test module invokes [`speech_provider_contract!`] with a factory:
//!
//! ```ignore
//! sayai_stt::speech_provider_contract!(mock_contract, || MockSttProvider::new("hi"));
//! ```
//!
//! Rules:
//! - empty audio → `Ok(vec![])`, never an error;
//! - a cancelled request returns within 2 s and never yields segments
//!   (only checked when the provider claims `cancellation`);
//! - id and display name are non-empty; capabilities don't claim streaming in MVP.

use crate::provider::TranscribeRequest;

/// One second of silence at 16 kHz — a cheap, valid request.
pub fn silence_request(seconds: f32) -> TranscribeRequest {
    TranscribeRequest {
        session_id: "contract".into(),
        audio: vec![0.0; (16_000.0 * seconds) as usize],
        sample_rate_hz: 16_000,
        language: Some("en".into()),
        prompt: None,
        offset_ms: 0,
    }
}

#[macro_export]
macro_rules! speech_provider_contract {
    ($name:ident, $factory:expr) => {
        mod $name {
            #[allow(unused_imports)]
            use super::*;
            use std::time::{Duration, Instant};
            use $crate::provider::SpeechProvider;
            use $crate::contract_tests::silence_request;
            use tokio_util::sync::CancellationToken;

            fn make() -> impl SpeechProvider {
                ($factory)()
            }

            #[tokio::test]
            async fn contract_identity() {
                let p = make();
                assert!(!p.id().is_empty());
                assert!(!p.display_name().is_empty());
                assert!(!p.capabilities().streaming, "MVP providers are chunk-based");
            }

            #[tokio::test]
            async fn contract_empty_audio_is_empty_result() {
                let p = make();
                let mut req = silence_request(0.0);
                req.audio.clear();
                let out = p.transcribe(req, CancellationToken::new()).await;
                assert!(matches!(out, Ok(ref v) if v.is_empty()), "{out:?}");
            }

            #[tokio::test]
            async fn contract_cancellation_is_prompt() {
                let p = make();
                if !p.capabilities().cancellation {
                    return;
                }
                let token = CancellationToken::new();
                token.cancel();
                let started = Instant::now();
                let out = p.transcribe(silence_request(1.0), token).await;
                assert!(started.elapsed() < Duration::from_secs(2), "cancel took too long");
                assert!(!matches!(out, Ok(ref v) if !v.is_empty()), "cancelled call returned text");
            }
        }
    };
}

#[cfg(test)]
mod mock_contract_host {
    use crate::MockSttProvider;

    crate::speech_provider_contract!(mock_contract, || MockSttProvider::new("hello"));
    crate::speech_provider_contract!(slow_mock_contract, || {
        MockSttProvider::new("late").with_delay(std::time::Duration::from_secs(30))
    });
}
