//! I/O side of the download preflight: probes the model root and composes the
//! pure rules from `sayai_core::models_preflight`.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use sayai_core::error::SayAIError;
use sayai_core::models_preflight::{self, RootCheck};

/// Probe `root`: existence, directory-ness and writability.
///
/// A missing root is created (`create_dir_all`); writability is proven by
/// creating, writing and deleting a uniquely named temp file inside it.
pub fn check_root(root: &Path) -> RootCheck {
    if root.exists() && !root.is_dir() {
        return RootCheck {
            exists: true,
            is_dir: false,
            writable: false,
        };
    }
    if fs::create_dir_all(root).is_err() {
        return RootCheck {
            exists: root.exists(),
            is_dir: root.is_dir(),
            writable: false,
        };
    }
    RootCheck {
        exists: true,
        is_dir: true,
        writable: probe_writable(root),
    }
}

fn probe_writable(dir: &Path) -> bool {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = dir.join(format!(".sayai-write-test-{}-{nanos}", std::process::id()));
    let wrote = fs::File::create(&probe)
        .and_then(|mut f| f.write_all(b"ok"))
        .is_ok();
    let removed = fs::remove_file(&probe).is_ok();
    wrote && removed
}

/// Check the root on disk, then apply the pure preflight rules.
/// `free_bytes` comes from the platform crate (`None` when unknown).
pub fn preflight_download(
    root: &Path,
    size_bytes: u64,
    free_bytes: Option<u64>,
) -> Result<(), SayAIError> {
    let check = check_root(root);
    models_preflight::preflight(&root.to_string_lossy(), &check, free_bytes, size_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sayai_core::error::ErrorCode;
    use std::path::PathBuf;

    fn unique(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "sayai-preflight-{name}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn missing_dir_is_created_and_writable() {
        let base = unique("missing");
        let root = base.join("a").join("b");
        let c = check_root(&root);
        assert!(c.exists && c.is_dir && c.writable);
        assert!(root.is_dir());
        // The probe file is cleaned up.
        assert_eq!(fs::read_dir(&root).map(|d| d.count()).unwrap_or(1), 0);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn file_in_place_of_dir_is_invalid_path() {
        let base = unique("file");
        fs::create_dir_all(&base).unwrap();
        let file = base.join("x");
        fs::write(&file, b"x").unwrap();
        let e = preflight_download(&file, 1, Some(u64::MAX)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidPath);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn insufficient_space_reported() {
        let root = unique("space");
        let e = preflight_download(&root, 1_000_000_000, Some(1_000)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InsufficientDiskSpace);
        assert_eq!(e.details["freeBytes"].as_u64(), Some(1_000));
        assert!(preflight_download(&root, 1_000, Some(u64::MAX)).is_ok());
        assert!(preflight_download(&root, 1_000, None).is_ok());
        let _ = fs::remove_dir_all(&root);
    }
}
