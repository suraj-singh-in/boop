//! Manual check for the hold-key trigger (T-023): hold Caps Lock ≥ 300 ms and release.
//!
//!     cargo run -p sayai-platform --example hold_listen [-- <hotkey> [hold_ms] [seconds]]
//!
//! Expect exactly one `Start` and one `Stop` per hold; a quick tap only toggles Caps Lock.
//! Defaults: hotkey `CapsLock`, 300 ms, listens for 30 s.

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use sayai_core::capture_fsm::{CaptureEvent, CaptureMachine};
    use sayai_core::domain::CaptureMode;
    use sayai_core::hold_key::HoldOutput;
    use sayai_core::hotkey::{parse_hotkey, HotkeyBinding};
    use sayai_core::settings::HotkeyMode;
    use sayai_core::trigger::{map_trigger, TriggerSignal};
    use sayai_platform::hotkey::{start_hold_key_listener, HoldKeyConfig};

    let mut args = std::env::args().skip(1);
    let hotkey = args.next().unwrap_or_else(|| "CapsLock".into());
    let hold_ms: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(300);
    let secs: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(30);

    let HotkeyBinding::HoldKey { key, side } = parse_hotkey(&hotkey)? else {
        return Err(format!("{hotkey} is a chord; this example only tests hold-keys").into());
    };

    let start = Instant::now();
    let machine = Arc::new(Mutex::new(CaptureMachine::new(CaptureMode::Dictation)));
    let m = Arc::clone(&machine);
    let _listener = start_hold_key_listener(
        HoldKeyConfig {
            key,
            side,
            hold_ms,
            cancel_on_other_key: false,
        },
        move |out| {
            let now = start.elapsed().as_millis() as u64;
            let signal = match out {
                HoldOutput::Pressed => TriggerSignal::Pressed,
                HoldOutput::Released => TriggerSignal::Released,
                HoldOutput::Tap | HoldOutput::Cancelled => {
                    println!("(tap or cancelled: no dictation)");
                    return;
                }
            };
            let Ok(mut m) = m.lock() else { return };
            if let Some(event) = map_trigger(HotkeyMode::Hold, signal, m.status()) {
                m.handle(event, now);
                println!("{now:>7} ms  {event:?}  -> {:?}", m.status());
                if event == CaptureEvent::Start {
                    m.handle(CaptureEvent::StreamReady, now);
                }
                if event == CaptureEvent::Stop {
                    // Stand in for the rest of the pipeline so the next hold starts fresh.
                    *m = CaptureMachine::new(CaptureMode::Dictation);
                }
            }
        },
    )?;

    println!("Listening for {secs} s: hold {hotkey} for {hold_ms} ms, then release.");
    std::thread::sleep(Duration::from_secs(secs));
    println!("done");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("hold_listen needs Windows");
}
