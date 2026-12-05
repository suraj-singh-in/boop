//! OS permission status shown by onboarding (macOS needs explicit grants).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether the microphone is usable. `Unknown` when the OS can't tell us.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum MicPermission {
    Granted,
    Denied,
    Unknown,
}

/// What Boop may do on this computer right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MacPermissions {
    /// Accessibility: needed for the hold-to-talk key and for typing into other apps.
    pub accessibility: bool,
    pub microphone: MicPermission,
}

impl MacPermissions {
    /// Platforms without per-app permission prompts report everything granted.
    pub const ALL_GRANTED: Self = Self {
        accessibility: true,
        microphone: MicPermission::Granted,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_shape() {
        let json = serde_json::to_value(MacPermissions {
            accessibility: false,
            microphone: MicPermission::Unknown,
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"accessibility": false, "microphone": "unknown"})
        );
    }

    #[test]
    fn all_granted_is_granted() {
        let p = std::hint::black_box(MacPermissions::ALL_GRANTED);
        assert!(p.accessibility);
        assert_eq!(p.microphone, MicPermission::Granted);
    }
}
