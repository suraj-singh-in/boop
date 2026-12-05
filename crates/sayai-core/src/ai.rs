//! AI text-action types shared by `sayai-ai`, the desktop commands and the UI
//! (API_CONTRACTS §3.1). Kept here so ts-rs generates their TypeScript.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What to do with a transcript or note (UI_SPEC §8 action chips).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TextAction {
    /// Fix punctuation, casing and filler words without changing meaning (auto-polish).
    Cleanup,
    Summarize,
    ExtractActions,
    Rewrite,
    Outline,
    Custom,
    /// Command mode: apply a spoken instruction to the selected text (or, with nothing
    /// selected, write what it asks for).
    Command,
    /// Voice control fallback (ADR-020): map a spoken phrase to one computer action, as JSON.
    VoiceControl,
}

impl TextAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cleanup => "cleanup",
            Self::Summarize => "summarize",
            Self::ExtractActions => "extract_actions",
            Self::Rewrite => "rewrite",
            Self::Outline => "outline",
            Self::Custom => "custom",
            Self::Command => "command",
            Self::VoiceControl => "voice_control",
        }
    }

    /// Rewrite, Custom and Command need the user's instructions.
    pub fn needs_instructions(self) -> bool {
        matches!(self, Self::Rewrite | Self::Custom | Self::Command)
    }
}

/// A model an AI provider offers (from `/models` or a fixed list).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiModelInfo {
    pub id: String,
    pub display_name: String,
}

/// Tokens used by one request, when the provider reports them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TokenUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_names_match_serde() {
        for a in [
            TextAction::Cleanup,
            TextAction::Summarize,
            TextAction::ExtractActions,
            TextAction::Rewrite,
            TextAction::Outline,
            TextAction::Custom,
            TextAction::Command,
            TextAction::VoiceControl,
        ] {
            assert_eq!(serde_json::to_value(a).unwrap(), a.as_str());
        }
    }

    #[test]
    fn only_rewrite_and_custom_need_instructions() {
        assert!(TextAction::Rewrite.needs_instructions());
        assert!(TextAction::Custom.needs_instructions());
        assert!(TextAction::Command.needs_instructions());
        assert!(!TextAction::Cleanup.needs_instructions());
        assert!(!TextAction::Summarize.needs_instructions());
    }
}
