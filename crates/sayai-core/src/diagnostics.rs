//! Diagnostics shown in the debug panel (T-118). Contains no transcript text, prompts
//! or keys: only versions, ids, settings flags, folder paths and redacted log lines.
//! Hardware facts come from the cached hardware profile, fetched separately.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Diagnostics {
    pub app_version: String,
    pub active_provider_id: String,
    /// Installed model artifact id of the active local model, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub active_model_id: Option<String>,
    /// "auto", "cpu" or "gpu 0".
    pub compute_device: String,
    pub language: String,
    pub local_only: bool,
    pub data_folder: String,
    pub log_folder: String,
    pub model_folder: String,
    /// Last diagnostic log lines (targets perf, capture, cli, hook), redacted and capped.
    pub log_lines: Vec<String>,
}
