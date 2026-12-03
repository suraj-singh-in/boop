//! PolicyGate (ARCHITECTURE §6.3): the one place that decides whether a network
//! operation may happen. Providers never decide policy; the coordinator (and later AI
//! actions) call [`PolicyGate::check`] before every provider call.

use std::sync::atomic::{AtomicBool, Ordering};

use sayai_core::domain::ProcessingLocation;
use sayai_core::error::{ErrorAction, ErrorCode, SayAIError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkOp<'a> {
    /// Speech-to-text by a provider at `location` (loopback endpoints are Local).
    Stt {
        provider_id: &'a str,
        location: ProcessingLocation,
    },
    /// AI text action (summaries, polish) by a provider at `location`.
    Ai {
        provider_id: &'a str,
        location: ProcessingLocation,
    },
    /// Model file download; carries no user data.
    ModelDownload { user_initiated: bool },
    /// Remote catalogue refresh (P1).
    CatalogueUpdate,
}

#[derive(Debug, Default)]
pub struct PolicyGate {
    local_only: AtomicBool,
}

impl PolicyGate {
    pub fn new(local_only: bool) -> Self {
        Self {
            local_only: AtomicBool::new(local_only),
        }
    }

    /// Called whenever settings change.
    pub fn set_local_only(&self, on: bool) {
        self.local_only.store(on, Ordering::SeqCst);
    }

    pub fn local_only(&self) -> bool {
        self.local_only.load(Ordering::SeqCst)
    }

    pub fn check(&self, op: NetworkOp<'_>) -> Result<(), SayAIError> {
        check(self.local_only(), op)
    }
}

/// Pure decision, for tests and for the gate.
pub fn check(local_only: bool, op: NetworkOp<'_>) -> Result<(), SayAIError> {
    let blocked = |provider_id: &str| {
        SayAIError::new(
            ErrorCode::LocalOnlyPolicyBlocked,
            "Local-only mode is on, so SayAI won't send this to an online service.",
        )
        .with_action(ErrorAction::UseLocal)
        .with_detail("providerId", provider_id)
    };
    match op {
        NetworkOp::Stt {
            provider_id,
            location: ProcessingLocation::Cloud,
        }
        | NetworkOp::Ai {
            provider_id,
            location: ProcessingLocation::Cloud,
        } if local_only => Err(blocked(provider_id)),
        // Downloads carry no user data; allowed when the user asked (Strict offline: P1).
        NetworkOp::ModelDownload {
            user_initiated: false,
        } if local_only => Err(SayAIError::new(
            ErrorCode::LocalOnlyPolicyBlocked,
            "Local-only mode is on; start the download yourself from Models.",
        )),
        // Background catalogue refreshes would phone home; not in Local-only.
        NetworkOp::CatalogueUpdate if local_only => Err(SayAIError::new(
            ErrorCode::LocalOnlyPolicyBlocked,
            "catalogue updates are off in Local-only mode",
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod policy_tests {
    use super::*;
    use ProcessingLocation::{Cloud, Local};

    #[test]
    fn local_only_blocks_cloud_stt_and_ai_only() {
        let stt = |location| NetworkOp::Stt {
            provider_id: "groq",
            location,
        };
        let ai = |location| NetworkOp::Ai {
            provider_id: "claude",
            location,
        };
        let e = check(true, stt(Cloud)).unwrap_err();
        assert_eq!(e.code, ErrorCode::LocalOnlyPolicyBlocked);
        assert_eq!(e.action, Some(ErrorAction::UseLocal));
        assert_eq!(e.details["providerId"], "groq");
        assert!(check(true, ai(Cloud)).is_err());
        assert!(
            check(true, stt(Local)).is_ok(),
            "whisper / loopback endpoints"
        );
        assert!(check(true, ai(Local)).is_ok(), "Ollama on localhost");
        assert!(check(false, stt(Cloud)).is_ok());
        assert!(check(false, ai(Cloud)).is_ok());
    }

    #[test]
    fn downloads_and_catalogue() {
        assert!(check(
            true,
            NetworkOp::ModelDownload {
                user_initiated: true
            }
        )
        .is_ok());
        assert!(check(
            true,
            NetworkOp::ModelDownload {
                user_initiated: false
            }
        )
        .is_err());
        assert!(check(
            false,
            NetworkOp::ModelDownload {
                user_initiated: false
            }
        )
        .is_ok());
        assert!(check(true, NetworkOp::CatalogueUpdate).is_err());
        assert!(check(false, NetworkOp::CatalogueUpdate).is_ok());
    }

    #[test]
    fn gate_follows_setting_changes() {
        let g = PolicyGate::new(false);
        let op = NetworkOp::Stt {
            provider_id: "groq",
            location: Cloud,
        };
        assert!(g.check(op).is_ok());
        g.set_local_only(true);
        assert!(g.check(op).is_err());
        g.set_local_only(false);
        assert!(g.check(op).is_ok());
    }

    #[test]
    fn loopback_endpoint_classifies_local_but_lookalikes_do_not() {
        use sayai_core::policy::classify_endpoint;
        for (url, expect) in [
            ("http://localhost:11434/v1", Local),
            ("http://127.0.0.1:8080", Local),
            ("http://localhost.example.com/v1", Cloud),
            ("http://192.168.1.20:11434", Cloud),
        ] {
            let location = classify_endpoint(url);
            assert_eq!(location, expect, "{url}");
            let blocked = check(
                true,
                NetworkOp::Ai {
                    provider_id: "x",
                    location,
                },
            )
            .is_err();
            assert_eq!(blocked, expect == Cloud, "{url}");
        }
    }
}
