//! OS permission status for onboarding (macOS asks for Accessibility and the
//! microphone; other systems report everything granted).

use sayai_core::permissions::MacPermissions;

/// Current permission status. Cheap and side-effect free (no OS prompt).
#[tauri::command]
pub fn mac_permissions() -> MacPermissions {
    sayai_platform::permissions::mac_permissions()
}
