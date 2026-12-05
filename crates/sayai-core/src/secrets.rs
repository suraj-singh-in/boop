//! Rules for provider secrets (SECURITY_PRIVACY §4). The secret itself only ever
//! lives in the OS credential vault; this module validates references and builds the
//! display mask the UI may see.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{ErrorCode, SayAIError};

/// Credential-vault service name (Windows Credential Manager "SayAI": kept after the rename to Boop so saved keys still work).
pub const SERVICE: &str = "SayAI";

/// Known key prefixes kept in the mask so users can tell keys apart.
const PREFIXES: &[&str] = &["sk-ant-", "sk-proj-", "sk-", "gsk_"];

/// What `has_secret` returns: never the secret, only whether it exists and a mask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SecretStatus {
    pub exists: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mask: Option<String>,
}

/// `secret_ref` is the vault account name, e.g. `provider/claude`: 1–64 chars of
/// lowercase letters, digits, `-`, `_` and `/`, not starting or ending with `/`.
pub fn validate_secret_ref(secret_ref: &str) -> Result<(), SayAIError> {
    let ok = !secret_ref.is_empty()
        && secret_ref.len() <= 64
        && !secret_ref.starts_with('/')
        && !secret_ref.ends_with('/')
        && !secret_ref.contains("//")
        && secret_ref
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'/'));
    if ok {
        Ok(())
    } else {
        Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            "invalid secret reference",
        ))
    }
}

/// Rejects empty or absurd values before they reach the vault. The message never
/// includes the value.
pub fn validate_secret_value(value: &str) -> Result<(), SayAIError> {
    let v = value.trim();
    if v.is_empty() {
        return Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            "the key is empty",
        ));
    }
    if v.len() > 4096 || v.chars().any(char::is_control) {
        return Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            "that doesn't look like an API key",
        ));
    }
    Ok(())
}

/// Display mask: known prefix + `…` + last 4 characters (`sk-ant-…a1b2`). Short
/// values show no tail, so a mask never reveals most of a key.
pub fn mask(secret: &str) -> String {
    let s = secret.trim();
    let prefix = PREFIXES
        .iter()
        .find(|p| s.starts_with(**p))
        .copied()
        .unwrap_or("");
    let rest: Vec<char> = s[prefix.len()..].chars().collect();
    if rest.len() < 12 {
        return format!("{prefix}…");
    }
    let tail: String = rest[rest.len() - 4..].iter().collect();
    format!("{prefix}…{tail}")
}

#[cfg(test)]
mod secrets_tests {
    use super::*;

    #[test]
    fn masks_known_prefixes_and_keeps_last_four() {
        assert_eq!(mask("sk-ant-api03-ABCDEFGHIJKLMNOPa1b2"), "sk-ant-…a1b2");
        assert_eq!(mask("sk-proj-0123456789abcdefWXYZ"), "sk-proj-…WXYZ");
        assert_eq!(mask("gsk_0123456789abcdefghij9z9z"), "gsk_…9z9z");
        assert_eq!(mask("  0123456789abcdefQQQQ \n"), "…QQQQ");
    }

    #[test]
    fn short_values_reveal_no_tail() {
        assert_eq!(mask("sk-short"), "sk-…");
        assert_eq!(mask("abc"), "…");
        assert_eq!(mask("sk-ant-"), "sk-ant-…");
    }

    #[test]
    fn mask_handles_non_ascii_without_panicking() {
        assert_eq!(mask("ключ-0123456789-абвг"), "…абвг");
    }

    #[test]
    fn secret_ref_rules() {
        for ok in ["provider/claude", "provider/groq-1", "stt/openai_compat"] {
            assert!(validate_secret_ref(ok).is_ok(), "{ok}");
        }
        let long = "a".repeat(65);
        for bad in [
            "",
            "/x",
            "x/",
            "a//b",
            "Provider/X",
            "p:x",
            "p\\x",
            long.as_str(),
        ] {
            assert!(validate_secret_ref(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn secret_value_rules_never_echo_the_value() {
        assert!(validate_secret_value("sk-ant-real").is_ok());
        let e = validate_secret_value("   ").unwrap_err();
        assert_eq!(e.message, "the key is empty");
        let e = validate_secret_value("sk-\u{7}bell").unwrap_err();
        assert!(!e.message.contains("bell"));
        assert!(validate_secret_value(&"x".repeat(5000)).is_err());
    }
}
