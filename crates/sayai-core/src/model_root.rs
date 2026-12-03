//! Where models are stored (ADR-016): a suggested default the user can change.
//!
//! Suggest a folder on the local, non-Windows drive with the most free space
//! (models are large; the system drive is often the smallest SSD), falling back to
//! `%LOCALAPPDATA%\SayAI\models` when no other drive has room.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A non-system drive needs at least this much free space to be suggested.
pub const MIN_SUGGESTED_FREE_BYTES: u64 = 10_000_000_000;

/// Folder created under the chosen drive or app-data directory.
const SUFFIX: &str = r"SayAI\models";

/// One drive as the platform reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveInfo {
    /// Root path such as `D:\`.
    pub root: String,
    /// Local fixed disk (not removable, network, optical or RAM disk).
    pub fixed: bool,
    pub free_bytes: Option<u64>,
}

/// `get_model_root` result for the Settings and onboarding screens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelRootInfo {
    /// Folder models are downloaded to now.
    pub current: String,
    /// What SayAI would pick on this computer.
    pub suggested: String,
    /// Free space where `current` lives, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub free_bytes: Option<u64>,
}

fn drive_letter(root: &str) -> Option<char> {
    root.chars()
        .next()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
}

fn join(base: &str, suffix: &str) -> String {
    if base.ends_with('\\') || base.ends_with('/') {
        format!("{base}{suffix}")
    } else {
        format!("{base}\\{suffix}")
    }
}

/// Suggests the model folder. `system_root` is the Windows drive (e.g. `C:\`);
/// `local_app_data` is `%LOCALAPPDATA%`.
pub fn suggest_model_root(drives: &[DriveInfo], system_root: &str, local_app_data: &str) -> String {
    let system = drive_letter(system_root);
    drives
        .iter()
        .filter(|d| d.fixed && drive_letter(&d.root).is_some() && drive_letter(&d.root) != system)
        .filter_map(|d| {
            d.free_bytes
                .filter(|&f| f >= MIN_SUGGESTED_FREE_BYTES)
                .map(|f| (f, d))
        })
        // Most free space wins; ties go to the earlier drive letter.
        .max_by(|(fa, a), (fb, b)| fa.cmp(fb).then_with(|| b.root.cmp(&a.root)))
        .map(|(_, d)| join(&d.root, SUFFIX))
        .unwrap_or_else(|| join(local_app_data, SUFFIX))
}

#[cfg(test)]
mod model_root_tests {
    use super::*;

    const GB: u64 = 1_000_000_000;
    const APPDATA: &str = r"C:\Users\me\AppData\Local";

    fn drive(root: &str, fixed: bool, free_gb: Option<u64>) -> DriveInfo {
        DriveInfo {
            root: root.into(),
            fixed,
            free_bytes: free_gb.map(|g| g * GB),
        }
    }

    #[test]
    fn this_laptop_gets_d() {
        // C: 13.5 GB, D: 120 GB, G: 12.8 GB (measured 2026-12-04).
        let drives = [
            drive(r"C:\", true, Some(13)),
            drive(r"D:\", true, Some(120)),
            drive(r"G:\", true, Some(12)),
        ];
        assert_eq!(
            suggest_model_root(&drives, r"C:\", APPDATA),
            r"D:\SayAI\models"
        );
    }

    #[test]
    fn single_drive_pc_uses_app_data() {
        let drives = [drive(r"C:\", true, Some(400))];
        assert_eq!(
            suggest_model_root(&drives, r"C:\", APPDATA),
            r"C:\Users\me\AppData\Local\SayAI\models"
        );
    }

    #[test]
    fn skips_removable_full_and_unknown_drives() {
        let drives = [
            drive(r"E:\", false, Some(900)), // USB stick
            drive(r"F:\", true, Some(5)),    // nearly full
            drive(r"H:\", true, None),       // unreadable
        ];
        assert_eq!(
            suggest_model_root(&drives, r"C:\", APPDATA),
            r"C:\Users\me\AppData\Local\SayAI\models"
        );
    }

    #[test]
    fn most_free_wins_and_ties_prefer_earlier_letter() {
        let drives = [
            drive(r"E:\", true, Some(50)),
            drive(r"D:\", true, Some(50)),
            drive(r"F:\", true, Some(20)),
        ];
        assert_eq!(
            suggest_model_root(&drives, r"C:\", APPDATA),
            r"D:\SayAI\models"
        );
    }

    #[test]
    fn system_drive_is_never_suggested_directly() {
        let drives = [
            drive(r"D:\", true, Some(500)),
            drive(r"C:\", true, Some(900)),
        ];
        // Windows installed on D: this time.
        assert_eq!(
            suggest_model_root(&drives, r"d:\", r"D:\Users\me\AppData\Local"),
            r"C:\SayAI\models"
        );
    }

    #[test]
    fn exactly_the_threshold_qualifies() {
        let drives = [DriveInfo {
            root: r"D:\".into(),
            fixed: true,
            free_bytes: Some(MIN_SUGGESTED_FREE_BYTES),
        }];
        assert_eq!(
            suggest_model_root(&drives, r"C:\", APPDATA),
            r"D:\SayAI\models"
        );
    }

    #[test]
    fn info_json_shape() {
        let info = ModelRootInfo {
            current: r"D:\SayAI\models".into(),
            suggested: r"D:\SayAI\models".into(),
            free_bytes: Some(1),
        };
        let v = serde_json::to_value(info).unwrap();
        assert_eq!(v["freeBytes"], 1);
        assert_eq!(v["current"], r"D:\SayAI\models");
    }
}
