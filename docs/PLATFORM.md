# Platform support (Windows and macOS)

Every OS-specific path in the code, what it does, its macOS equivalent and where it stands.
Status after T-130..T-133: **done** = implemented and cross-checked with
`cargo check -p sayai-platform --target aarch64-apple-darwin` (not run on a Mac);
**needs Mac** = must be exercised on real hardware; **gap** = not done.

| Area | Windows path | What it does | macOS equivalent | Status |
|---|---|---|---|---|
| Hold-to-talk key | `hotkey/windows.rs` (`WH_KEYBOARD_LL`) | Global key hook feeding `run_detector` | `hotkey/macos.rs` (listen-only `CGEventTap` on keyDown/keyUp/flagsChanged); keycodes in `hotkey/keymap_mac.rs` | done, needs Mac |
| Hold-key caps lock | hook blocks Caps Lock while it is the trigger, replays taps | A hold must not toggle capitals | Not possible with a listen-only tap: Caps Lock still toggles | gap (accepted) |
| Fn / Globe key | n/a | n/a | Seen as "another key" (cannot be a trigger: no `Modifier::Fn`) | gap |
| Hotkey chords | `tauri-plugin-global-shortcut` | Key combinations | Same plugin; `Win` maps to Command (`SUPER`) | done (cross-platform) |
| Text insertion | `insertion/windows.rs` | arboard clipboard + enigo Ctrl+V | `insertion/macos.rs`: arboard + enigo Cmd+V (`Key::Meta`); Shift+Insert option also sends Cmd+V | done, needs Mac |
| Foreground check | `GetForegroundWindow` + pid | Detects "Boop is focused" | `NSWorkspace.frontmostApplication().processIdentifier()` vs our pid (`foreground_from_pid`) | done, needs Mac |
| Elevation check | process token elevation (UIPI) | Blocks typing into admin apps | No equivalent: never `Elevated` | n/a |
| Insertion messages | "press Ctrl+V" in `insertion/mod.rs` | Fallback copy text | Should say Cmd+V on macOS | gap (wording) |
| Permissions | none needed | n/a | `permissions::mac_permissions()` + Tauri command `mac_permissions` (`AXIsProcessTrusted`; microphone reports `unknown`) | done; UI not built |
| Hardware: GPU | `hardware/windows.rs` (DXGI) | Adapter list and VRAM | `hardware/macos.rs`: `sysctl machdep.cpu.brand_string` + `hw.memsize`; 75% of unified memory = VRAM estimate; Metal backend when the `metal` feature is built | done, needs Mac |
| Hardware: disk space | `GetDiskFreeSpaceExW` | Free space in the model folder | not implemented (reported as "unknown") | gap |
| Hardware: drives | `GetLogicalDrives` | Suggests a second drive for models | n/a (single volume) | n/a |
| Model folder default | `%LOCALAPPDATA%\SayAI\models` or another drive | Where models download | `~/Library/Application Support/SayAI/models` (folder name kept: existing installs) | done |
| Secrets | `secrets.rs` + keyring `windows-native` | API keys in Credential Manager, service `SayAI` | keyring `apple-native` (Keychain), same service constant | done, needs Mac |
| Autostart | `tauri-plugin-autostart` | Launch at login | Same plugin, `MacosLauncher::LaunchAgent` | done (cross-platform) |
| Tray icon | PNG icons in `tray.rs` | Status icon | Same PNGs (no template image yet: colour icon on a dark menu bar) | needs Mac |
| Overlay: show without focus | `overlay.rs` Win32 `WS_EX_NOACTIVATE` + `SW_SHOWNOACTIVATE` | Pill must not steal focus | `sayai_platform::window::order_front_regardless` (`NSWindow.orderFrontRegardless`) on the main thread | done, needs Mac |
| Overlay: click-through | raw `WS_EX_TRANSPARENT` | Mouse passes through the pill | Tauri `set_ignore_cursor_events` | done, needs Mac |
| Console windows | `CREATE_NO_WINDOW` in `session/hook.rs`, `ollama_setup.rs` | No flashing console | not needed | n/a |
| Ollama install | `ollama_setup.rs` downloads `OllamaSetup.exe` | One-click install | not available; user installs Ollama manually | gap |
| Open folder | `explorer` in `diagnostics.rs`, `model_root.rs` | Reveal a folder | `open` | done |
| Diagnostics folders | Tauri `app_data_dir` / `app_log_dir` | Data and logs | Same API (`~/Library/Application Support/<id>`, `~/Library/Logs/<id>`) | done (cross-platform) |
| Audio capture | cpal (WASAPI) | Microphone | cpal (CoreAudio); needs `NSMicrophoneUsageDescription` (bundle config, done) | needs Mac |
| Local STT | whisper-rs (CPU, Vulkan) | Transcription | whisper-rs with `metal` | build recipe in `scripts/build-mac.sh` |

## Cross-check recipe

No Mac is needed for the pure-Rust platform crate:

```
rustup target add aarch64-apple-darwin
CARGO_BUILD_JOBS=4 cargo clippy -p sayai-platform --target aarch64-apple-darwin --all-targets -- -D warnings
```

Crates with C build scripts (cpal, whisper, bundled SQLite) cannot be cross-checked
without the Apple SDK, so `apps/desktop/src-tauri` is verified on a Mac only.

## Checklist for the first run on a Mac

1. Start Boop; confirm `mac_permissions` reports accessibility false before granting.
2. Hold-key (Right Option): with Accessibility granted it fires; without it the error says
   "Allow Boop in System Settings › Privacy & Security › Accessibility, then restart it."
3. Dictate into TextEdit: text is pasted with Cmd+V and the clipboard is restored.
4. The overlay pill appears without taking focus and the mini bar is click-through.
5. Saving an API key works (Keychain prompt) and survives a restart.
6. Hardware page shows "Apple Mx", Metal, and unified memory.
7. Models download into `~/Library/Application Support/SayAI/models`.
