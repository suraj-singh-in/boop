//! Real microphones through cpal (WASAPI on Windows).

use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{DeviceId, SizedSample};
use sayai_core::domain::InputDeviceInfo;
use sayai_core::error::{ErrorCode, SayAIError};

use crate::mix::{push_mono, ToF32};
use crate::source::{
    ring_for, AudioSource, CaptureReader, CaptureStream, StreamGuard, StreamStatus,
};

/// Whether a stream error from cpal ends the recording. Since cpal 0.18 the error
/// callback also reports glitches that the stream recovers from on its own: an
/// overrun/underrun (`Xrun`, routine on WASAPI under load), the default device being
/// re-routed, or real-time priority being refused. Treating those as "microphone lost"
/// stopped every recording within milliseconds.
pub(crate) fn is_fatal(kind: cpal::ErrorKind) -> bool {
    !matches!(
        kind,
        cpal::ErrorKind::Xrun | cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::RealtimeDenied
    )
}

fn unavailable(msg: impl Into<String>) -> SayAIError {
    SayAIError::new(ErrorCode::InputDeviceUnavailable, msg)
}

/// Lists input devices; devices that fail to report an id or name are skipped.
pub fn list_input_devices() -> Result<Vec<InputDeviceInfo>, SayAIError> {
    let host = cpal::default_host();
    let default_id = host.default_input_device().and_then(|d| d.id().ok());
    let devices = host
        .input_devices()
        .map_err(|e| unavailable(format!("cannot list input devices: {e}")))?;
    Ok(devices
        .filter_map(|d| {
            let id = d.id().ok()?;
            let name = d.description().ok()?.name().to_string();
            Some(InputDeviceInfo {
                is_default: default_id.as_ref() == Some(&id),
                id: id.to_string(),
                name,
            })
        })
        .collect())
}

/// Captures from a device (by settings id) or the OS default.
#[derive(Debug, Clone, Default)]
pub struct CpalSource {
    device_id: Option<String>,
}

impl CpalSource {
    /// `None` uses the OS default input device.
    pub fn new(device_id: Option<String>) -> Self {
        Self { device_id }
    }

    fn device(&self) -> Result<cpal::Device, SayAIError> {
        let host = cpal::default_host();
        match &self.device_id {
            Some(raw) => {
                let id: DeviceId = raw
                    .parse()
                    .map_err(|_| unavailable("the saved microphone id is not valid"))?;
                host.device_by_id(&id)
                    .ok_or_else(|| unavailable("the selected microphone is not connected"))
            }
            None => host
                .default_input_device()
                .ok_or_else(|| unavailable("no microphone found")),
        }
    }
}

impl AudioSource for CpalSource {
    fn open(&self) -> Result<CaptureStream, SayAIError> {
        let device = self.device()?;
        let supported = device
            .default_input_config()
            .map_err(|e| unavailable(format!("microphone has no usable format: {e}")))?;
        let rate = supported.sample_rate();
        let channels = usize::from(supported.channels());
        let config = supported.config();
        let (producer, consumer) = ring_for(rate);
        let status = Arc::new(StreamStatus::default());

        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => build::<f32>(&device, &config, channels, producer, &status),
            cpal::SampleFormat::I16 => build::<i16>(&device, &config, channels, producer, &status),
            cpal::SampleFormat::U16 => build::<u16>(&device, &config, channels, producer, &status),
            cpal::SampleFormat::I32 => build::<i32>(&device, &config, channels, producer, &status),
            other => {
                return Err(unavailable(format!(
                    "unsupported microphone sample format {other:?}"
                )))
            }
        }?;
        stream
            .play()
            .map_err(|e| SayAIError::new(ErrorCode::AudioStreamFailed, e.to_string()))?;

        Ok(CaptureStream {
            reader: CaptureReader {
                sample_rate_hz: rate,
                consumer,
                status,
            },
            guard: StreamGuard::Cpal(stream),
        })
    }
}

fn build<T: SizedSample + ToF32 + Send + 'static>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    mut producer: rtrb::Producer<f32>,
    status: &Arc<StreamStatus>,
) -> Result<cpal::Stream, SayAIError> {
    let data_status = Arc::clone(status);
    let err_status = Arc::clone(status);
    device
        .build_input_stream(
            *config,
            // Audio thread: no allocation, no locks, no logging (ARCHITECTURE §5).
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                data_status.add_dropped(push_mono(data, channels, &mut producer));
            },
            move |err: cpal::Error| {
                if is_fatal(err.kind()) {
                    err_status.mark_failed();
                }
            },
            None,
        )
        .map_err(|e| unavailable(format!("cannot open microphone: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glitches_do_not_end_the_recording() {
        assert!(!is_fatal(cpal::ErrorKind::Xrun));
        assert!(!is_fatal(cpal::ErrorKind::DeviceChanged));
        assert!(!is_fatal(cpal::ErrorKind::RealtimeDenied));
        // Real failures still stop it.
        for kind in [
            cpal::ErrorKind::DeviceNotAvailable,
            cpal::ErrorKind::PermissionDenied,
            cpal::ErrorKind::StreamInvalidated,
            cpal::ErrorKind::BackendError,
            cpal::ErrorKind::Other,
        ] {
            assert!(is_fatal(kind), "{kind:?}");
        }
    }
}
