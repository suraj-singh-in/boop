//! OS permission checks for onboarding (macOS asks the user to grant these).

use sayai_core::permissions::MacPermissions;

#[cfg(target_os = "macos")]
mod mac {
    use sayai_core::permissions::{MacPermissions, MicPermission};

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        /// `Boolean AXIsProcessTrusted(void)`: no prompt, just the current state.
        fn AXIsProcessTrusted() -> u8;
    }

    /// Whether Boop is allowed to observe and send keys (Accessibility).
    pub fn accessibility_trusted() -> bool {
        // SAFETY: a plain query with no arguments and no side effects.
        unsafe { AXIsProcessTrusted() != 0 }
    }

    pub fn current() -> MacPermissions {
        MacPermissions {
            accessibility: accessibility_trusted(),
            // The microphone status needs AVFoundation; the capture error
            // (MIC_PERMISSION_DENIED) already reports a refusal at record time.
            microphone: MicPermission::Unknown,
        }
    }
}

/// Permission status on this computer. Non-macOS: everything is granted.
pub fn mac_permissions() -> MacPermissions {
    #[cfg(target_os = "macos")]
    {
        mac::current()
    }
    #[cfg(not(target_os = "macos"))]
    {
        MacPermissions::ALL_GRANTED
    }
}

/// Accessibility permission (always true outside macOS).
pub fn accessibility_trusted() -> bool {
    #[cfg(target_os = "macos")]
    {
        mac::accessibility_trusted()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn other_platforms_report_everything_granted() {
        assert_eq!(mac_permissions(), MacPermissions::ALL_GRANTED);
        assert!(accessibility_trusted());
    }
}
