//! Safe path construction for downloaded model files (MOD-05).

use std::path::{Path, PathBuf};

use crate::catalogue::is_valid_file_name;
use crate::error::{ErrorCode, SayAIError};

const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

fn is_reserved_stem(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    if RESERVED.contains(&stem.as_str()) {
        return true;
    }
    let b = stem.as_bytes();
    b.len() == 4
        && (stem.starts_with("com") || stem.starts_with("lpt"))
        && (b'1'..=b'9').contains(&b[3])
}

/// Join `file_name` onto an absolute `root`, rejecting unsafe names.
///
/// Pure: never touches the filesystem.
pub fn safe_join(root: &Path, file_name: &str) -> Result<PathBuf, SayAIError> {
    let invalid = |msg: &str| SayAIError::new(ErrorCode::InvalidPath, msg);
    if !root.is_absolute() {
        return Err(invalid("Model root must be an absolute path"));
    }
    if !is_valid_file_name(file_name) {
        return Err(invalid("Invalid file name"));
    }
    if file_name.ends_with('.') {
        return Err(invalid("File name must not end with a dot"));
    }
    if is_reserved_stem(file_name) {
        return Err(invalid("Reserved file name"));
    }
    Ok(root.join(file_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        std::env::temp_dir().join("sayai-models")
    }

    fn code(name: &str) -> ErrorCode {
        safe_join(&root(), name).unwrap_err().code
    }

    #[test]
    fn valid_name_joins_under_root() {
        let p = safe_join(&root(), "ggml-base.en.bin").unwrap();
        assert_eq!(p, root().join("ggml-base.en.bin"));
        assert!(p.starts_with(root()));
    }

    #[test]
    fn traversal_and_separators_rejected() {
        for n in [
            "..\\evil.bin",
            "../evil.bin",
            "..",
            ".",
            "a/b",
            "a\\b",
            "/abs",
            "C:evil",
            "",
        ] {
            assert_eq!(code(n), ErrorCode::InvalidPath, "{n}");
        }
    }

    #[test]
    fn reserved_windows_names_rejected() {
        for n in [
            "CON",
            "con.bin",
            "Nul.txt",
            "PRN",
            "aux.tar.gz",
            "COM1",
            "com9.bin",
            "LPT1",
            "lpt9.x",
        ] {
            assert_eq!(code(n), ErrorCode::InvalidPath, "{n}");
        }
    }

    #[test]
    fn near_reserved_names_allowed() {
        for n in [
            "com0.bin",
            "com10.bin",
            "console.bin",
            "lpt.bin",
            "xcon.bin",
        ] {
            assert!(safe_join(&root(), n).is_ok(), "{n}");
        }
    }

    #[test]
    fn trailing_dot_and_bad_chars_rejected() {
        for n in ["model.", "a b.bin", "\u{e9}.bin", "a:b", "a*.bin"] {
            assert_eq!(code(n), ErrorCode::InvalidPath, "{n}");
        }
        assert_eq!(code(&"a".repeat(129)), ErrorCode::InvalidPath);
        assert!(safe_join(&root(), &"a".repeat(128)).is_ok());
    }

    #[test]
    fn relative_root_rejected() {
        let e = safe_join(Path::new("models"), "a.bin").unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidPath);
    }
}
