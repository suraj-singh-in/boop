//! Maps macOS virtual key codes (`kVK_*`) and modifier flags to [`PhysicalKey`].
//!
//! Pure and OS-independent so it is unit-tested on every platform; only
//! `macos.rs` feeds it real CGEvents.
//!
//! Non-modifier keys become `PhysicalKey::Other(n)`. Letters and F-keys reuse the
//! Windows virtual-key numbers (`'A'..='Z'` = 0x41.., F1 = 0x70..) so the same
//! detector rules behave alike; every other key is `0x1000 | keycode`, which can't
//! collide with those.

use sayai_core::hold_key::PhysicalKey;

pub const KVK_COMMAND: u32 = 0x37;
pub const KVK_RIGHT_COMMAND: u32 = 0x36;
pub const KVK_SHIFT: u32 = 0x38;
pub const KVK_RIGHT_SHIFT: u32 = 0x3C;
pub const KVK_OPTION: u32 = 0x3A;
pub const KVK_RIGHT_OPTION: u32 = 0x3D;
pub const KVK_CONTROL: u32 = 0x3B;
pub const KVK_RIGHT_CONTROL: u32 = 0x3E;
pub const KVK_CAPS_LOCK: u32 = 0x39;
/// The Fn / Globe key. It is not a `Modifier`, so it can't be a hold-key trigger
/// yet, but it must still count as "another key was pressed".
pub const KVK_FUNCTION: u32 = 0x3F;

/// `CGEventFlags` generic modifier masks.
pub const FLAG_ALPHA_SHIFT: u64 = 0x0001_0000;
pub const FLAG_SHIFT: u64 = 0x0002_0000;
pub const FLAG_CONTROL: u64 = 0x0004_0000;
pub const FLAG_OPTION: u64 = 0x0008_0000;
pub const FLAG_COMMAND: u64 = 0x0010_0000;
pub const FLAG_FUNCTION: u64 = 0x0080_0000;

/// Device-dependent bits (IOLLEvent.h `NX_DEVICE*KEYMASK`) in the low 16 bits:
/// they say which side's key is held, so releasing one of two Option keys is seen.
const DEV_LCTL: u64 = 0x0001;
const DEV_LSHIFT: u64 = 0x0002;
const DEV_RSHIFT: u64 = 0x0004;
const DEV_LCMD: u64 = 0x0008;
const DEV_RCMD: u64 = 0x0010;
const DEV_LALT: u64 = 0x0020;
const DEV_RALT: u64 = 0x0040;
const DEV_RCTL: u64 = 0x2000;
const DEV_ALL: u64 =
    DEV_LCTL | DEV_LSHIFT | DEV_RSHIFT | DEV_LCMD | DEV_RCMD | DEV_LALT | DEV_RALT | DEV_RCTL;

/// The physical key for a macOS key code.
pub fn physical_key(keycode: u32) -> PhysicalKey {
    match keycode {
        KVK_CONTROL => PhysicalKey::LCtrl,
        KVK_RIGHT_CONTROL => PhysicalKey::RCtrl,
        KVK_OPTION => PhysicalKey::LAlt,
        KVK_RIGHT_OPTION => PhysicalKey::RAlt,
        KVK_SHIFT => PhysicalKey::LShift,
        KVK_RIGHT_SHIFT => PhysicalKey::RShift,
        // Command takes the role of the Windows key.
        KVK_COMMAND => PhysicalKey::LWin,
        KVK_RIGHT_COMMAND => PhysicalKey::RWin,
        KVK_CAPS_LOCK => PhysicalKey::CapsLock,
        other => PhysicalKey::Other(other_code(other)),
    }
}

/// Whether `keycode` arrives as a `flagsChanged` event (a modifier, not a normal key).
pub fn is_modifier_keycode(keycode: u32) -> bool {
    matches!(
        keycode,
        KVK_COMMAND
            | KVK_RIGHT_COMMAND
            | KVK_SHIFT
            | KVK_RIGHT_SHIFT
            | KVK_OPTION
            | KVK_RIGHT_OPTION
            | KVK_CONTROL
            | KVK_RIGHT_CONTROL
            | KVK_CAPS_LOCK
            | KVK_FUNCTION
    )
}

fn other_code(keycode: u32) -> u32 {
    let letter = match keycode {
        0x00 => 'A',
        0x0B => 'B',
        0x08 => 'C',
        0x02 => 'D',
        0x0E => 'E',
        0x03 => 'F',
        0x05 => 'G',
        0x04 => 'H',
        0x22 => 'I',
        0x26 => 'J',
        0x28 => 'K',
        0x25 => 'L',
        0x2E => 'M',
        0x2D => 'N',
        0x1F => 'O',
        0x23 => 'P',
        0x0C => 'Q',
        0x0F => 'R',
        0x01 => 'S',
        0x11 => 'T',
        0x20 => 'U',
        0x09 => 'V',
        0x0D => 'W',
        0x07 => 'X',
        0x10 => 'Y',
        0x06 => 'Z',
        _ => '\0',
    };
    if letter != '\0' {
        return letter as u32;
    }
    // F1..F12 -> VK_F1 (0x70) ..
    let f_index = match keycode {
        0x7A => Some(0),
        0x78 => Some(1),
        0x63 => Some(2),
        0x76 => Some(3),
        0x60 => Some(4),
        0x61 => Some(5),
        0x62 => Some(6),
        0x64 => Some(7),
        0x65 => Some(8),
        0x6D => Some(9),
        0x67 => Some(10),
        0x6F => Some(11),
        _ => None,
    };
    match f_index {
        Some(i) => 0x70 + i,
        None => 0x1000 | keycode,
    }
}

/// Whether the modifier key `keycode` is down, given the event's `CGEventFlags`.
///
/// Uses the generic mask, refined by the device-dependent side bits when the
/// system provides them. Caps Lock reports its latched state (`AlphaShift`).
pub fn modifier_is_down(keycode: u32, flags: u64) -> bool {
    let (generic, device) = match keycode {
        KVK_COMMAND => (FLAG_COMMAND, DEV_LCMD),
        KVK_RIGHT_COMMAND => (FLAG_COMMAND, DEV_RCMD),
        KVK_SHIFT => (FLAG_SHIFT, DEV_LSHIFT),
        KVK_RIGHT_SHIFT => (FLAG_SHIFT, DEV_RSHIFT),
        KVK_OPTION => (FLAG_OPTION, DEV_LALT),
        KVK_RIGHT_OPTION => (FLAG_OPTION, DEV_RALT),
        KVK_CONTROL => (FLAG_CONTROL, DEV_LCTL),
        KVK_RIGHT_CONTROL => (FLAG_CONTROL, DEV_RCTL),
        KVK_CAPS_LOCK => return flags & FLAG_ALPHA_SHIFT != 0,
        KVK_FUNCTION => return flags & FLAG_FUNCTION != 0,
        _ => return false,
    };
    if flags & generic == 0 {
        return false;
    }
    // No side bits at all (synthetic events): trust the generic mask.
    flags & DEV_ALL == 0 || flags & device != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_keys_map_to_sides() {
        assert_eq!(physical_key(0x3B), PhysicalKey::LCtrl);
        assert_eq!(physical_key(0x3E), PhysicalKey::RCtrl);
        assert_eq!(physical_key(0x3A), PhysicalKey::LAlt);
        assert_eq!(physical_key(0x3D), PhysicalKey::RAlt, "Right Option");
        assert_eq!(physical_key(0x38), PhysicalKey::LShift);
        assert_eq!(physical_key(0x3C), PhysicalKey::RShift);
        assert_eq!(physical_key(0x37), PhysicalKey::LWin, "Left Command");
        assert_eq!(physical_key(0x36), PhysicalKey::RWin, "Right Command");
        assert_eq!(physical_key(0x39), PhysicalKey::CapsLock);
    }

    #[test]
    fn letters_and_f_keys_reuse_windows_codes() {
        assert_eq!(physical_key(0x00), PhysicalKey::Other(0x41)); // A
        assert_eq!(physical_key(0x08), PhysicalKey::Other(0x43)); // C
        assert_eq!(physical_key(0x09), PhysicalKey::Other(0x56)); // V
        assert_eq!(physical_key(0x06), PhysicalKey::Other(0x5A)); // Z
        assert_eq!(physical_key(0x7A), PhysicalKey::Other(0x70)); // F1
        assert_eq!(physical_key(0x6F), PhysicalKey::Other(0x7B)); // F12
    }

    #[test]
    fn all_26_letters_are_distinct() {
        let mut seen = std::collections::HashSet::new();
        for code in 0..=0x32_u32 {
            if let PhysicalKey::Other(n) = physical_key(code) {
                if (0x41..=0x5A).contains(&n) {
                    assert!(seen.insert(n), "duplicate letter for keycode {code:#x}");
                }
            }
        }
        assert_eq!(seen.len(), 26);
    }

    #[test]
    fn other_keys_do_not_collide_with_letters() {
        // Space (0x31), Return (0x24), Fn
        assert_eq!(physical_key(0x31), PhysicalKey::Other(0x1031));
        assert_eq!(physical_key(0x24), PhysicalKey::Other(0x1024));
        assert_eq!(physical_key(KVK_FUNCTION), PhysicalKey::Other(0x103F));
    }

    #[test]
    fn modifier_keycodes_are_flagged() {
        for k in [0x37, 0x36, 0x38, 0x3C, 0x3A, 0x3D, 0x3B, 0x3E, 0x39, 0x3F] {
            assert!(is_modifier_keycode(k), "{k:#x}");
        }
        assert!(!is_modifier_keycode(0x00));
        assert!(!is_modifier_keycode(0x31));
    }

    #[test]
    fn right_option_down_and_up() {
        // Right Option held: generic Option mask + right device bit.
        assert!(modifier_is_down(KVK_RIGHT_OPTION, FLAG_OPTION | DEV_RALT));
        // Released: both gone.
        assert!(!modifier_is_down(KVK_RIGHT_OPTION, 0));
    }

    #[test]
    fn releasing_one_side_while_the_other_is_held() {
        let flags = FLAG_OPTION | DEV_LALT; // left still held, right released
        assert!(modifier_is_down(KVK_OPTION, flags));
        assert!(!modifier_is_down(KVK_RIGHT_OPTION, flags));
    }

    #[test]
    fn synthetic_events_without_side_bits_use_the_generic_mask() {
        assert!(modifier_is_down(KVK_RIGHT_SHIFT, FLAG_SHIFT));
        assert!(!modifier_is_down(KVK_RIGHT_SHIFT, FLAG_COMMAND));
    }

    #[test]
    fn caps_lock_follows_the_latched_flag() {
        assert!(modifier_is_down(KVK_CAPS_LOCK, FLAG_ALPHA_SHIFT));
        assert!(!modifier_is_down(KVK_CAPS_LOCK, 0));
    }

    #[test]
    fn fn_key_follows_its_flag() {
        assert!(modifier_is_down(KVK_FUNCTION, FLAG_FUNCTION));
        assert!(!modifier_is_down(KVK_FUNCTION, 0));
    }

    #[test]
    fn non_modifier_keycode_is_never_down() {
        assert!(!modifier_is_down(0x00, u64::MAX));
    }
}
