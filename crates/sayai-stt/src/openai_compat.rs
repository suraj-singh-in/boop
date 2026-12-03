//! OpenAI-compatible speech-to-text provider (OpenAI, Groq, custom base URL).
//! Request/response shape and error mapping: API_CONTRACTS §2.2.

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::multipart::{Form, Part};
use sayai_core::domain::{ProcessingLocation, TranscriptSegment};
use sayai_core::error::{ErrorAction, ErrorCode, SayAIError};
use sayai_core::policy::classify_endpoint;
use sayai_core::redact::redact;
use sayai_core::wav::encode_wav_mono16;
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::provider::{SpeechCapabilities, SpeechProvider, TranscribeRequest};

/// Requests above this many bytes are refused before sending (OpenAI's limit is 25 MB).
pub const MAX_UPLOAD_BYTES: usize = 24 * 1024 * 1024;
/// Default request timeout.
pub const DEFAULT_TIMEOUT_MS: u64 = 60_000;
/// Longest provider message we pass through.
const MAX_PROVIDER_MESSAGE_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseFormat {
    VerboseJson,
    Json,
}

impl ResponseFormat {
    fn as_str(self) -> &'static str {
        match self {
            Self::VerboseJson => "verbose_json",
            Self::Json => "json",
        }
    }
}

/// A built-in provider preset (data, not code).
#[derive(Debug, Clone, Copy)]
pub struct Preset {
    pub id: &'static str,
    pub display_name: &'static str,
    pub base_url: &'static str,
    pub default_model: &'static str,
    pub response_format: ResponseFormat,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "openai",
        display_name: "OpenAI",
        base_url: "https://api.openai.com/v1",
        default_model: "whisper-1",
        response_format: ResponseFormat::VerboseJson,
    },
    Preset {
        id: "groq",
        display_name: "Groq",
        base_url: "https://api.groq.com/openai/v1",
        default_model: "whisper-large-v3-turbo",
        response_format: ResponseFormat::VerboseJson,
    },
];

#[derive(Debug, Clone)]
pub struct OpenAiCompatConfig {
    pub id: String,
    pub display_name: String,
    pub base_url: String,
    pub model: String,
    pub response_format: ResponseFormat,
    pub timeout_ms: u64,
}

impl OpenAiCompatConfig {
    /// Config for a preset with its default model and the default timeout.
    pub fn from_preset(preset: &Preset) -> Self {
        Self {
            id: preset.id.to_string(),
            display_name: preset.display_name.to_string(),
            base_url: preset.base_url.to_string(),
            model: preset.default_model.to_string(),
            response_format: preset.response_format,
            timeout_ms: DEFAULT_TIMEOUT_MS,
        }
    }
}

pub struct OpenAiCompatProvider {
    config: OpenAiCompatConfig,
    api_key: Option<String>,
    client: reqwest::Client,
}

impl fmt::Debug for OpenAiCompatProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiCompatProvider")
            .field("config", &self.config)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .finish_non_exhaustive()
    }
}

impl OpenAiCompatProvider {
    /// `api_key` is resolved from the vault by the caller. `base_url` must be https
    /// or a loopback http URL (SECURITY_PRIVACY §4).
    pub fn new(
        mut config: OpenAiCompatConfig,
        api_key: Option<String>,
    ) -> Result<Self, SayAIError> {
        let url = config.base_url.trim().trim_end_matches('/').to_string();
        let lower = url.to_ascii_lowercase();
        let ok = lower.starts_with("https://")
            || (lower.starts_with("http://")
                && classify_endpoint(&url) == ProcessingLocation::Local);
        if !ok {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "Base URL must use https (http is allowed only for localhost).",
            ));
        }
        config.base_url = url;
        let api_key = api_key.filter(|k| !k.is_empty());
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(config.timeout_ms.max(1)))
            // A redirect must never carry the key somewhere else.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| {
                SayAIError::new(ErrorCode::Internal, "could not create the HTTP client")
            })?;
        Ok(Self {
            config,
            api_key,
            client,
        })
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}/{}", self.config.base_url, path)
    }

    async fn do_transcribe(
        &self,
        req: TranscribeRequest,
    ) -> Result<Vec<TranscriptSegment>, SayAIError> {
        let rate = req.sample_rate_hz.max(1);
        let duration_ms = req.audio.len() as u64 * 1000 / u64::from(rate);
        let estimated = 44 + req.audio.len().saturating_mul(2);
        if estimated > MAX_UPLOAD_BYTES {
            return Err(SayAIError::new(
                ErrorCode::SttProviderRejected,
                "Audio chunk is too large for this provider (limit 24 MB).",
            )
            .with_detail("sizeBytes", estimated as u64));
        }
        let wav = encode_wav_mono16(&req.audio, req.sample_rate_hz);
        let file = Part::bytes(wav)
            .file_name("audio.wav")
            .mime_str("audio/wav")
            .map_err(|_| SayAIError::new(ErrorCode::Internal, "invalid audio part"))?;
        let mut form = Form::new()
            .part("file", file)
            .text("model", self.config.model.clone())
            .text("response_format", self.config.response_format.as_str());
        if let Some(lang) = req
            .language
            .as_deref()
            .filter(|l| !l.is_empty() && *l != "auto")
        {
            form = form.text("language", lang.to_string());
        }
        if let Some(prompt) = req.prompt.as_deref().filter(|p| !p.is_empty()) {
            form = form.text("prompt", prompt.to_string());
        }
        let mut builder = self
            .client
            .post(self.endpoint("audio/transcriptions"))
            .multipart(form);
        if let Some(key) = &self.api_key {
            builder = builder.bearer_auth(key);
        }
        let resp = builder.send().await.map_err(map_transport_error)?;
        let status = resp.status();
        let body = resp.text().await.map_err(map_transport_error)?;
        if !status.is_success() {
            return Err(map_status(status.as_u16(), &body));
        }
        parse_response(&body, &req, duration_ms)
    }
}

#[derive(Deserialize)]
struct ApiResponse {
    #[serde(default)]
    text: String,
    segments: Option<Vec<ApiSegment>>,
}

#[derive(Deserialize)]
struct ApiSegment {
    #[serde(default)]
    start: f64,
    #[serde(default)]
    end: f64,
    #[serde(default)]
    text: String,
    avg_logprob: Option<f64>,
}

fn secs_to_ms(secs: f64) -> u64 {
    if secs.is_finite() && secs > 0.0 {
        (secs * 1000.0).round() as u64
    } else {
        0
    }
}

fn parse_response(
    body: &str,
    req: &TranscribeRequest,
    duration_ms: u64,
) -> Result<Vec<TranscriptSegment>, SayAIError> {
    let parsed: ApiResponse = serde_json::from_str(body).map_err(|_| {
        SayAIError::new(
            ErrorCode::SttProviderRejected,
            "The provider returned a response SayAI could not read.",
        )
    })?;
    let make =
        |n: u32, text: &str, start: u64, end: u64, confidence: Option<f32>| TranscriptSegment {
            id: format!("{}-{}", req.session_id, n),
            session_id: req.session_id.clone(),
            sequence: n,
            text: text.trim().to_string(),
            start_ms: Some(start),
            end_ms: Some(end),
            speaker_id: None,
            confidence,
            is_final: true,
        };
    let mut out = Vec::new();
    match parsed.segments {
        Some(segments) if !segments.is_empty() => {
            for seg in segments.iter().filter(|s| !s.text.trim().is_empty()) {
                // exp(avg_logprob) = geometric-mean token probability, in (0, 1].
                let confidence = seg
                    .avg_logprob
                    .filter(|lp| lp.is_finite())
                    .map(|lp| lp.exp().clamp(0.0, 1.0) as f32);
                out.push(make(
                    out.len() as u32,
                    &seg.text,
                    secs_to_ms(seg.start) + req.offset_ms,
                    secs_to_ms(seg.end) + req.offset_ms,
                    confidence,
                ));
            }
        }
        _ => {
            if !parsed.text.trim().is_empty() {
                out.push(make(
                    0,
                    &parsed.text,
                    req.offset_ms,
                    req.offset_ms + duration_ms,
                    None,
                ));
            }
        }
    }
    Ok(out)
}

/// Short provider message from `{ "error": { "message": ".." } }` or `{ "message": ".." }`,
/// redacted and truncated. Never the raw body.
fn provider_message(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let msg = v
        .pointer("/error/message")
        .or_else(|| v.get("message"))
        .or_else(|| v.get("error"))?
        .as_str()?;
    let redacted = redact(msg);
    let short: String = redacted.chars().take(MAX_PROVIDER_MESSAGE_CHARS).collect();
    let short = short.trim().to_string();
    (!short.is_empty()).then_some(short)
}

fn map_status(status: u16, body: &str) -> SayAIError {
    let detail = provider_message(body);
    let with = |base: &str| match &detail {
        Some(d) => format!("{base} ({d})"),
        None => base.to_string(),
    };
    let err = match status {
        401 | 403 => SayAIError::new(
            ErrorCode::CloudProviderAuthFailed,
            with("The provider rejected the API key."),
        )
        .with_action(ErrorAction::OpenSettings),
        429 => SayAIError::new(
            ErrorCode::CloudProviderRateLimited,
            with("The provider is rate limiting requests."),
        )
        .retryable(),
        408 => SayAIError::new(
            ErrorCode::SttProviderTimeout,
            with("The provider timed out."),
        )
        .retryable(),
        500..=599 => SayAIError::new(
            ErrorCode::SttProviderUnavailable,
            with(&format!("The provider had a server error (HTTP {status}).")),
        )
        .retryable(),
        404 => SayAIError::new(
            ErrorCode::SttProviderRejected,
            with("The provider could not find the endpoint or model."),
        )
        .with_action(ErrorAction::OpenSettings),
        _ => SayAIError::new(
            ErrorCode::SttProviderRejected,
            with(&format!(
                "The provider rejected the request (HTTP {status})."
            )),
        ),
    };
    err.with_detail("status", u64::from(status))
}

fn map_transport_error(e: reqwest::Error) -> SayAIError {
    // reqwest messages can embed the URL; use fixed text instead.
    if e.is_timeout() {
        SayAIError::new(
            ErrorCode::SttProviderTimeout,
            "The transcription provider did not answer in time.",
        )
        .retryable()
    } else {
        SayAIError::new(
            ErrorCode::SttProviderUnavailable,
            "Could not reach the transcription provider.",
        )
        .retryable()
    }
}

#[async_trait]
impl SpeechProvider for OpenAiCompatProvider {
    fn id(&self) -> &str {
        &self.config.id
    }

    fn display_name(&self) -> &str {
        &self.config.display_name
    }

    fn location(&self) -> ProcessingLocation {
        classify_endpoint(&self.config.base_url)
    }

    fn capabilities(&self) -> SpeechCapabilities {
        SpeechCapabilities {
            offline: false,
            cancellation: true,
            word_timestamps: false,
            language_detection: true,
            partial_results: false,
            diarization: false,
            streaming: false,
        }
    }

    async fn transcribe(
        &self,
        req: TranscribeRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<TranscriptSegment>, SayAIError> {
        if req.audio.is_empty() {
            return Ok(Vec::new());
        }
        tokio::select! {
            () = cancel.cancelled() => {
                Err(SayAIError::new(ErrorCode::Internal, "transcription cancelled"))
            }
            out = self.do_transcribe(req) => out,
        }
    }

    async fn health_check(&self) -> Result<(), SayAIError> {
        let mut builder = self.client.get(self.endpoint("models"));
        if let Some(key) = &self.api_key {
            builder = builder.bearer_auth(key);
        }
        let resp = builder.send().await.map_err(map_transport_error)?;
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }
        let body = resp.text().await.unwrap_or_default();
        Err(map_status(status.as_u16(), &body))
    }
}

#[cfg(test)]
mod openai_compat_tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const KEY: &str = "sk-test-SECRETKEY1234567890abcdef";

    fn cfg(base: &str, format: ResponseFormat) -> OpenAiCompatConfig {
        OpenAiCompatConfig {
            id: "custom".into(),
            display_name: "Custom".into(),
            base_url: base.into(),
            model: "whisper-test".into(),
            response_format: format,
            timeout_ms: 5_000,
        }
    }

    fn provider(base: &str, format: ResponseFormat) -> OpenAiCompatProvider {
        OpenAiCompatProvider::new(cfg(base, format), Some(KEY.into())).unwrap()
    }

    fn req(offset_ms: u64) -> TranscribeRequest {
        TranscribeRequest {
            session_id: "s1".into(),
            audio: vec![0.0; 16_000],
            sample_rate_hz: 16_000,
            language: Some("en".into()),
            prompt: Some("SayAI".into()),
            offset_ms,
        }
    }

    fn contains(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    async fn run(
        server: &MockServer,
        template: ResponseTemplate,
        format: ResponseFormat,
        offset_ms: u64,
    ) -> Result<Vec<TranscriptSegment>, SayAIError> {
        Mock::given(method("POST"))
            .and(path("/audio/transcriptions"))
            .respond_with(template)
            .mount(server)
            .await;
        provider(&server.uri(), format)
            .transcribe(req(offset_ms), CancellationToken::new())
            .await
    }

    #[test]
    fn presets_are_well_formed() {
        assert!(PRESETS.len() >= 2);
        for p in PRESETS {
            assert!(p.base_url.starts_with("https://"), "{}", p.id);
            assert!(!p.default_model.is_empty() && !p.display_name.is_empty());
            let c = OpenAiCompatConfig::from_preset(p);
            assert!(OpenAiCompatProvider::new(c, None).is_ok());
        }
    }

    #[test]
    fn url_validation_and_location() {
        let bad =
            OpenAiCompatProvider::new(cfg("http://example.com/v1", ResponseFormat::Json), None);
        assert_eq!(bad.unwrap_err().code, ErrorCode::SettingsInvalid);
        let bad = OpenAiCompatProvider::new(cfg("ftp://x", ResponseFormat::Json), None);
        assert_eq!(bad.unwrap_err().code, ErrorCode::SettingsInvalid);
        let local = provider("http://127.0.0.1:8080/v1/", ResponseFormat::Json);
        assert_eq!(local.location(), ProcessingLocation::Local);
        assert_eq!(local.config.base_url, "http://127.0.0.1:8080/v1");
        let cloud = provider("https://api.example.com/v1", ResponseFormat::Json);
        assert_eq!(cloud.location(), ProcessingLocation::Cloud);
    }

    #[test]
    fn capabilities_are_honest() {
        let c = provider("https://a.example/v1", ResponseFormat::Json).capabilities();
        assert!(!c.offline && c.cancellation && c.language_detection);
        assert!(!c.streaming && !c.partial_results && !c.word_timestamps && !c.diarization);
    }

    #[tokio::test]
    async fn sends_multipart_with_bearer() {
        let server = MockServer::start().await;
        let out = run(
            &server,
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"text": "hi"})),
            ResponseFormat::VerboseJson,
            0,
        )
        .await
        .unwrap();
        assert_eq!(out.len(), 1);
        let reqs = server.received_requests().await.unwrap();
        assert_eq!(reqs.len(), 1);
        let r = &reqs[0];
        assert_eq!(
            r.headers.get("authorization").unwrap().to_str().unwrap(),
            format!("Bearer {KEY}")
        );
        let ct = r.headers.get("content-type").unwrap().to_str().unwrap();
        assert!(ct.starts_with("multipart/form-data"));
        let b = &r.body;
        assert!(contains(b, b"name=\"model\""));
        assert!(contains(b, b"whisper-test"));
        assert!(contains(b, b"name=\"response_format\""));
        assert!(contains(b, b"verbose_json"));
        assert!(contains(b, b"name=\"language\""));
        assert!(contains(b, b"name=\"prompt\""));
        assert!(contains(b, b"name=\"file\"; filename=\"audio.wav\""));
        assert!(contains(b, b"audio/wav"));
        assert!(contains(b, b"RIFF"));
    }

    #[tokio::test]
    async fn omits_optional_fields_and_auth_when_absent() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"text": "x"})),
            )
            .mount(&server)
            .await;
        let p = OpenAiCompatProvider::new(cfg(&server.uri(), ResponseFormat::Json), None).unwrap();
        let mut r = req(0);
        r.language = Some("auto".into());
        r.prompt = None;
        p.transcribe(r, CancellationToken::new()).await.unwrap();
        let reqs = server.received_requests().await.unwrap();
        assert!(reqs[0].headers.get("authorization").is_none());
        assert!(!contains(&reqs[0].body, b"name=\"language\""));
        assert!(!contains(&reqs[0].body, b"name=\"prompt\""));
    }

    #[tokio::test]
    async fn verbose_json_maps_segments_with_offset() {
        let server = MockServer::start().await;
        let body = serde_json::json!({
            "text": "hello world",
            "segments": [
                {"id": 0, "start": 0.0, "end": 1.2344, "text": " hello ", "avg_logprob": -0.1},
                {"id": 1, "start": 1.5, "end": 2.0, "text": "   "},
                {"id": 2, "start": 2.0, "end": 3.0004, "text": "world"}
            ]
        });
        let out = run(
            &server,
            ResponseTemplate::new(200).set_body_json(body),
            ResponseFormat::VerboseJson,
            30_000,
        )
        .await
        .unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].text, "hello");
        assert_eq!(
            (out[0].start_ms, out[0].end_ms),
            (Some(30_000), Some(31_234))
        );
        assert_eq!(
            (out[1].start_ms, out[1].end_ms),
            (Some(32_000), Some(33_000))
        );
        assert_eq!((out[0].sequence, out[1].sequence), (0, 1));
        assert_eq!(out[1].id, "s1-1");
        assert!(out.iter().all(|s| s.is_final));
        let c = out[0].confidence.unwrap();
        assert!((c - (-0.1f32).exp()).abs() < 1e-4);
        assert!(out[1].confidence.is_none());
    }

    #[tokio::test]
    async fn verbose_json_without_segments_uses_text() {
        let server = MockServer::start().await;
        let out = run(
            &server,
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"text": " all of it "})),
            ResponseFormat::VerboseJson,
            1_000,
        )
        .await
        .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "all of it");
        assert_eq!((out[0].start_ms, out[0].end_ms), (Some(1_000), Some(2_000)));
    }

    #[tokio::test]
    async fn json_maps_to_one_segment() {
        let server = MockServer::start().await;
        let out = run(
            &server,
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"text": "plain"})),
            ResponseFormat::Json,
            500,
        )
        .await
        .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "plain");
        assert_eq!((out[0].start_ms, out[0].end_ms), (Some(500), Some(1_500)));
        assert_eq!(out[0].id, "s1-0");
    }

    #[tokio::test]
    async fn empty_text_gives_no_segments() {
        let server = MockServer::start().await;
        let out = run(
            &server,
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"text": "  "})),
            ResponseFormat::Json,
            0,
        )
        .await
        .unwrap();
        assert!(out.is_empty());
    }

    #[tokio::test]
    async fn garbage_body_is_rejected_without_echoing_it() {
        let server = MockServer::start().await;
        let err = run(
            &server,
            ResponseTemplate::new(200).set_body_string("<html>secret page</html>"),
            ResponseFormat::Json,
            0,
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::SttProviderRejected);
        assert!(!err.message.contains("secret page"));
    }

    #[tokio::test]
    async fn http_statuses_map_to_codes() {
        let cases = [
            (401, ErrorCode::CloudProviderAuthFailed, false),
            (403, ErrorCode::CloudProviderAuthFailed, false),
            (404, ErrorCode::SttProviderRejected, false),
            (400, ErrorCode::SttProviderRejected, false),
            (413, ErrorCode::SttProviderRejected, false),
            (415, ErrorCode::SttProviderRejected, false),
            (422, ErrorCode::SttProviderRejected, false),
            (429, ErrorCode::CloudProviderRateLimited, true),
            (500, ErrorCode::SttProviderUnavailable, true),
            (502, ErrorCode::SttProviderUnavailable, true),
            (503, ErrorCode::SttProviderUnavailable, true),
        ];
        for (status, code, retryable) in cases {
            let server = MockServer::start().await;
            let err = run(
                &server,
                ResponseTemplate::new(status).set_body_json(serde_json::json!(
                    {"error": {"message": "nope"}}
                )),
                ResponseFormat::Json,
                0,
            )
            .await
            .unwrap_err();
            assert_eq!(err.code, code, "status {status}");
            assert_eq!(err.retryable, retryable, "status {status}");
            assert_eq!(err.details["status"], serde_json::json!(status));
            assert!(err.message.contains("nope"));
        }
    }

    #[tokio::test]
    async fn provider_message_is_redacted_and_bounded() {
        let server = MockServer::start().await;
        let long = "x".repeat(5_000);
        let msg = format!("Incorrect API key provided: {KEY}. {long}");
        let err = run(
            &server,
            ResponseTemplate::new(401)
                .set_body_json(serde_json::json!({"error": {"message": msg}})),
            ResponseFormat::Json,
            0,
        )
        .await
        .unwrap_err();
        assert!(!err.message.contains(KEY), "{}", err.message);
        assert!(err.message.len() < 400);
    }

    #[tokio::test]
    async fn slow_server_times_out() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"text": "late"}))
                    .set_delay(Duration::from_secs(3)),
            )
            .mount(&server)
            .await;
        let mut c = cfg(&server.uri(), ResponseFormat::Json);
        c.timeout_ms = 200;
        let p = OpenAiCompatProvider::new(c, Some(KEY.into())).unwrap();
        let err = p
            .transcribe(req(0), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::SttProviderTimeout);
        assert!(err.retryable);
    }

    #[tokio::test]
    async fn refused_connection_is_unavailable() {
        let p = provider("http://127.0.0.1:1", ResponseFormat::Json);
        let err = p
            .transcribe(req(0), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::SttProviderUnavailable);
        assert!(err.retryable);
        assert!(!err.message.contains(KEY));
    }

    #[tokio::test]
    async fn oversized_audio_is_rejected_before_sending() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;
        let p = provider(&server.uri(), ResponseFormat::Json);
        let mut r = req(0);
        r.audio = vec![0.0; 16_000 * 60 * 14]; // 14 min is about 26 MB of 16-bit PCM
        let err = p.transcribe(r, CancellationToken::new()).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::SttProviderRejected);
        assert!(!err.retryable);
        assert_eq!(server.received_requests().await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn cancellation_interrupts_a_slow_request() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(10)))
            .mount(&server)
            .await;
        let p = provider(&server.uri(), ResponseFormat::Json);
        let token = CancellationToken::new();
        let t2 = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            t2.cancel();
        });
        let started = std::time::Instant::now();
        assert!(p.transcribe(req(0), token).await.is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn health_check_maps_status() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"data": []})))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let p = provider(&server.uri(), ResponseFormat::Json);
        p.health_check().await.unwrap();
        let reqs = server.received_requests().await.unwrap();
        assert_eq!(
            reqs[0]
                .headers
                .get("authorization")
                .unwrap()
                .to_str()
                .unwrap(),
            format!("Bearer {KEY}")
        );
        Mock::given(method("GET"))
            .and(path("/models"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;
        let err = p.health_check().await.unwrap_err();
        assert_eq!(err.code, ErrorCode::CloudProviderAuthFailed);
    }

    #[test]
    fn debug_output_hides_the_key() {
        let p = provider("https://api.example.com/v1", ResponseFormat::Json);
        let dbg = format!("{p:?}");
        assert!(!dbg.contains(KEY));
        assert!(dbg.contains("redacted"));
    }

    crate::speech_provider_contract!(openai_contract, || {
        OpenAiCompatProvider::new(
            cfg("http://127.0.0.1:1", ResponseFormat::VerboseJson),
            Some(KEY.into()),
        )
        .unwrap()
    });
}
