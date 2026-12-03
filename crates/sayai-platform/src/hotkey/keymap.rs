//! Maps Windows virtual-key codes from the low-level hook to [`PhysicalKey`].
//!
//! Pure and OS-independent so it can be unit-tested anywhere.

use sayai_core::hold_key::PhysicalKey;

/// `KBDLLHOOKSTRUCT.flags` bit for extended keys (right-hand Ctrl/Alt).
pub const LLKHF_EXTENDED: u32 = 0x01;
/// `KBDLLHOOKSTRUCT.flags` bit for software-injected events.
pub const LLKHF_INJECTED: u32 = 0x10;

const VK_CAPITAL: u32 = 0x14;
const VK_SHIFT: u32 = 0x10;
const VK_CONTROL: u32 = 0x11;
const VK_MENU: u32 = 0x12;
const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;
const VK_LSHIFT: u32 = 0xA0;
const VK_RSHIFT: u32 = 0xA1;
const VK_LCONTROL: u32 = 0xA2;
const VK_RCONTROL: u32 = 0xA3;
const VK_LMENU: u32 = 0xA4;
const VK_RMENU: u32 = 0xA5;

/// Low-level hooks normally report side-specific codes; the generic ones are mapped
/// with the extended flag (set for the right-hand Ctrl/Alt).
pub fn physical_key(vk: u32, flags: u32) -> PhysicalKey {
    let extended = flags & LLKHF_EXTENDED != 0;
    match vk {
        VK_LCONTROL => PhysicalKey::LCtrl,
        VK_RCONTROL => PhysicalKey::RCtrl,
        VK_CONTROL if extended => PhysicalKey::RCtrl,
        VK_CONTROL => PhysicalKey::LCtrl,
        VK_LMENU => PhysicalKey::LAlt,
        VK_RMENU => PhysicalKey::RAlt,
        VK_MENU if extended => PhysicalKey::RAlt,
        VK_MENU => PhysicalKey::LAlt,
        VK_LSHIFT | VK_SHIFT => PhysicalKey::LShift,
        VK_RSHIFT => PhysicalKey::RShift,
        VK_LWIN => PhysicalKey::LWin,
        VK_RWIN => PhysicalKey::RWin,
        VK_CAPITAL => PhysicalKey::CapsLock,
        other => PhysicalKey::Other(other),
    }
}

pub fn is_injected(flags: u32) -> bool {
    flags & LLKHF_INJECTED != 0
}

/// Whether the hook should stop this key event reaching Windows. Only a physical
/// Caps Lock, and only while it is the trigger: otherwise every dictation would
/// toggle capitals. Our own replayed tap (injected) passes through. Every other key
/// always passes — SayAI never swallows typing.
pub fn should_suppress(key: PhysicalKey, injected: bool, caps_is_trigger: bool) -> bool {
    caps_is_trigger && !injected && key == PhysicalKey::CapsLock
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_specific_codes() {
        assert_eq!(physical_key(0xA2, 0), PhysicalKey::LCtrl);
        assert_eq!(physical_key(0xA3, LLKHF_EXTENDED), PhysicalKey::RCtrl);
        assert_eq!(physical_key(0xA4, 0), PhysicalKey::LAlt);
        assert_eq!(physical_key(0xA5, LLKHF_EXTENDED), PhysicalKey::RAlt);
        assert_eq!(physical_key(0xA0, 0), PhysicalKey::LShift);
        assert_eq!(physical_key(0xA1, 0), PhysicalKey::RShift);
        assert_eq!(physical_key(0x5B, LLKHF_EXTENDED), PhysicalKey::LWin);
        assert_eq!(physical_key(0x5C, LLKHF_EXTENDED), PhysicalKey::RWin);
    }

    #[test]
    fn generic_codes_use_extended_flag() {
        assert_eq!(physical_key(0x11, 0), PhysicalKey::LCtrl);
        assert_eq!(physical_key(0x11, LLKHF_EXTENDED), PhysicalKey::RCtrl);
        assert_eq!(physical_key(0x12, LLKHF_EXTENDED), PhysicalKey::RAlt);
    }

    #[test]
    fn other_keys_keep_their_code() {
        assert_eq!(physical_key(0x43, 0), PhysicalKey::Other(0x43)); // C
        assert_eq!(physical_key(0x56, 0), PhysicalKey::Other(0x56)); // V
        assert_eq!(physical_key(0x14, 0), PhysicalKey::CapsLock);
    }

    #[test]
    fn only_physical_caps_lock_is_suppressed_and_only_as_trigger() {
        assert!(should_suppress(PhysicalKey::CapsLock, false, true));
        assert!(
            !should_suppress(PhysicalKey::CapsLock, true, true),
            "our replay"
        );
        assert!(
            !should_suppress(PhysicalKey::CapsLock, false, false),
            "not the trigger"
        );
        for k in [
            PhysicalKey::LCtrl,
            PhysicalKey::Other(0x41),
            PhysicalKey::LShift,
        ] {
            assert!(!should_suppress(k, false, true), "{k:?}");
        }
    }

    #[test]
    fn injected_flag() {
        assert!(is_injected(LLKHF_INJECTED));
        assert!(is_injected(LLKHF_INJECTED | LLKHF_EXTENDED));
        assert!(!is_injected(LLKHF_EXTENDED));
    }
}
