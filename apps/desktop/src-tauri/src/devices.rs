//! Microphone commands: list, select, and the level test (T-029).

use std::sync::{Arc, Mutex};

use sayai_core::domain::InputDeviceInfo;
use sayai_core::error::{ErrorCode, SayAIError};
use tauri::State;

use crate::mic_test::MicTester;
use crate::session::coordinator::Coordinator;

/// The microphone captures use; `None` = OS default. Shared with the coordinator.
#[derive(Clone, Default)]
pub struct SelectedDevice(pub Arc<Mutex<Option<String>>>);

impl SelectedDevice {
    pub fn get(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
    fn set(&self, id: Option<String>) {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = id;
    }
}

#[tauri::command]
pub fn list_input_devices() -> Result<Vec<InputDeviceInfo>, SayAIError> {
    sayai_audio::list_input_devices()
}

/// Selects a microphone (`None` = follow the OS default). Persisted with settings
/// once storage exists (T-046).
#[tauri::command]
pub fn set_input_device(
    selected: State<'_, SelectedDevice>,
    device_id: Option<String>,
) -> Result<(), SayAIError> {
    if let Some(id) = &device_id {
        let known = sayai_audio::list_input_devices()?
            .iter()
            .any(|d| &d.id == id);
        if !known {
            return Err(SayAIError::new(
                ErrorCode::InputDeviceUnavailable,
                "that microphone is not connected",
            ));
        }
    }
    selected.set(device_id);
    Ok(())
}

/// Starts emitting `audio_level` from the selected microphone. Refused while a
/// capture is running so the test never competes with dictation for the device.
#[tauri::command]
pub fn start_mic_test(
    tester: State<'_, MicTester>,
    coordinator: State<'_, Arc<Coordinator>>,
) -> Result<(), SayAIError> {
    if !matches!(
        coordinator.status(),
        sayai_core::domain::CaptureStatus::Idle
            | sayai_core::domain::CaptureStatus::Completed
            | sayai_core::domain::CaptureStatus::Cancelled
            | sayai_core::domain::CaptureStatus::Failed
    ) {
        return Err(SayAIError::new(
            ErrorCode::CaptureAlreadyActive,
            "finish the current dictation before testing the microphone",
        ));
    }
    tester.start()
}

#[tauri::command]
pub fn stop_mic_test(tester: State<'_, MicTester>) {
    tester.stop();
}
