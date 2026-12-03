//! Pure preflight rules for model downloads (docs/ARCHITECTURE.md section 8):
//! the model root must be a usable absolute directory and the disk must have
//! `size x 1.1 + 200 MB` free. All facts are passed in by the I/O layer.

use crate::error::{ErrorAction, ErrorCode, SayAIError};
use crate::settings::is_absolute_path;

/// Fixed headroom added on top of the model size (200 MB, SI).
const HEADROOM_BYTES: u64 = 200_000_000;

/// Facts about the model root, gathered by the I/O layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RootCheck {
    pub exists: bool,
    pub is_dir: bool,
    pub writable: bool,
}

/// Bytes of free space needed to download a model of `size_bytes`.
pub fn required_bytes(size_bytes: u64) -> u64 {
    size_bytes
        .saturating_add(size_bytes / 10)
        .saturating_add(HEADROOM_BYTES)
}

/// Validate the model root: absolute, a directory (if it exists), writable.
pub fn validate_model_root(root: &str, check: &RootCheck) -> Result<(), SayAIError> {
    if !is_absolute_path(root) {
        return Err(SayAIError::new(
            ErrorCode::InvalidPath,
            "The model folder must be an absolute path.",
        )
        .with_action(ErrorAction::ChooseFolder));
    }
    if check.exists && !check.is_dir {
        return Err(SayAIError::new(
            ErrorCode::InvalidPath,
            "The model folder path points to a file, not a folder.",
        )
        .with_action(ErrorAction::ChooseFolder));
    }
    if !check.writable {
        return Err(SayAIError::new(
            ErrorCode::ModelRootNotWritable,
            "SayAI cannot write to the model folder.",
        )
        .with_action(ErrorAction::ChooseFolder));
    }
    Ok(())
}

/// Full preflight: root validation, then free space.
///
/// Unknown free space (`None`) is allowed: the UI shows a warning and the
/// download itself fails cleanly if the disk fills up. No numbers are invented.
pub fn preflight(
    root: &str,
    check: &RootCheck,
    free_bytes: Option<u64>,
    size_bytes: u64,
) -> Result<(), SayAIError> {
    validate_model_root(root, check)?;
    if let Some(free) = free_bytes {
        let required = required_bytes(size_bytes);
        if free < required {
            return Err(SayAIError::new(
                ErrorCode::InsufficientDiskSpace,
                "Not enough free disk space for this model.",
            )
            .with_action(ErrorAction::ChooseFolder)
            .with_detail("requiredBytes", required)
            .with_detail("freeBytes", free));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: RootCheck = RootCheck {
        exists: true,
        is_dir: true,
        writable: true,
    };
    const ROOT: &str = r"C:\models";

    #[test]
    fn required_bytes_values() {
        assert_eq!(required_bytes(0), 200_000_000);
        assert_eq!(
            required_bytes(77_691_713),
            77_691_713 + 7_769_171 + 200_000_000
        );
        assert_eq!(
            required_bytes(1_624_555_275),
            1_624_555_275 + 162_455_527 + 200_000_000
        );
        assert_eq!(required_bytes(u64::MAX), u64::MAX);
    }

    #[test]
    fn relative_root_rejected() {
        let e = validate_model_root("models", &OK).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidPath);
        assert_eq!(e.action, Some(ErrorAction::ChooseFolder));
    }

    #[test]
    fn existing_file_rejected() {
        let c = RootCheck {
            is_dir: false,
            ..OK
        };
        assert_eq!(
            validate_model_root(ROOT, &c).unwrap_err().code,
            ErrorCode::InvalidPath
        );
    }

    #[test]
    fn missing_but_writable_root_is_ok() {
        let c = RootCheck {
            exists: false,
            is_dir: false,
            writable: true,
        };
        assert!(validate_model_root(ROOT, &c).is_ok());
    }

    #[test]
    fn non_writable_rejected() {
        let c = RootCheck {
            writable: false,
            ..OK
        };
        assert_eq!(
            validate_model_root(ROOT, &c).unwrap_err().code,
            ErrorCode::ModelRootNotWritable
        );
    }

    #[test]
    fn free_space_boundary() {
        let size = 1_000_000_000;
        let need = required_bytes(size);
        assert!(preflight(ROOT, &OK, Some(need), size).is_ok());
        let e = preflight(ROOT, &OK, Some(need - 1), size).unwrap_err();
        assert_eq!(e.code, ErrorCode::InsufficientDiskSpace);
        assert_eq!(e.details["requiredBytes"], serde_json::json!(need));
        assert_eq!(e.details["freeBytes"], serde_json::json!(need - 1));
    }

    #[test]
    fn unknown_free_space_is_allowed() {
        assert!(preflight(ROOT, &OK, None, u64::MAX).is_ok());
    }

    #[test]
    fn root_errors_take_precedence_over_space() {
        let e = preflight("rel", &OK, Some(0), 1).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidPath);
    }
}
