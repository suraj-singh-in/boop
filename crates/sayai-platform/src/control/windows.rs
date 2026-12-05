//! Windows voice control: enigo for input, ShellExecuteW to open apps (never a shell).

use std::os::windows::ffi::OsStrExt;
use std::ptr::null;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::voice_control::ComputerAction;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::apps::AppEntry;
use super::{input, ComputerControl, Os};

pub struct WindowsControl;

impl ComputerControl for WindowsControl {
    fn perform(&mut self, action: &ComputerAction) -> Result<String, SayAIError> {
        input::perform(action, Os::Windows, &launch)
    }
}

fn launch(app: &AppEntry) -> Result<(), SayAIError> {
    let wide = |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain(Some(0)).collect() };
    let verb = wide(std::ffi::OsStr::new("open"));
    let file = wide(app.path.as_os_str());
    // SAFETY: both strings are NUL-terminated and outlive the call; other args are null.
    let code = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as usize;
    // ShellExecuteW returns a value above 32 on success.
    if code > 32 {
        Ok(())
    } else {
        Err(SayAIError::new(
            ErrorCode::Internal,
            format!("Couldn't open {}. Windows refused to start it.", app.name),
        ))
    }
}
