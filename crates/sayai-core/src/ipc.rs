//! Request and response types of the history, notes and speech-provider commands.
//! They live here (not in the desktop crate) so ts-rs generates their TypeScript.

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ai::TextAction;
use crate::domain::{CaptureMode, ProcessingLocation};

/// Requested page of history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageArg {
    pub limit: u32,
    pub offset: u32,
}

/// One row of the history list or of search results. Session fields are absent only
/// when a search hit's session no longer exists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryEntry {
    pub transcript_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mode: Option<CaptureMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub started_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub processing_location: Option<ProcessingLocation>,
    /// Preview text for the list, or the snippet for a search hit.
    pub snippet: String,
}

/// Paging for `list_notes`. `limit` is clamped to 1..=100 (default 50).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotesPage {
    #[ts(optional)]
    pub limit: Option<u32>,
    #[ts(optional)]
    pub offset: Option<u32>,
}

/// A saved note (one row of `notes`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Note {
    pub id: String,
    pub session_id: Option<String>,
    pub title: String,
    pub body_markdown: String,
    pub transcript_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// One row of the notes list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoteListItem {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub updated_at: String,
}

/// What the UI sends when saving a speech provider. `api_key` is write-only.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SpeechProviderInput {
    /// Omit to create; the backend generates the id.
    #[serde(default)]
    #[ts(optional)]
    pub id: Option<String>,
    #[ts(type = r#""openai" | "groq" | "custom""#)]
    pub preset: String,
    pub display_name: String,
    #[serde(default)]
    #[ts(optional)]
    pub base_url: Option<String>,
    pub model: String,
    #[serde(default)]
    #[ts(optional, type = r#""verbose_json" | "json""#)]
    pub response_format: Option<String>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub timeout_ms: Option<u64>,
    /// Write-only. Omit or leave empty to keep the stored key.
    #[serde(default, skip_serializing)]
    #[ts(optional)]
    pub api_key: Option<String>,
}

impl fmt::Debug for SpeechProviderInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpeechProviderInput")
            .field("id", &self.id)
            .field("preset", &self.preset)
            .field("display_name", &self.display_name)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .finish_non_exhaustive()
    }
}

/// What the UI gets back about a speech provider. Never the key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SpeechProviderInfo {
    pub id: String,
    #[ts(type = r#""whisper_local" | "openai_compatible""#)]
    pub kind: String,
    pub display_name: String,
    pub preset: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    #[ts(type = r#""local" | "cloud""#)]
    pub location: String,
    pub has_key: bool,
    /// Masked key such as `sk-…a1b2`; never the key.
    pub key_mask: Option<String>,
    pub is_active: bool,
    /// True when no disclosure is needed (local) or the user accepted it (SECURITY_PRIVACY §6).
    pub disclosure_accepted: bool,
}

/// What the UI sends when saving an AI provider (Settings → AI). `api_key` is write-only.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiProviderInput {
    /// Omit to create (`ollama` edits the built-in Ollama entry).
    #[serde(default)]
    #[ts(optional)]
    pub id: Option<String>,
    #[ts(type = r#""openai_compatible_chat" | "anthropic""#)]
    pub kind: String,
    pub display_name: String,
    /// OpenAI-compatible only; defaults to Ollama on this computer.
    #[serde(default)]
    #[ts(optional)]
    pub base_url: Option<String>,
    pub cleanup_model: String,
    pub general_model: String,
    /// Write-only. Omit or leave empty to keep the stored key.
    #[serde(default, skip_serializing)]
    #[ts(optional)]
    pub api_key: Option<String>,
}

impl fmt::Debug for AiProviderInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AiProviderInput")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("display_name", &self.display_name)
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .finish_non_exhaustive()
    }
}

/// An AI provider as Settings → AI shows it. Never the key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiProviderInfo {
    pub id: String,
    #[ts(type = r#""openai_compatible_chat" | "anthropic""#)]
    pub kind: String,
    pub display_name: String,
    pub base_url: Option<String>,
    pub cleanup_model: String,
    pub general_model: String,
    #[ts(type = r#""local" | "cloud""#)]
    pub location: String,
    pub has_key: bool,
    pub key_mask: Option<String>,
    /// The default for AI actions (`activeAiProviderId`).
    pub is_active: bool,
    /// False for an online provider whose disclosure (D1) is still unconfirmed.
    pub disclosure_accepted: bool,
}

/// `run_text_action` arguments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunTextActionArgs {
    /// Defaults to the active AI provider.
    #[serde(default)]
    #[ts(optional)]
    pub provider_id: Option<String>,
    pub action: TextAction,
    pub text: String,
    #[serde(default)]
    #[ts(optional)]
    pub instructions: Option<String>,
    /// Defaults to the provider's cleanup or general model.
    #[serde(default)]
    #[ts(optional)]
    pub model_id: Option<String>,
    /// Where the result is saved (`transcript` or `note`); omit to not save it.
    #[serde(default)]
    #[ts(optional, type = r#""transcript" | "note""#)]
    pub source_type: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub source_id: Option<String>,
}

/// A saved AI result (`ai_results`), listed under the AI panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiResult {
    pub id: String,
    pub source_type: String,
    pub source_id: String,
    pub action: TextAction,
    /// `id@version` of the prompt template.
    pub prompt_template: String,
    pub instructions: Option<String>,
    pub provider_id: String,
    pub model_id: String,
    pub processing_location: ProcessingLocation,
    pub output_text: String,
    #[ts(type = "number | null")]
    pub input_tokens: Option<u64>,
    #[ts(type = "number | null")]
    pub output_tokens: Option<u64>,
    pub created_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_debug_and_serialize_never_show_the_key() {
        let input = SpeechProviderInput {
            id: None,
            preset: "groq".into(),
            display_name: "Groq".into(),
            base_url: None,
            model: "whisper-large-v3".into(),
            response_format: None,
            timeout_ms: None,
            api_key: Some("gsk-secret-value".into()),
        };
        assert!(!format!("{input:?}").contains("gsk-secret-value"));
        assert!(!serde_json::to_string(&input)
            .unwrap()
            .contains("gsk-secret-value"));
    }

    #[test]
    fn input_accepts_omitted_optional_fields() {
        let input: SpeechProviderInput = serde_json::from_str(
            r#"{"preset":"groq","displayName":"Groq","model":"whisper-large-v3","apiKey":"k"}"#,
        )
        .unwrap();
        assert_eq!(input.id, None);
        assert_eq!(input.api_key.as_deref(), Some("k"));
    }

    #[test]
    fn history_entry_omits_missing_session_fields() {
        let hit = HistoryEntry {
            transcript_id: "t1".into(),
            session_id: None,
            mode: None,
            started_at: None,
            duration_ms: None,
            processing_location: None,
            snippet: "[hello] world".into(),
        };
        let v = serde_json::to_value(&hit).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"transcriptId": "t1", "snippet": "[hello] world"})
        );
    }
}
