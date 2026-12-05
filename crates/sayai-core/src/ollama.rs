//! Ollama set-up types and the "which small model fits this PC" rule. Pure: no I/O.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::hardware::HardwareProfile;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
/// Windows reports a "8 GB" or "16 GB" machine slightly under the marketing figure
/// (reserved memory), so thresholds sit 0.5 GB below the round numbers.
const RAM_MID_GB: f64 = 7.5;
const RAM_HIGH_GB: f64 = 15.5;
const VRAM_MID_GB: f64 = 3.5;
const VRAM_HIGH_GB: f64 = 7.5;
const MAX_NAME_CHARS: usize = 64;

/// What the app can see of Ollama on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OllamaStatus {
    pub installed: bool,
    pub running: bool,
    /// Names of the models already pulled (empty when not running).
    pub models: Vec<String>,
}

/// Progress of an Ollama install or model pull (events `ollama_install_progress`,
/// `ollama_pull_progress`). `total` is unknown until the server says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OllamaProgress {
    pub status: String,
    #[ts(as = "f64")]
    pub completed: u64,
    #[ts(as = "Option<f64>")]
    pub total: Option<u64>,
}

/// A small model suggested for this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiModelSuggestion {
    pub model: String,
    /// Approximate download size in megabytes.
    pub size_mb: u32,
    pub reason: String,
}

fn pick(model: &str, size_mb: u32, reason: &str) -> AiModelSuggestion {
    AiModelSuggestion {
        model: model.into(),
        size_mb,
        reason: reason.into(),
    }
}

/// Fixed ladder (unknown values count as the smallest tier):
/// - RAM below 8 GB -> gemma3:1b.
/// - RAM 8 GB or more -> gemma3:4b with a 4 GB+ graphics card, else qwen2.5:3b (CPU-friendly).
/// - RAM 16 GB or more and 8 GB+ of graphics memory -> gemma3:12b.
pub fn suggest_ai_model(ram_gb: Option<f64>, vram_gb: Option<f64>) -> AiModelSuggestion {
    let ram = ram_gb.unwrap_or(0.0);
    let vram = vram_gb.unwrap_or(0.0);
    if ram >= RAM_HIGH_GB && vram >= VRAM_HIGH_GB {
        pick(
            "gemma3:12b",
            8100,
            "Your PC has plenty of memory and a strong graphics card, so a larger model will run quickly.",
        )
    } else if ram >= RAM_MID_GB && vram >= VRAM_MID_GB {
        pick(
            "gemma3:4b",
            3300,
            "Good quality for summaries and clean-up, and your graphics card can run it.",
        )
    } else if ram >= RAM_MID_GB {
        pick(
            "qwen2.5:3b",
            1900,
            "A compact model that runs well on the processor alone.",
        )
    } else {
        pick(
            "gemma3:1b",
            800,
            "A very small model that fits comfortably in this PC's memory.",
        )
    }
}

/// Same rule from the hardware scan: total RAM and the largest dedicated GPU memory.
pub fn suggest_for_profile(p: &HardwareProfile) -> AiModelSuggestion {
    let ram = p.memory.total_bytes.value().map(|b| *b as f64 / GIB);
    let vram = p
        .gpus
        .iter()
        .filter(|g| !g.integrated)
        .filter_map(|g| g.dedicated_memory_bytes.value())
        .max()
        .map(|b| *b as f64 / GIB);
    suggest_ai_model(ram, vram)
}

/// A model name is letters, digits and `. : - _ /` only, 1..=64 chars.
pub fn is_valid_model_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_' | '/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_ram_gets_the_tiny_model() {
        assert_eq!(suggest_ai_model(Some(4.0), Some(12.0)).model, "gemma3:1b");
        assert_eq!(suggest_ai_model(Some(7.4), None).model, "gemma3:1b");
    }

    #[test]
    fn unknown_ram_is_treated_as_smallest() {
        assert_eq!(suggest_ai_model(None, Some(16.0)).model, "gemma3:1b");
    }

    #[test]
    fn eight_gb_without_gpu_gets_qwen() {
        assert_eq!(suggest_ai_model(Some(7.6), None).model, "qwen2.5:3b");
        assert_eq!(suggest_ai_model(Some(16.0), Some(2.0)).model, "qwen2.5:3b");
    }

    #[test]
    fn four_gb_gpu_gets_gemma_4b() {
        assert_eq!(suggest_ai_model(Some(16.0), Some(4.0)).model, "gemma3:4b");
        assert_eq!(suggest_ai_model(Some(8.0), Some(3.6)).model, "gemma3:4b");
    }

    #[test]
    fn big_machine_gets_12b_only_with_both_thresholds() {
        assert_eq!(suggest_ai_model(Some(16.0), Some(8.0)).model, "gemma3:12b");
        assert_eq!(suggest_ai_model(Some(15.0), Some(8.0)).model, "gemma3:4b");
        assert_eq!(suggest_ai_model(Some(32.0), Some(6.0)).model, "gemma3:4b");
    }

    #[test]
    fn model_names_are_validated() {
        assert!(is_valid_model_name("gemma3:4b"));
        assert!(is_valid_model_name("library/qwen2.5:3b-instruct_q4"));
        assert!(!is_valid_model_name(""));
        assert!(!is_valid_model_name("a b"));
        assert!(!is_valid_model_name("x;rm"));
        assert!(!is_valid_model_name(&"a".repeat(65)));
        assert!(is_valid_model_name(&"a".repeat(64)));
    }
}
