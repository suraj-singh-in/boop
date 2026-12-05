//! Audio capture, resampling and level metering.
//!
//! Flow: [`AudioSource::open`] (cpal or mock) → callback pushes mono `f32` into a
//! lock-free ring → [`CapturePump`] drains it (levels, VAD, session buffer) →
//! [`CapturePump::finish`] returns 16 kHz mono for speech-to-text.

pub mod decode;
pub mod device;
pub mod keep;
pub mod mix;
pub mod playback;
pub mod pump;
pub mod resample;
pub mod source;
pub mod speech;

pub use device::{list_input_devices, CpalSource};
pub use pump::{CapturePump, PumpEvent};
pub use resample::{resample_to_16k, STT_SAMPLE_RATE_HZ};
pub use source::{
    AudioSource, CaptureReader, CaptureStream, MockAudioSource, PatternSource, StreamGuard,
};

/// Crate name, used in diagnostics.
pub const CRATE_NAME: &str = "sayai-audio";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
    }
}
