//! Speech provider contract (API_CONTRACTS §2.1). The registry and the shared
//! contract tests arrive with T-050; the trait and the mock come first because the
//! session coordinator (T-026) needs them.

use async_trait::async_trait;
use sayai_core::domain::{ProcessingLocation, TranscriptSegment};
use sayai_core::error::SayAIError;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpeechCapabilities {
    pub streaming: bool,
    pub partial_results: bool,
    pub word_timestamps: bool,
    pub language_detection: bool,
    pub diarization: bool,
    pub offline: bool,
    pub cancellation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TranscribeRequest {
    pub session_id: String,
    /// Mono samples at `sample_rate_hz`.
    pub audio: Vec<f32>,
    pub sample_rate_hz: u32,
    /// `None` = auto-detect if supported.
    pub language: Option<String>,
    /// Vocabulary hint (P1 dictionary).
    pub prompt: Option<String>,
    /// Chunk start within the session (notes).
    pub offset_ms: u64,
}

#[async_trait]
pub trait SpeechProvider: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    /// Localhost endpoints count as Local.
    fn location(&self) -> ProcessingLocation;
    fn capabilities(&self) -> SpeechCapabilities;
    async fn transcribe(
        &self,
        req: TranscribeRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<TranscriptSegment>, SayAIError>;
    /// Used by "Test connection".
    async fn health_check(&self) -> Result<(), SayAIError>;
    /// Compute backend of a loaded local model (e.g. `vulkan`, `cpu`); `None` for
    /// online providers or before the first transcription.
    fn runtime_backend(&self) -> Option<&'static str> {
        None
    }
    /// Local engines: whether the model is in memory now (it unloads after a while
    /// idle). `false` lets a session start loading it while the user speaks. Online
    /// providers have nothing to load.
    fn is_loaded(&self) -> bool {
        true
    }
}

/// Hinglish: Hindi and English mixed, written in Roman script the way people type it in
/// chats. Whisper has no such language code, so it is sent as Hindi with a Roman-script
/// example as the initial prompt, which steers the output away from Devanagari.
pub const HINGLISH: &str = "hinglish";
const HINGLISH_PROMPT: &str =
    "Haan, main kal office aa raha hoon. Meeting 3 baje hai, please slides ready rakhna. Thank you!";

/// Longest initial prompt we send; Whisper only reads the last ~224 tokens anyway.
const MAX_PROMPT_CHARS: usize = 800;

/// Maps the Spoken-language setting to the request's `(language, prompt)`.
/// `None`/`auto` = let the model detect.
pub fn speech_language(setting: Option<&str>) -> (Option<String>, Option<String>) {
    speech_prompt(setting, &[])
}

/// Like [`speech_language`], plus the user's custom words as a "Vocabulary: …." hint.
/// Entries are trimmed, blanks dropped, duplicates (case-insensitive) removed, and whole
/// entries are dropped from the end so the prompt stays within 800 characters.
pub fn speech_prompt(
    language_setting: Option<&str>,
    vocabulary: &[String],
) -> (Option<String>, Option<String>) {
    let (language, hinglish) = match language_setting {
        None | Some("") | Some("auto") => (None, None),
        Some(HINGLISH) => (Some("hi".to_string()), Some(HINGLISH_PROMPT)),
        Some(code) => (Some(code.to_string()), None),
    };

    let mut seen = std::collections::HashSet::new();
    let words: Vec<&str> = vocabulary
        .iter()
        .map(|w| w.trim())
        .filter(|w| !w.is_empty() && seen.insert(w.to_lowercase()))
        .collect();

    let hinglish_len = hinglish.map_or(0, |h| h.chars().count() + 1);
    let budget = MAX_PROMPT_CHARS.saturating_sub(hinglish_len);
    let mut vocab = String::new();
    for (i, w) in words.iter().enumerate() {
        let prefix = if i == 0 { "Vocabulary: " } else { ", " };
        // +1 for the closing period.
        let needed = vocab.chars().count() + prefix.chars().count() + w.chars().count() + 1;
        if needed > budget {
            break;
        }
        vocab.push_str(prefix);
        vocab.push_str(w);
    }
    if !vocab.is_empty() {
        vocab.push('.');
    }

    let prompt = match (vocab.is_empty(), hinglish) {
        (true, None) => None,
        (true, Some(h)) => Some(h.to_string()),
        (false, None) => Some(vocab),
        (false, Some(h)) => Some(format!("{vocab} {h}")),
    };
    (language, prompt)
}

#[cfg(test)]
mod language_tests {
    use super::*;

    #[test]
    fn hinglish_is_hindi_with_a_roman_script_prompt() {
        let (lang, prompt) = speech_language(Some("hinglish"));
        assert_eq!(lang.as_deref(), Some("hi"));
        let prompt = prompt.unwrap_or_default();
        assert!(prompt.is_ascii(), "prompt must be Roman script");
        assert!(prompt.contains("Haan"));
    }

    #[test]
    fn other_settings_pass_through() {
        assert_eq!(speech_language(None), (None, None));
        assert_eq!(speech_language(Some("auto")), (None, None));
        assert_eq!(speech_language(Some("hi")), (Some("hi".into()), None));
        assert_eq!(speech_language(Some("en")), (Some("en".into()), None));
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|w| (*w).to_string()).collect()
    }

    #[test]
    fn empty_vocabulary_gives_no_prompt() {
        assert_eq!(speech_prompt(None, &[]), (None, None));
        assert_eq!(
            speech_prompt(Some("en"), &words(&["", "  "])),
            (Some("en".into()), None)
        );
    }

    #[test]
    fn vocabulary_is_trimmed_and_deduped_case_insensitively() {
        let (lang, prompt) = speech_prompt(
            None,
            &words(&[" SayAI ", "kubernetes", "sayai", "Kubernetes"]),
        );
        assert_eq!(lang, None);
        assert_eq!(prompt.as_deref(), Some("Vocabulary: SayAI, kubernetes."));
    }

    #[test]
    fn hinglish_follows_the_vocabulary() {
        let (lang, prompt) = speech_prompt(Some("hinglish"), &words(&["SayAI"]));
        assert_eq!(lang.as_deref(), Some("hi"));
        assert_eq!(
            prompt,
            Some(format!("Vocabulary: SayAI. {HINGLISH_PROMPT}"))
        );
    }

    #[test]
    fn prompt_is_capped_at_800_chars_keeping_whole_words() {
        let list: Vec<String> = (0..200).map(|i| format!("Word{i:03}xxxxxxxxx")).collect();
        let (_, prompt) = speech_prompt(Some("hinglish"), &list);
        let prompt = prompt.unwrap_or_default();
        assert!(prompt.chars().count() <= 800);
        assert!(prompt.ends_with(HINGLISH_PROMPT));
        assert!(prompt.contains("Word000xxxxxxxxx, Word001xxxxxxxxx"));
        let vocab = prompt.trim_end_matches(HINGLISH_PROMPT).trim_end();
        let vocab = vocab
            .trim_start_matches("Vocabulary: ")
            .trim_end_matches('.');
        assert!(
            vocab.split(", ").all(|w| w.len() == 16),
            "no word was cut: {vocab}"
        );
        assert!(!prompt.contains("Word199"));
    }
}
