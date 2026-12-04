//! HTTP helpers shared by the AI adapters: client, error mapping, streaming loop.

use std::time::Duration;

use sayai_core::error::{ErrorAction, ErrorCode, SayAIError};
use sayai_core::redact::redact;
use tokio_util::sync::CancellationToken;

/// Waiting this long for the next streamed chunk counts as a timeout.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_PROVIDER_MESSAGE_CHARS: usize = 200;

/// A client that never follows redirects (a redirect must not carry the key elsewhere)
/// and fails fast when nothing is listening.
pub fn client() -> Result<reqwest::Client, SayAIError> {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| SayAIError::new(ErrorCode::Internal, "could not create the HTTP client"))
}

/// The provider's own error text from a JSON body, redacted and shortened.
pub fn provider_message(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let msg = v
        .pointer("/error/message")
        .or_else(|| v.get("message"))
        .or_else(|| v.get("error"))?
        .as_str()?;
    let short: String = redact(msg)
        .chars()
        .take(MAX_PROVIDER_MESSAGE_CHARS)
        .collect();
    let short = short.trim().to_string();
    (!short.is_empty()).then_some(short)
}

/// HTTP status → SayAIError. `local` (Ollama) changes the advice.
pub fn map_status(status: u16, body: &str, local: bool) -> SayAIError {
    let detail = provider_message(body);
    let with = |base: &str| match &detail {
        Some(d) => format!("{base} ({d})"),
        None => base.to_string(),
    };
    let err = match status {
        401 | 403 => SayAIError::new(
            ErrorCode::CloudProviderAuthFailed,
            with("The AI provider rejected the API key."),
        )
        .with_action(ErrorAction::OpenSettings),
        429 => SayAIError::new(
            ErrorCode::CloudProviderRateLimited,
            with("The AI provider is limiting requests. Wait a minute and try again."),
        )
        .retryable(),
        404 if local => SayAIError::new(
            ErrorCode::AiProviderUnavailable,
            with("That model isn't installed in Ollama. Pull it first (ollama pull <model>)."),
        )
        .with_action(ErrorAction::OpenSettings),
        404 => SayAIError::new(
            ErrorCode::AiProviderUnavailable,
            with("The AI provider doesn't know that model. Check the model ID in Settings → AI."),
        )
        .with_action(ErrorAction::OpenSettings),
        408 | 504 => SayAIError::new(
            ErrorCode::AiProviderTimeout,
            with("The AI provider timed out."),
        )
        .retryable(),
        500..=599 => SayAIError::new(
            ErrorCode::AiProviderUnavailable,
            with(&format!(
                "The AI provider had a server error (HTTP {status})."
            )),
        )
        .retryable(),
        _ => SayAIError::new(
            ErrorCode::AiProviderUnavailable,
            with(&format!(
                "The AI provider refused the request (HTTP {status})."
            )),
        ),
    };
    err.with_detail("status", u64::from(status))
}

/// Connection problems. Never includes reqwest's message (it can embed the URL).
pub fn map_transport(e: &reqwest::Error, local: bool) -> SayAIError {
    if e.is_timeout() {
        return SayAIError::new(
            ErrorCode::AiProviderTimeout,
            "The AI provider didn't answer in time.",
        )
        .retryable();
    }
    if local {
        SayAIError::new(
            ErrorCode::AiProviderUnavailable,
            "Ollama isn't running. Start it, then try again.",
        )
        .with_action(ErrorAction::Retry)
        .retryable()
    } else {
        SayAIError::new(
            ErrorCode::AiProviderUnavailable,
            "Couldn't reach the AI provider. Check your connection.",
        )
        .retryable()
    }
}

/// The provider went away while streaming an answer.
pub fn stopped_mid_answer(local: bool) -> SayAIError {
    let msg = if local {
        "Ollama stopped while answering. Start it again, then retry."
    } else {
        "The AI provider stopped while answering. Try again."
    };
    SayAIError::new(ErrorCode::AiProviderUnavailable, msg).retryable()
}

pub fn idle_timeout() -> SayAIError {
    SayAIError::new(
        ErrorCode::AiProviderTimeout,
        "The AI provider stopped responding.",
    )
    .retryable()
}

pub fn bad_stream() -> SayAIError {
    SayAIError::new(
        ErrorCode::AiProviderUnavailable,
        "The AI provider sent an unexpected reply.",
    )
}

/// Next body chunk as text, honouring cancellation and the idle timeout.
/// `Ok(None)` = end of body; `Err(None)` = cancelled.
pub async fn next_chunk(
    resp: &mut reqwest::Response,
    cancel: &CancellationToken,
    local: bool,
) -> Result<Option<String>, Option<SayAIError>> {
    tokio::select! {
        () = cancel.cancelled() => Err(None),
        r = tokio::time::timeout(IDLE_TIMEOUT, resp.chunk()) => match r {
            Err(_) => Err(Some(idle_timeout())),
            // The connection broke after the answer had started (e.g. Ollama quit).
            Ok(Err(e)) if !e.is_timeout() => Err(Some(stopped_mid_answer(local))),
            Ok(Err(e)) => Err(Some(map_transport(&e, local))),
            Ok(Ok(None)) => Ok(None),
            Ok(Ok(Some(bytes))) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_map_to_codes_and_redact_the_provider_text() {
        let body = r#"{"error":{"message":"Invalid key sk-ant-api03-SECRETSECRETSECRETSECRET"}}"#;
        let e = map_status(401, body, false);
        assert_eq!(e.code, ErrorCode::CloudProviderAuthFailed);
        assert!(!e.message.contains("SECRETSECRET"), "{}", e.message);
        assert_eq!(
            map_status(429, "", false).code,
            ErrorCode::CloudProviderRateLimited
        );
        assert!(map_status(429, "", false).retryable);
        assert!(map_status(404, "", true).message.contains("ollama pull"));
        assert_eq!(
            map_status(504, "", false).code,
            ErrorCode::AiProviderTimeout
        );
        assert_eq!(
            map_status(500, "", false).code,
            ErrorCode::AiProviderUnavailable
        );
        assert_eq!(
            map_status(400, "{}", false).code,
            ErrorCode::AiProviderUnavailable
        );
    }

    #[test]
    fn provider_message_reads_common_shapes() {
        assert_eq!(
            provider_message(r#"{"error":{"message":"bad"}}"#).as_deref(),
            Some("bad")
        );
        assert_eq!(
            provider_message(r#"{"error":"model not found"}"#).as_deref(),
            Some("model not found")
        );
        assert_eq!(provider_message("not json"), None);
    }
}
