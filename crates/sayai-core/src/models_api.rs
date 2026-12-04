//! Model manager IPC types (API_CONTRACTS §5).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::SayAIError;

pub const MODEL_DOWNLOAD_PROGRESS: &str = "model_download_progress";
pub const MODEL_DOWNLOAD_STATE: &str = "model_download_state";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModelInstallState {
    Queued,
    CheckingSpace,
    Downloading,
    Verifying,
    Installing,
    Ready,
    Cancelled,
    Failed,
}

impl ModelInstallState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::CheckingSpace => "checking_space",
            Self::Downloading => "downloading",
            Self::Verifying => "verifying",
            Self::Installing => "installing",
            Self::Ready => "ready",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Ready | Self::Cancelled | Self::Failed)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelDownloadProgress {
    pub job_id: String,
    pub artifact_id: String,
    pub state: ModelInstallState,
    #[ts(type = "number")]
    pub bytes_downloaded: u64,
    #[ts(type = "number")]
    pub total_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bytes_per_second: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub eta_seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<SayAIError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InstalledModelStatus {
    Installed,
    Missing,
    Incompatible,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstalledBenchmark {
    pub rtf: f64,
    pub backend: String,
    #[ts(type = "number")]
    pub load_ms: u64,
    pub measured_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstalledModel {
    pub artifact_id: String,
    pub file_path: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub sha256: String,
    pub installed_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_verified_at: Option<String>,
    pub status: InstalledModelStatus,
    pub is_active: bool,
    /// A file the user added to the folder; not in the catalogue and never verified.
    #[serde(default)]
    pub is_custom: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub benchmark: Option<InstalledBenchmark>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_strings_match_serde() {
        for s in [
            ModelInstallState::Queued,
            ModelInstallState::CheckingSpace,
            ModelInstallState::Downloading,
            ModelInstallState::Verifying,
            ModelInstallState::Installing,
            ModelInstallState::Ready,
            ModelInstallState::Cancelled,
            ModelInstallState::Failed,
        ] {
            assert_eq!(serde_json::to_value(s).unwrap(), s.as_str());
        }
        assert!(ModelInstallState::Ready.is_terminal());
        assert!(!ModelInstallState::Downloading.is_terminal());
    }
}
