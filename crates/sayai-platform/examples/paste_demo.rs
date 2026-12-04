//! Manual check for text insertion (T-024): pastes a line into Notepad.
//!
//!     cargo run -p sayai-platform --example paste_demo
//!
//! You have 5 s to click into a Notepad window. For safety it only inserts when the
//! foreground window is Notepad; anything else is left alone.

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::Duration;

    use sayai_core::settings::{InsertionMethod, InsertionSettings};
    use sayai_platform::insertion::windows::windows_inserter;
    use sayai_platform::insertion::{InsertToken, TextInserter};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

    for s in (1..=5).rev() {
        println!("click into Notepad… {s}");
        std::thread::sleep(Duration::from_secs(1));
    }
    let mut class = [0u16; 64];
    // SAFETY: valid buffer and length.
    let n = unsafe {
        GetClassNameW(
            GetForegroundWindow(),
            class.as_mut_ptr(),
            class.len() as i32,
        )
    };
    let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
    if class != "Notepad" {
        println!("foreground window is `{class}`, not Notepad; nothing inserted.");
        return Ok(());
    }

    let mut inserter = windows_inserter(InsertionSettings {
        method: InsertionMethod::Paste,
        restore_clipboard: true,
        paste_restore_delay_ms: 400,
        paste_delay_ms: 0,
    })?;
    let result = inserter.insert("Hello from SayAI. ", InsertToken("demo".into()));
    println!("{result:?}");
    println!("Your previous clipboard text should be back: try Ctrl+V elsewhere.");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("paste_demo needs Windows");
}
