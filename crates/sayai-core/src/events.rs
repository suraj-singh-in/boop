//! Event payloads sent from the Rust core to the UI (API_CONTRACTS §6).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::{CaptureMode, CaptureStatus, ProcessingLocation};
use crate::error::SayAIError;

/// Event names, shared by emitters and tests.
pub const CAPTURE_STATE_CHANGED: &str = "capture_state_changed";
pub const AUDIO_LEVEL: &str = "audio_level";

/// `capture_state_changed` payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CaptureState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mode: Option<CaptureMode>,
    pub status: CaptureStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub provider_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub processing_location: Option<ProcessingLocation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub elapsed_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<SayAIError>,
}

impl CaptureState {
    pub fn idle() -> Self {
        Self {
            session_id: None,
            mode: None,
            status: CaptureStatus::Idle,
            provider_id: None,
            processing_location: None,
            elapsed_ms: None,
            error: None,
        }
    }
}

pub const TRANSCRIPT_FINAL: &str = "transcript_final";

/// `transcript_final` payload: one finished segment, sent as soon as its chunk is
/// transcribed (notes stream segments while recording continues).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TranscriptFinal {
    pub session_id: String,
    pub segment: crate::domain::TranscriptSegment,
}

pub const INSERTION_RESULT: &str = "insertion_result";
pub const TRANSCRIPT_COMPLETED: &str = "transcript_completed";

/// `insertion_result` payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InsertionResultEvent {
    pub session_id: String,
    pub outcome: crate::domain::InsertOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<SayAIError>,
}

/// `transcript_completed` payload. `transcript_id` is unset until persistence (T-056).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TranscriptCompleted {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub transcript_id: Option<String>,
    pub display_text: String,
}

/// `audio_level` payload: linear levels in 0..=1, about 15 per second.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AudioLevel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub session_id: Option<String>,
    pub rms: f32,
    pub peak: f32,
}

impl AudioLevel {
    /// From dBFS (as the capture pump reports) to linear, clamped to 0..=1.
    pub fn from_dbfs(session_id: Option<String>, rms_dbfs: f32, peak_dbfs: f32) -> Self {
        let lin = |db: f32| 10_f32.powf(db / 20.0).clamp(0.0, 1.0);
        Self {
            session_id,
            rms: lin(rms_dbfs),
            peak: lin(peak_dbfs),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn idle_state_json_is_minimal() {
        assert_eq!(
            serde_json::to_value(CaptureState::idle()).unwrap(),
            json!({ "status": "idle" })
        );
    }

    #[test]
    fn capturing_state_json_is_camel_case() {
        let s = CaptureState {
            session_id: Some("s1".into()),
            mode: Some(CaptureMode::Dictation),
            status: CaptureStatus::Capturing,
            provider_id: Some("whisper-local".into()),
            processing_location: Some(ProcessingLocation::Local),
            elapsed_ms: Some(4000),
            error: None,
        };
        assert_eq!(
            serde_json::to_value(s).unwrap(),
            json!({
                "sessionId": "s1", "mode": "dictation", "status": "capturing",
                "providerId": "whisper-local", "processingLocation": "local", "elapsedMs": 4000
            })
        );
    }

    #[test]
    fn level_from_dbfs() {
        let l = AudioLevel::from_dbfs(None, -20.0, 0.0);
        assert!((l.rms - 0.1).abs() < 1e-4);
        assert!((l.peak - 1.0).abs() < 1e-6);
        assert_eq!(AudioLevel::from_dbfs(None, -100.0, 6.0).peak, 1.0);
        assert!(AudioLevel::from_dbfs(None, -100.0, -100.0).rms < 1e-4);
    }
}

/// Streamed text of an AI action.
pub const AI_DELTA: &str = "ai_delta";
/// An AI action finished; `result_id` is set when it was saved.
pub const AI_COMPLETED: &str = "ai_completed";
/// An AI action failed (not sent for a cancelled one).
pub const AI_FAILED: &str = "ai_failed";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiDelta {
    pub request_id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiCompleted {
    pub request_id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub result_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub usage: Option<crate::ai::TokenUsage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiFailed {
    pub request_id: String,
    pub error: crate::error::SayAIError,
}

/// A short, non-blocking message for the user (e.g. "Polish skipped: …"). Shown as a toast.
pub const NOTICE: &str = "notice";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Notice {
    pub message: String,
}
