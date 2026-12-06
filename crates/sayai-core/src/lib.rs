//! Pure Boop domain logic: no I/O, no OS calls, no network.

pub mod ai;
pub mod asr_score;
pub mod benchmark;
pub mod capture_fsm;
pub mod catalogue;
pub mod diagnostics;
pub mod domain;
pub mod error;
pub mod events;
pub mod export;
pub mod fillers;
pub mod hardware;
pub mod hold_key;
pub mod hotkey;
pub mod ipc;
pub mod model_root;
pub mod models_api;
pub mod models_preflight;
pub mod normalize;
pub mod ollama;
pub mod paths;
pub mod permissions;
pub mod policy;
pub mod polish;
pub mod prompts;
pub mod recommend;
pub mod redact;
pub mod ringbuf;
pub mod secrets;
pub mod settings;
pub mod trigger;
pub mod vad;
pub mod voice_control;
pub mod wav;

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-core";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }
}
