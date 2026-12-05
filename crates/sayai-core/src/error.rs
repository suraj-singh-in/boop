use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Error codes used throughout the application.
///
/// The enum is serialised to SCREAMING_SNAKE_CASE for JSON and exported to
/// TypeScript with the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum ErrorCode {
    MicPermissionDenied,
    InputDeviceUnavailable,
    AudioStreamFailed,
    AudioBufferOverflow,
    CaptureAlreadyActive,
    CaptureTooShort,
    ModelNotInstalled,
    ModelIncompatible,
    ModelLoadFailed,
    ModelFileMissing,
    InsufficientDiskSpace,
    ModelRootNotWritable,
    InvalidPath,
    ModelDownloadFailed,
    ModelChecksumMismatch,
    CatalogueInvalid,
    SettingsInvalid,
    DownloadCancelled,
    DownloadInterrupted,
    InvalidExport,
    CloudDisclosureRequired,
    SttProviderTimeout,
    SttProviderUnavailable,
    SttProviderRejected,
    TextInsertionBlocked,
    TextInsertionSelfFocused,
    CloudProviderAuthFailed,
    CloudProviderRateLimited,
    AiProviderUnavailable,
    AiProviderTimeout,
    SecretStoreUnavailable,
    LocalOnlyPolicyBlocked,
    /// Voice control couldn't do what was said (unknown app, phrase not understood).
    /// The message is written for the user and shown as is.
    VoiceCommandFailed,
    DbError,
    Internal,
}

/// Actions that can be suggested to the user when an error occurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorAction {
    OpenSettings,
    ChooseFolder,
    Retry,
    UseLocal,
    GrantPermission,
    InstallModel,
}

/// Shared error type for the whole application.
///
/// The struct is serialised to camelCase JSON and exported to TypeScript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SayAIError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub action: Option<ErrorAction>,
    #[serde(default)]
    #[ts(type = "Record<string, string | number | boolean>")]
    pub details: BTreeMap<String, serde_json::Value>,
}

impl SayAIError {
    /// Create a new error with default values.
    ///
    /// `retryable` defaults to `false`, `action` to `None` and `details` to an empty map.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retryable: false,
            action: None,
            details: BTreeMap::new(),
        }
    }

    /// Mark the error as retryable.
    pub fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }

    /// Attach an action that can be suggested to the user.
    pub fn with_action(mut self, action: ErrorAction) -> Self {
        self.action = Some(action);
        self
    }

    /// Insert a single detail entry.
    ///
    /// Pass only strings, numbers or booleans: the TypeScript type is
    /// `Record<string, string | number | boolean>`, so arrays, objects or null
    /// would not match what the UI expects.
    pub fn with_detail(
        mut self,
        key: impl Into<String>,
        value: impl Into<serde_json::Value>,
    ) -> Self {
        self.details.insert(key.into(), value.into());
        self
    }
}

impl fmt::Display for SayAIError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code_str = match serde_json::to_value(self.code) {
            Ok(v) => v.as_str().unwrap_or("INTERNAL").to_string(),
            Err(_) => "INTERNAL".to_string(),
        };
        write!(f, "{}: {}", code_str, self.message)
    }
}

impl std::error::Error for SayAIError {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn error_code_serializes_screaming_snake() {
        assert_eq!(
            serde_json::to_string(&ErrorCode::MicPermissionDenied).unwrap(),
            "\"MIC_PERMISSION_DENIED\""
        );
        assert_eq!(
            serde_json::to_string(&ErrorCode::DbError).unwrap(),
            "\"DB_ERROR\""
        );
        assert_eq!(
            serde_json::to_string(&ErrorCode::SttProviderTimeout).unwrap(),
            "\"STT_PROVIDER_TIMEOUT\""
        );
    }

    #[test]
    fn error_action_serializes_snake_case() {
        assert_eq!(
            serde_json::to_string(&ErrorAction::OpenSettings).unwrap(),
            "\"open_settings\""
        );
    }

    #[test]
    fn new_sets_defaults() {
        let err = SayAIError::new(ErrorCode::Internal, "x");
        assert!(!err.retryable);
        assert!(err.action.is_none());
        assert!(err.details.is_empty());
    }

    #[test]
    fn builders_set_fields() {
        let err = SayAIError::new(ErrorCode::Internal, "x")
            .retryable()
            .with_action(ErrorAction::Retry)
            .with_detail("bytes", 42);
        assert!(err.retryable);
        assert_eq!(err.action, Some(ErrorAction::Retry));
        assert_eq!(err.details.get("bytes"), Some(&json!(42)));
    }

    #[test]
    fn json_shape_is_camel_case_and_omits_missing_action() {
        let err = SayAIError::new(ErrorCode::CaptureTooShort, "Too short");
        let val = serde_json::to_value(err).unwrap();
        assert_eq!(
            val,
            json!({
                "code":"CAPTURE_TOO_SHORT",
                "message":"Too short",
                "retryable":false,
                "details":{}
            })
        );
    }

    #[test]
    fn round_trip() {
        let err = SayAIError::new(ErrorCode::ModelLoadFailed, "load failed")
            .retryable()
            .with_action(ErrorAction::InstallModel)
            .with_detail("attempt", 1)
            .with_detail("reason", "missing file");
        let serialized = serde_json::to_string(&err).unwrap();
        let deserialized: SayAIError = serde_json::from_str(&serialized).unwrap();
        assert_eq!(err, deserialized);
    }

    #[test]
    fn deserializes_without_details_or_action() {
        let json_str = r#"{"code":"INTERNAL","message":"m","retryable":true}"#;
        let err: SayAIError = serde_json::from_str(json_str).unwrap();
        assert_eq!(err.code, ErrorCode::Internal);
        assert_eq!(err.message, "m");
        assert!(err.retryable);
        assert!(err.action.is_none());
        assert!(err.details.is_empty());
    }

    #[test]
    fn display_includes_code_and_message() {
        let err = SayAIError::new(ErrorCode::InvalidPath, "Bad path");
        assert_eq!(format!("{}", err), "INVALID_PATH: Bad path");
    }
}
