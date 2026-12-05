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
    fn knows_app(&self, name: &str) -> bool {
        super::apps::best_match(name, &super::apps::cached_apps()).is_some()
    }

    fn perform(&mut self, action: &ComputerAction) -> Result<String, SayAIError> {
        input::perform(action, Os::Windows, &launch)
    }
}

fn launch(app: &AppEntry) -> Result<(), SayAIError> {
    let wide = |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain(Some(0)).collect() };
    let verb = wide(std::ffi::OsStr::new("open"));
    let file = wide(app.path.as_os_str());
    // Shell verbs (and shell:AppsFolder ids) may use COM: initialise it on this thread
    // for the call, and release it only if we were the ones who initialised it.
    // SAFETY: plain COM init/uninit pairing on the current thread.
    let com = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED
                | windows::Win32::System::Com::COINIT_DISABLE_OLE1DDE,
        )
    };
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
    if com.is_ok() {
        // SAFETY: balances the successful CoInitializeEx above (S_OK or S_FALSE).
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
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
