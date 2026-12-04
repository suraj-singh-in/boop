//! OpenAI-compatible chat adapter (`/chat/completions` with SSE streaming, `/models`).
//! Default target: Ollama on this computer (API_CONTRACTS §3.2).

use std::fmt;

use async_trait::async_trait;
use sayai_core::ai::{AiModelInfo, TokenUsage};
use sayai_core::domain::ProcessingLocation;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::policy::classify_endpoint;
use sayai_core::prompts;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::http::{self, bad_stream, map_status, map_transport, next_chunk};
use crate::provider::{AiEvent, AiProvider, TextActionRequest};
use crate::sse::SseParser;

/// Ollama's OpenAI-compatible endpoint.
pub const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434/v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenAiChatConfig {
    pub id: String,
    pub display_name: String,
    pub base_url: String,
}

pub struct OpenAiChatProvider {
    config: OpenAiChatConfig,
    api_key: Option<String>,
    client: reqwest::Client,
}

impl fmt::Debug for OpenAiChatProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiChatProvider")
            .field("config", &self.config)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .finish_non_exhaustive()
    }
}

impl OpenAiChatProvider {
    /// `base_url` must be https or a loopback http URL (SECURITY_PRIVACY §4).
    pub fn new(mut config: OpenAiChatConfig, api_key: Option<String>) -> Result<Self, SayAIError> {
        let url = config.base_url.trim().trim_end_matches('/').to_string();
        let lower = url.to_ascii_lowercase();
        let ok = lower.starts_with("https://")
            || (lower.starts_with("http://")
                && classify_endpoint(&url) == ProcessingLocation::Local);
        if !ok {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "Base URL must use https (http is allowed only for this computer).",
            ));
        }
        config.base_url = url;
        Ok(Self {
            config,
            api_key: api_key.filter(|k| !k.is_empty()),
            client: http::client()?,
        })
    }

    fn local(&self) -> bool {
        classify_endpoint(&self.config.base_url) == ProcessingLocation::Local
    }

    fn with_auth(&self, rb: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.api_key {
            Some(k) => rb.bearer_auth(k),
            None => rb,
        }
    }

    /// Sends the request and streams deltas. Returns the final event to send.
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
        let body = json!({
            "model": req.model_id,
            "stream": true,
            "stream_options": { "include_usage": true },
            "temperature": prompt.temperature,
            "max_tokens": req.max_output_tokens,
            "messages": [
                { "role": "system", "content": prompt.system },
                { "role": "user", "content": prompt.user },
            ],
        });
        let url = format!("{}/chat/completions", self.config.base_url);
        let send = self.with_auth(self.client.post(url).json(&body)).send();
        let mut resp = tokio::select! {
            () = cancel.cancelled() => return Ok(None),
            r = send => r.map_err(|e| map_transport(&e, self.local()))?,
        };
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let text = resp.text().await.unwrap_or_default();
            return Err(map_status(status, &text, self.local()));
        }

        let mut parser = SseParser::new();
        let mut full = String::new();
        let mut usage: Option<TokenUsage> = None;
        loop {
            let chunk = match next_chunk(&mut resp, cancel, self.local()).await {
                Ok(Some(c)) => c,
                Ok(None) => break,
                Err(None) => return Ok(None), // cancelled
                Err(Some(e)) => return Err(e),
            };
            for ev in parser.push(&chunk) {
                if ev.data == "[DONE]" {
                    return Ok(Some(AiEvent::Completed { text: full, usage }));
                }
                let v: Value = serde_json::from_str(&ev.data).map_err(|_| bad_stream())?;
                if let Some(err) = v.get("error") {
                    let msg = err
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("error");
                    return Err(map_status(
                        500,
                        &json!({ "error": msg }).to_string(),
                        self.local(),
                    ));
                }
                if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
                    usage = Some(TokenUsage {
                        input_tokens: num(u, "prompt_tokens"),
                        output_tokens: num(u, "completion_tokens"),
                    });
                }
                if let Some(delta) = v
                    .pointer("/choices/0/delta/content")
                    .and_then(Value::as_str)
                {
                    if !delta.is_empty() {
                        full.push_str(delta);
                        if tx
                            .send(AiEvent::Delta {
                                text: delta.to_string(),
                            })
                            .await
                            .is_err()
                        {
                            return Ok(None); // nobody is listening
                        }
                    }
                }
            }
        }
        // Some servers end the body without [DONE].
        if parser.finish().is_some_and(|e| e.data == "[DONE]") || !full.is_empty() {
            return Ok(Some(AiEvent::Completed { text: full, usage }));
        }
        Err(bad_stream())
    }
}

fn num(v: &Value, key: &str) -> u32 {
    v.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

#[async_trait]
impl AiProvider for OpenAiChatProvider {
    fn id(&self) -> &str {
        &self.config.id
    }

    fn display_name(&self) -> &str {
        &self.config.display_name
    }

    fn location(&self) -> ProcessingLocation {
        classify_endpoint(&self.config.base_url)
    }

    async fn list_models(&self) -> Result<Vec<AiModelInfo>, SayAIError> {
        let url = format!("{}/models", self.config.base_url);
        let resp = self
            .with_auth(self.client.get(url))
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| map_transport(&e, self.local()))?;
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(map_status(status, &text, self.local()));
        }
        let v: Value = serde_json::from_str(&text).map_err(|_| bad_stream())?;
        let mut models: Vec<AiModelInfo> = v
            .get("data")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|m| m.get("id").and_then(Value::as_str))
                    .filter(|id| !id.is_empty())
                    .map(|id| AiModelInfo {
                        id: id.to_string(),
                        display_name: id.to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        models.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(models)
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
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn sse(deltas: &[&str], usage: bool) -> String {
        let mut s = String::new();
        for d in deltas {
            s.push_str(&format!(
                "data: {}\n\n",
                json!({ "choices": [{ "index": 0, "delta": { "content": d } }] })
            ));
        }
        if usage {
            s.push_str(&format!(
                "data: {}\n\n",
                json!({ "choices": [], "usage": { "prompt_tokens": 12, "completion_tokens": 3 } })
            ));
        }
        s.push_str("data: [DONE]\n\n");
        s
    }

    fn sse_response(body: String) -> ResponseTemplate {
        ResponseTemplate::new(200)
            .insert_header("content-type", "text/event-stream")
            .set_body_string(body)
    }

    async fn server_with(body: String) -> MockServer {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(sse_response(body))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "data": [{ "id": "gpt-oss:20b" }, { "id": "gemma4:12b" }] }),
            ))
            .mount(&s)
            .await;
        s
    }

    fn provider(base: &str, key: Option<&str>) -> OpenAiChatProvider {
        OpenAiChatProvider::new(
            OpenAiChatConfig {
                id: "ollama".into(),
                display_name: "Ollama".into(),
                base_url: base.into(),
            },
            key.map(str::to_string),
        )
        .unwrap()
    }

    crate::ai_provider_contract!(openai_chat_contract, || async {
        let s = server_with(sse(&["So, ", "hello ", "there."], true)).await;
        let p = provider(&format!("{}/v1", s.uri()), None);
        // Keep the server alive for the whole test.
        Box::leak(Box::new(s));
        p
    });

    #[tokio::test]
    async fn openai_chat_streams_deltas_and_usage() {
        let s = server_with(sse(&["Hello", ", world."], true)).await;
        let p = provider(&format!("{}/v1", s.uri()), None);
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
                input_tokens: 12,
                output_tokens: 3
            })
        );
    }

    #[tokio::test]
    async fn openai_chat_sends_model_prompt_and_key() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(header("authorization", "Bearer sk-test"))
            .and(body_partial_json(
                json!({ "model": "gemma4:12b", "stream": true }),
            ))
            .respond_with(sse_response(sse(&["ok"], false)))
            .expect(1)
            .mount(&s)
            .await;
        let p = provider(&format!("{}/v1", s.uri()), Some("sk-test"));
        let mut req = cleanup_request("hello");
        req.model_id = "gemma4:12b".into();
        let (text, _) = run_to_text(&p, req, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(text, "ok");
        let sent: Value =
            serde_json::from_slice(&s.received_requests().await.unwrap()[0].body).unwrap();
        let user = sent
            .pointer("/messages/1/content")
            .and_then(Value::as_str)
            .unwrap();
        assert!(user.contains("<transcript>\nhello\n</transcript>"));
    }

    #[tokio::test]
    async fn openai_chat_lists_models_sorted() {
        let s = server_with(sse(&["x"], false)).await;
        let p = provider(&format!("{}/v1", s.uri()), None);
        let ids: Vec<String> = p
            .list_models()
            .await
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, ["gemma4:12b", "gpt-oss:20b"]);
    }

    #[tokio::test]
    async fn openai_chat_ollama_not_running_says_start_it() {
        // AI-03: nothing listens on this port.
        let p = provider("http://127.0.0.1:9/v1", None);
        assert_eq!(p.location(), ProcessingLocation::Local);
        let err = run_to_text(&p, cleanup_request("x"), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::AiProviderUnavailable);
        assert!(err.message.contains("Start it"), "{}", err.message);
        assert_eq!(
            p.health_check().await.unwrap_err().code,
            ErrorCode::AiProviderUnavailable
        );
    }

    #[tokio::test]
    async fn openai_chat_maps_http_errors() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(404)
                    .set_body_json(json!({ "error": "model \"x\" not found" })),
            )
            .mount(&s)
            .await;
        let p = provider(&format!("{}/v1", s.uri()), None);
        let err = run_to_text(&p, cleanup_request("x"), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::AiProviderUnavailable);
        assert!(err.message.contains("ollama pull"));
    }

    #[tokio::test]
    async fn openai_chat_garbage_stream_is_an_error() {
        let s = server_with("data: not json\n\n".into()).await;
        let p = provider(&format!("{}/v1", s.uri()), None);
        let err = run_to_text(&p, cleanup_request("x"), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::AiProviderUnavailable);
    }

    /// T-093: Ollama quits while streaming. The text so far was already shown; the run
    /// ends with a clear, retryable error instead of hanging.
    #[tokio::test]
    async fn openai_chat_server_dying_mid_answer_is_a_clear_error() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 16 * 1024];
            let _ = sock.read(&mut buf).await;
            let event = format!(
                "data: {}\n\n",
                json!({ "choices": [{ "index": 0, "delta": { "content": "Partial " } }] })
            );
            let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\n\r\n";
            let chunk = format!("{:x}\r\n{}\r\n", event.len(), event);
            sock.write_all(head.as_bytes()).await.unwrap();
            sock.write_all(chunk.as_bytes()).await.unwrap();
            sock.flush().await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            // Drop the socket mid-stream (no terminating chunk).
        });
        let p = provider(&format!("http://{addr}/v1"), None);
        let (tx, mut rx) = mpsc::channel(16);
        p.run(cleanup_request("x"), tx, CancellationToken::new())
            .await
            .unwrap();
        let mut events = Vec::new();
        while let Some(e) = rx.recv().await {
            events.push(e);
        }
        assert_eq!(
            events.first(),
            Some(&AiEvent::Delta {
                text: "Partial ".into()
            })
        );
        match events.last() {
            Some(AiEvent::Error { error }) => {
                assert_eq!(error.code, ErrorCode::AiProviderUnavailable);
                assert!(error.retryable);
                assert!(
                    error.message.contains("stopped while answering"),
                    "{}",
                    error.message
                );
            }
            other => panic!("expected an error at the end, got {other:?}"),
        }
    }

    #[test]
    fn openai_chat_refuses_plain_http_to_the_internet_and_hides_the_key() {
        let cfg = OpenAiChatConfig {
            id: "x".into(),
            display_name: "X".into(),
            base_url: "http://example.com/v1".into(),
        };
        assert_eq!(
            OpenAiChatProvider::new(cfg, None).unwrap_err().code,
            ErrorCode::SettingsInvalid
        );
        let p = provider("https://api.example.com/v1/", Some("sk-secret"));
        assert_eq!(p.location(), ProcessingLocation::Cloud);
        assert!(!format!("{p:?}").contains("sk-secret"));
        assert_eq!(
            provider(OLLAMA_BASE_URL, None).location(),
            ProcessingLocation::Local
        );
    }
}
