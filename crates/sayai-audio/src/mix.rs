//! Real-time-safe conversion of device frames to mono `f32` samples.
//!
//! This runs inside the audio callback, so it must not allocate, lock or log.

use rtrb::Producer;

/// Device sample types we accept, converted to `f32` in [-1, 1].
pub trait ToF32: Copy {
    fn to_f32(self) -> f32;
}

impl ToF32 for f32 {
    fn to_f32(self) -> f32 {
        self
    }
}

impl ToF32 for i16 {
    fn to_f32(self) -> f32 {
        f32::from(self) / 32_768.0
    }
}

impl ToF32 for u16 {
    fn to_f32(self) -> f32 {
        (f32::from(self) - 32_768.0) / 32_768.0
    }
}

impl ToF32 for i32 {
    fn to_f32(self) -> f32 {
        // Through f64 so full-scale i32 keeps its precision before narrowing.
        (f64::from(self) / 2_147_483_648.0) as f32
    }
}

/// Averages each interleaved frame to one mono sample and pushes it to `out`.
///
/// Returns how many mono samples were dropped because the ring was full. The
/// producer can't evict the consumer's oldest samples, so on overflow the newest
/// samples are dropped instead; the pump drains every few milliseconds, so this
/// only happens if the consumer has stalled for the whole 2 s ring.
pub fn push_mono<T: ToF32>(data: &[T], channels: usize, out: &mut Producer<f32>) -> usize {
    let channels = channels.max(1);
    let mut dropped = 0;
    for frame in data.chunks_exact(channels) {
        let sum: f32 = frame.iter().map(|s| s.to_f32()).sum();
        if out.push(sum / channels as f32).is_err() {
            dropped += 1;
        }
    }
    dropped
}

#[cfg(test)]
mod tests {
    use super::*;
    use rtrb::RingBuffer;

    fn drain(c: &mut rtrb::Consumer<f32>) -> Vec<f32> {
        let mut v = Vec::new();
        while let Ok(x) = c.pop() {
            v.push(x);
        }
        v
    }

    #[test]
    fn integer_formats_map_to_unit_range() {
        assert_eq!(0_i16.to_f32(), 0.0);
        assert_eq!(i16::MIN.to_f32(), -1.0);
        assert!((i16::MAX.to_f32() - 1.0).abs() < 1e-4);
        assert_eq!(32_768_u16.to_f32(), 0.0);
        assert_eq!(0_u16.to_f32(), -1.0);
        assert_eq!(i32::MIN.to_f32(), -1.0);
    }

    #[test]
    fn stereo_frames_are_averaged() {
        let (mut p, mut c) = RingBuffer::new(8);
        let dropped = push_mono(&[1.0_f32, 0.0, 0.5, 0.5, -1.0, 1.0], 2, &mut p);
        assert_eq!(dropped, 0);
        assert_eq!(drain(&mut c), vec![0.5, 0.5, 0.0]);
    }

    #[test]
    fn mono_passes_through() {
        let (mut p, mut c) = RingBuffer::new(8);
        push_mono(&[16_384_i16, -16_384], 1, &mut p);
        assert_eq!(drain(&mut c), vec![0.5, -0.5]);
    }

    #[test]
    fn partial_trailing_frame_is_ignored() {
        let (mut p, mut c) = RingBuffer::new(8);
        push_mono(&[1.0_f32, 1.0, 0.3], 2, &mut p);
        assert_eq!(drain(&mut c), vec![1.0]);
    }

    #[test]
    fn overflow_drops_newest_and_counts() {
        let (mut p, mut c) = RingBuffer::new(2);
        let dropped = push_mono(&[0.1_f32, 0.2, 0.3, 0.4], 1, &mut p);
        assert_eq!(dropped, 2);
        assert_eq!(drain(&mut c), vec![0.1, 0.2]);
    }

    #[test]
    fn zero_channels_is_treated_as_mono() {
        let (mut p, mut c) = RingBuffer::new(4);
        push_mono(&[0.25_f32], 0, &mut p);
        assert_eq!(drain(&mut c), vec![0.25]);
    }
}
