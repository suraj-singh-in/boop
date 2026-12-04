use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Capture mode for the microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CaptureMode {
    Dictation,
    Note,
    Caption,
    Command,
}

/// Current status of the capture process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CaptureStatus {
    Idle,
    Starting,
    Capturing,
    Paused,
    Finalizing,
    Processing,
    Inserting,
    Completed,
    Cancelled,
    Failed,
}

/// Where the transcript is processed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProcessingLocation {
    Local,
    Cloud,
}

/// Audio sample format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SampleFormat {
    F32,
    I16,
}

/// How a transcript reached the target app (`insertion_result` event).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InsertOutcome {
    Pasted,
    Typed,
    /// Left on the clipboard for the user to paste (blocked or failed input).
    CopiedOnly,
    /// SayAI itself was focused; the UI shows the text instead.
    SkippedSelfFocused,
    Failed,
}

/// A microphone the user can pick in Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InputDeviceInfo {
    /// Stable id to store in settings (`inputDeviceId`).
    pub id: String,
    /// Human-readable name shown in the device picker.
    pub name: String,
    pub is_default: bool,
}

/// Audio format used for capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AudioFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_format: SampleFormat,
}

/// A single transcript segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TranscriptSegment {
    pub id: String,
    pub session_id: String,
    pub sequence: u32,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub start_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub end_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub speaker_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub confidence: Option<f32>,
    pub is_final: bool,
}

/// A full transcript document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TranscriptDocument {
    pub id: String,
    pub session_id: String,
    pub raw_text: String,
    pub normalized_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub polished_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub edited_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub language: Option<String>,
    pub segments: Vec<TranscriptSegment>,
    pub provider_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub model_id: Option<String>,
    pub processing_location: ProcessingLocation,
    pub created_at: String,
}

impl TranscriptDocument {
    /// The text SayAI shows and inserts: edited > polished > normalized.
    pub fn display_text(&self) -> &str {
        self.edited_text
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                self.polished_text
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or(&self.normalized_text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_str, json, to_string, to_value};

    fn doc() -> TranscriptDocument {
        TranscriptDocument {
            id: "d1".to_string(),
            session_id: "s1".to_string(),
            raw_text: "raw".to_string(),
            normalized_text: "normalized".to_string(),
            polished_text: None,
            edited_text: None,
            language: None,
            segments: Vec::new(),
            provider_id: "whisper".to_string(),
            model_id: None,
            processing_location: ProcessingLocation::Local,
            created_at: "2026-12-03T10:00:00Z".to_string(),
        }
    }

    #[test]
    fn display_text_prefers_edited() {
        let mut d = doc();
        d.polished_text = Some("polished".to_string());
        d.edited_text = Some("edited".to_string());
        assert_eq!(d.display_text(), "edited");
    }

    #[test]
    fn display_text_falls_back_to_polished() {
        let mut d = doc();
        d.polished_text = Some("polished".to_string());
        d.edited_text = None;
        assert_eq!(d.display_text(), "polished");
    }

    #[test]
    fn display_text_falls_back_to_normalized() {
        let d = doc();
        assert_eq!(d.display_text(), "normalized");
    }

    #[test]
    fn display_text_ignores_blank_edits() {
        let mut d = doc();
        d.polished_text = Some("polished".to_string());
        d.edited_text = Some("   ".to_string());
        assert_eq!(d.display_text(), "polished");
    }

    #[test]
    fn capture_status_serializes_snake_case() {
        assert_eq!(
            to_string(&CaptureStatus::Finalizing).unwrap(),
            "\"finalizing\""
        );
    }

    #[test]
    fn sample_format_serializes_lowercase() {
        assert_eq!(to_string(&SampleFormat::F32).unwrap(), "\"f32\"");
    }

    #[test]
    fn segment_json_is_camel_case_and_omits_none() {
        let seg = TranscriptSegment {
            id: "g1".to_string(),
            session_id: "s1".to_string(),
            sequence: 0,
            text: "hi".to_string(),
            start_ms: Some(0),
            end_ms: Some(1500),
            speaker_id: None,
            confidence: None,
            is_final: true,
        };
        let val = to_value(&seg).unwrap();
        assert_eq!(
            val,
            json!({
                "id": "g1",
                "sessionId": "s1",
                "sequence": 0,
                "text": "hi",
                "startMs": 0,
                "endMs": 1500,
                "isFinal": true
            })
        );
    }

    #[test]
    fn document_round_trips() {
        let mut d = doc();
        d.polished_text = Some("polished".to_string());
        let seg = TranscriptSegment {
            id: "g1".to_string(),
            session_id: "s1".to_string(),
            sequence: 0,
            text: "hi".to_string(),
            start_ms: Some(0),
            end_ms: Some(1500),
            speaker_id: None,
            confidence: None,
            is_final: true,
        };
        d.segments = vec![seg];
        let json_str = to_string(&d).unwrap();
        let d2: TranscriptDocument = from_str(&json_str).unwrap();
        assert_eq!(d, d2);
    }
}

/// Totals for the Home screen (S6): dictations since a point in time, and all notes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsageStats {
    /// Words in dictations started at or after `since`.
    #[ts(type = "number")]
    pub words_dictated: u64,
    /// Recording time of those dictations.
    #[ts(type = "number")]
    pub dictation_ms: u64,
    #[ts(type = "number")]
    pub dictations: u64,
    /// All notes, regardless of date.
    #[ts(type = "number")]
    pub notes: u64,
}
