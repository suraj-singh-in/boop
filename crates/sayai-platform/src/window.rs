//! Window helpers that need raw OS calls (macOS only; other systems have their own paths).

/// Orders an `NSWindow` to the front without activating the app or making the window
/// key, so the app the user is typing into keeps keyboard focus. Returns `false` when
/// `ns_window` is null or the OS isn't macOS.
///
/// Must run on the main thread (AppKit rule); callers use the window's
/// `run_on_main_thread`.
///
/// # Safety
/// `ns_window` must be null or point to a live `NSWindow`.
#[cfg(target_os = "macos")]
pub unsafe fn order_front_regardless(ns_window: *mut std::ffi::c_void) -> bool {
    if ns_window.is_null() {
        return false;
    }
    // SAFETY: the caller guarantees a live NSWindow; objc2 only borrows it for this call.
    let window = unsafe { &*ns_window.cast::<objc2_app_kit::NSWindow>() };
    window.orderFrontRegardless();
    true
}
