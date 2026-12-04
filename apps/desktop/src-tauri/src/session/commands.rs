//! Capture IPC commands (API_CONTRACTS §5).

use std::sync::Arc;

use sayai_core::domain::CaptureMode;
use sayai_core::error::SayAIError;
use sayai_core::events::CaptureState;
use serde::{Deserialize, Serialize};
use tauri::State;

use super::coordinator::Coordinator;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartCaptureArgs {
    pub mode: CaptureMode,
    /// Note mode only: save the recording into this existing note.
    #[serde(default)]
    pub note_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartCaptureResult {
    pub session_id: String,
}

#[tauri::command]
pub fn start_capture(
    coordinator: State<'_, Arc<Coordinator>>,
    args: StartCaptureArgs,
) -> Result<StartCaptureResult, SayAIError> {
    let session_id = coordinator.start_for(args.mode, args.note_id)?;
    Ok(StartCaptureResult { session_id })
}

#[tauri::command]
pub fn stop_capture(coordinator: State<'_, Arc<Coordinator>>) {
    coordinator.stop();
}

#[tauri::command]
pub fn cancel_capture(coordinator: State<'_, Arc<Coordinator>>) {
    coordinator.cancel();
}

#[tauri::command]
pub fn get_capture_state(coordinator: State<'_, Arc<Coordinator>>) -> CaptureState {
    coordinator.state()
}

/// Notes only: stop capturing until resumed (NOTE-02). No-op for dictation.
#[tauri::command]
pub fn pause_capture(coordinator: State<'_, Arc<Coordinator>>) {
    coordinator.pause();
}

#[tauri::command]
pub fn resume_capture(coordinator: State<'_, Arc<Coordinator>>) {
    coordinator.resume();
}
