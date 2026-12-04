//! Anthropic Messages API adapter (raw HTTP: there is no official Rust SDK).
//! Streaming SSE: `message_start` (input usage), `content_block_delta`/`text_delta`,
//! `message_delta` (stop reason, output usage), `message_stop`, `error`.

use std::fmt;

use async_trait::async_trait;
use sayai_core::ai::{AiModelInfo, TextAction, TokenUsage};
use sayai_core::domain::ProcessingLocation;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::prompts;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::http::{self, bad_stream, map_status, map_transport, next_chunk};
use crate::provider::{AiEvent, AiProvider, TextActionRequest};
use crate::sse::SseParser;

pub const ANTHROPIC_BASE_URL: &str = "https://api.anthropic.com";
pub const ANTHROPIC_VERSION: &str = "2026-10-21";
/// Defaults from API_CONTRACTS §3.2 (editable in Settings → AI).
pub const DEFAULT_CLEANUP_MODEL: &str = "claude-haiku-5-5";
pub const DEFAULT_GENERAL_MODEL: &str = "claude-sonnet-5-5";
/// Server-side refusal fallback (`fallbacks: "default"`), for models that accept it.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const FALLBACK_MODELS: [&str; 4] = [
    "claude-opus-5-5",
    "claude-fable-5-1",
    "claude-opus-5",
    "claude-sonnet-5-5",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnthropicConfig {
    pub id: String,
    /// `https://api.anthropic.com` in the app; a mock server in tests.
    pub base_url: String,
}

pub struct AnthropicProvider {
    config: AnthropicConfig,
    api_key: String,
    client: reqwest::Client,
}

impl fmt::Debug for AnthropicProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnthropicProvider")
            .field("config", &self.config)
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

/// Effort per action: cleanup runs before text is inserted, so it must be quick.
fn effort(action: TextAction) -> &'static str {
    match action {
        TextAction::Cleanup | TextAction::ExtractActions => "low",
        _ => "medium",
    }
}

/// Request body for a text action. No sampling parameters: API version 2026-10-21
/// rejects `temperature`/`top_p`/`top_k`.
pub fn request_body(req: &TextActionRequest, prompt: &prompts::Prompt) -> Value {
    let mut body = json!({
        "model": req.model_id,
        "max_tokens": req.max_output_tokens,
        "stream": true,
        "system": prompt.system,
        "messages": [{ "role": "user", "content": prompt.user }],
        "output_config": { "effort": effort(req.action) },
    });
    if uses_fallback(&req.model_id) {
        body["fallbacks"] = json!("default");
    }
    body
}

fn uses_fallback(model: &str) -> bool {
    FALLBACK_MODELS.contains(&model)
}

impl AnthropicProvider {
    pub fn new(config: AnthropicConfig, api_key: String) -> Result<Self, SayAIError> {
        if api_key.trim().is_empty() {
            return Err(SayAIError::new(
                ErrorCode::CloudProviderAuthFailed,
                "Add your Claude API key in Settings → AI.",
            ));
        }
        let mut config = config;
        config.base_url = config.base_url.trim().trim_end_matches('/').to_string();
        Ok(Self {
            config,
            api_key: api_key.trim().to_string(),
            client: http::client()?,
        })
    }

    fn headers(&self, rb: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        rb.header("x-api-key", &self.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
    }

    async fn stream(
        &self,
        req: &TextActionRequest,
        tx: &mpsc::Sender<AiEvent>,
        cancel: &CancellationToken,
    ) -> Result<Option<AiEvent>, SayAIError> {
        let prompt = prompts::build(
            req.action,
            &req.text,
            req.instructions.as_deref(),
            req.language.as_deref(),
        )?;
        let body = request_body(req, &prompt);
        let mut rb = self.headers(
            self.client
                .post(format!("{}/v1/messages", self.config.base_url))
                .json(&body),
        );
        if uses_fallback(&req.model_id) {
            rb = rb.header("anthropic-beta", FALLBACK_BETA);
        }
        let mut resp = tokio::select! {
            () = cancel.cancelled() => return Ok(None),
            r = rb.send() => r.map_err(|e| map_transport(&e, false))?,
        };
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let text = resp.text().await.unwrap_or_default();
            return Err(map_status(status, &text, false));
        }

        let mut parser = SseParser::new();
        let mut full = String::new();
        let mut input_tokens = 0u32;
        let mut output_tokens = 0u32;
        let mut stop_reason: Option<String> = None;
        loop {
            let chunk = match next_chunk(&mut resp, cancel, false).await {
                Ok(Some(c)) => c,
                Ok(None) => break,
                Err(None) => return Ok(None),
                Err(Some(e)) => return Err(e),
            };
            for ev in parser.push(&chunk) {
                let v: Value = serde_json::from_str(&ev.data).map_err(|_| bad_stream())?;
                let kind = v.get("type").and_then(Value::as_str).unwrap_or_default();
                match kind {
                    "message_start" => {
                        input_tokens = num(v.pointer("/message/usage/input_tokens"));
                    }
                    "content_block_delta" => {
                        if v.pointer("/delta/type").and_then(Value::as_str) == Some("text_delta") {
                            let t = v
                                .pointer("/delta/text")
                                .and_then(Value::as_str)
                                .unwrap_or("");
                            if !t.is_empty() {
                                full.push_str(t);
                                if tx
                                    .send(AiEvent::Delta {
                                        text: t.to_string(),
                                    })
                                    .await
                                    .is_err()
                                {
                                    return Ok(None);
                                }
                            }
                        }
                        // Thinking and other block deltas are not shown.
                    }
                    "message_delta" => {
                        if let Some(r) = v.pointer("/delta/stop_reason").and_then(Value::as_str) {
                            stop_reason = Some(r.to_string());
                        }
                        let out = num(v.pointer("/usage/output_tokens"));
                        if out > 0 {
                            output_tokens = out;
                        }
                    }
                    "message_stop" => {
                        return finish(full, input_tokens, output_tokens, stop_reason.as_deref());
                    }
                    "error" => return Err(stream_error(&v)),
                    _ => {} // ping, content_block_start/stop, fallback blocks
                }
            }
        }
        Err(bad_stream())
    }
}

fn num(v: Option<&Value>) -> u32 {
    v.and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

fn finish(
    full: String,
    input_tokens: u32,
    output_tokens: u32,
    stop_reason: Option<&str>,
) -> Result<Option<AiEvent>, SayAIError> {
    if stop_reason == Some("refusal") {
        return Err(SayAIError::new(
            ErrorCode::AiProviderUnavailable,
            "Claude declined this request. Try different wording or another provider.",
        )
        .with_detail("stopReason", "refusal"));
    }
    Ok(Some(AiEvent::Completed {
        text: full,
        usage: Some(TokenUsage {
            input_tokens,
            output_tokens,
        }),
    }))
}

/// `event: error` inside a 200 stream, e.g. `overloaded_error`.
fn stream_error(v: &Value) -> SayAIError {
    let kind = v
        .pointer("/error/type")
        .and_then(Value::as_str)
        .unwrap_or("");
    let status = match kind {
        "overloaded_error" | "api_error" => 529,
        "rate_limit_error" => 429,
        "authentication_error" => 401,
        "permission_error" => 403,
        "not_found_error" => 404,
        _ => 500,
    };
    map_status(status, &v.to_string(), false)
}

#[async_trait]
impl AiProvider for AnthropicProvider {
    fn id(&self) -> &str {
        &self.config.id
    }

    fn display_name(&self) -> &str {
        "Claude"
    }

    fn location(&self) -> ProcessingLocation {
        ProcessingLocation::Cloud
    }

    async fn list_models(&self) -> Result<Vec<AiModelInfo>, SayAIError> {
        let resp = self
            .headers(
                self.client
                    .get(format!("{}/v1/models", self.config.base_url)),
            )
            .timeout(std::time::Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| map_transport(&e, false))?;
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(map_status(status, &text, false));
        }
        let v: Value = serde_json::from_str(&text).map_err(|_| bad_stream())?;
        Ok(v.get("data")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|m| {
                        let id = m.get("id").and_then(Value::as_str)?;
                        let name = m.get("display_name").and_then(Value::as_str).unwrap_or(id);
                        Some(AiModelInfo {
                            id: id.to_string(),
                            display_name: name.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn run(
        &self,
        req: TextActionRequest,
        tx: mpsc::Sender<AiEvent>,
        cancel: CancellationToken,
    ) -> Result<(), SayAIError> {
        if cancel.is_cancelled() {
            return Ok(());
        }
        let last = match self.stream(&req, &tx, &cancel).await {
            Ok(Some(ev)) => ev,
            Ok(None) => return Ok(()),
            Err(error) => AiEvent::Error { error },
        };
        let _ = tx.send(last).await;
        Ok(())
    }

    async fn health_check(&self) -> Result<(), SayAIError> {
        self.list_models().await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract_tests::cleanup_request;
    use crate::provider::run_to_text;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const KEY: &str = "sk-ant-api03-TESTKEYTESTKEYTESTKEYTESTKEY";

    fn events(deltas: &[&str], stop: &str) -> String {
        let mut s = String::new();
        let mut push = |name: &str, data: Value| {
            s.push_str(&format!("event: {name}\ndata: {data}\n\n"));
        };
        push(
            "message_start",
            json!({ "type": "message_start", "message": { "id": "msg_1", "usage": { "input_tokens": 25, "output_tokens": 1 } } }),
        );
        push(
            "content_block_start",
            json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "thinking", "thinking": "" } }),
        );
        push(
            "content_block_delta",
            json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "thinking_delta", "thinking": "" } }),
        );
        push(
            "content_block_start",
            json!({ "type": "content_block_start", "index": 1, "content_block": { "type": "text", "text": "" } }),
        );
        push("ping", json!({ "type": "ping" }));
        for d in deltas {
            push(
                "content_block_delta",
                json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "text_delta", "text": d } }),
            );
        }
        push(
            "content_block_stop",
            json!({ "type": "content_block_stop", "index": 1 }),
        );
        push(
            "message_delta",
            json!({ "type": "message_delta", "delta": { "stop_reason": stop }, "usage": { "output_tokens": 7 } }),
        );
        push("message_stop", json!({ "type": "message_stop" }));
        s
    }

    fn sse(body: String) -> ResponseTemplate {
        ResponseTemplate::new(200)
            .insert_header("content-type", "text/event-stream")
            .set_body_string(body)
    }

    async fn server(body: String) -> MockServer {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .and(header("x-api-key", KEY))
            .and(header("anthropic-version", ANTHROPIC_VERSION))
            .respond_with(sse(body))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "data": [{ "id": "claude-sonnet-5-5", "display_name": "Claude Sonnet 5.5" }]
            })))
            .mount(&s)
            .await;
        s
    }

    fn provider(base: &str) -> AnthropicProvider {
        AnthropicProvider::new(
            AnthropicConfig {
                id: "claude".into(),
                base_url: base.into(),
            },
            KEY.into(),
        )
        .unwrap()
    }

    crate::ai_provider_contract!(anthropic_contract, || async {
        let s = server(events(&["So, ", "hello ", "there."], "end_turn")).await;
        let p = provider(&s.uri());
        Box::leak(Box::new(s));
        p
    });

    #[tokio::test]
    async fn anthropic_joins_text_deltas_and_captures_usage() {
        // AI-02
        let s = server(events(&["Hello", ", ", "world."], "end_turn")).await;
        let p = provider(&s.uri());
        let (text, usage) = run_to_text(
            &p,
            cleanup_request("um hello world"),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(text, "Hello, world.");
        assert_eq!(
            usage,
            Some(TokenUsage {
                input_tokens: 25,
                output_tokens: 7
            })
        );
    }

    #[tokio::test]
    async fn anthropic_request_has_no_sampling_params_and_delimited_text() {
        let s = server(events(&["ok"], "end_turn")).await;
        let p = provider(&s.uri());
        let mut req = cleanup_request("hello");
        req.model_id = DEFAULT_CLEANUP_MODEL.into();
        run_to_text(&p, req, CancellationToken::new())
            .await
            .unwrap();
        let sent: Value =
            serde_json::from_slice(&s.received_requests().await.unwrap()[0].body).unwrap();
        assert!(sent.get("temperature").is_none());
        assert_eq!(sent["model"], "claude-haiku-5-5");
        assert_eq!(sent["stream"], true);
        assert_eq!(sent["output_config"]["effort"], "low");
        assert!(
            sent.get("fallbacks").is_none(),
            "Haiku has no server-side fallback"
        );
        assert!(sent["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("<transcript>\nhello\n</transcript>"));
    }

    #[test]
    fn anthropic_fallback_only_for_models_that_take_it() {
        let prompt = prompts::build(TextAction::Summarize, "x", None, None).unwrap();
        let mut req = cleanup_request("x");
        req.action = TextAction::Summarize;
        req.model_id = DEFAULT_GENERAL_MODEL.into();
        let b = request_body(&req, &prompt);
        assert_eq!(b["fallbacks"], "default");
        assert_eq!(b["output_config"]["effort"], "medium");
        req.model_id = "claude-haiku-5-5".into();
        assert!(request_body(&req, &prompt).get("fallbacks").is_none());
    }

    #[tokio::test]
    async fn anthropic_invalid_key_is_auth_failed_and_never_echoed() {
        // AI-01
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(401).set_body_json(json!({
                "type": "error",
                "error": { "type": "authentication_error", "message": format!("invalid x-api-key {KEY}") }
            })))
            .mount(&s)
            .await;
        let p = provider(&s.uri());
        let err = run_to_text(&p, cleanup_request("x"), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::CloudProviderAuthFailed);
        let shown = format!("{err:?} {} {p:?}", err.message);
        assert!(!shown.contains("TESTKEYTESTKEY"), "{shown}");
    }

    #[tokio::test]
    async fn anthropic_stream_error_event_maps_to_retryable_unavailable() {
        let body = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":3}}}\n\n\
                    event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n";
        let s = server(body.into()).await;
        let p = provider(&s.uri());
        let err = run_to_text(&p, cleanup_request("x"), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::AiProviderUnavailable);
        assert!(err.retryable);
    }

    #[tokio::test]
    async fn anthropic_refusal_is_an_error_not_empty_text() {
        let s = server(events(&[], "refusal")).await;
        let p = provider(&s.uri());
        let err = run_to_text(&p, cleanup_request("x"), CancellationToken::new())
            .await
            .unwrap_err();
        assert!(err.message.contains("declined"));
    }

    #[tokio::test]
    async fn anthropic_lists_models_and_is_cloud() {
        let s = server(events(&["x"], "end_turn")).await;
        let p = provider(&s.uri());
        let m = p.list_models().await.unwrap();
        assert_eq!(m[0].display_name, "Claude Sonnet 5.5");
        assert_eq!(p.location(), ProcessingLocation::Cloud);
        assert!(AnthropicProvider::new(
            AnthropicConfig {
                id: "c".into(),
                base_url: ANTHROPIC_BASE_URL.into()
            },
            " ".into()
        )
        .is_err());
    }
}
