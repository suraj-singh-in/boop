//! Engine tuning that doesn't need the engines themselves (testable in the fast gate).

/// Whisper's encoder always looks at a 30 s window (1500 frames), so on the CPU a 3 s
/// dictation costs as much as a 30 s one. For a short clip, shrink the window to the
/// clip plus a margin (whisper.cpp `audio_ctx`): the cost then follows the length.
/// `None` = keep the full window (long clips, where it would save little).
pub fn audio_ctx_for(samples: usize, sample_rate_hz: u32) -> Option<i32> {
    const FRAMES_PER_SECOND: f64 = 50.0; // 1500 frames / 30 s
    const MARGIN_S: f64 = 1.5; // room so the last word isn't cut off
    const MIN_FRAMES: i32 = 384; // very short windows hurt accuracy
    const FULL: i32 = 1500;
    let secs = samples as f64 / f64::from(sample_rate_hz.max(1));
    if secs <= 0.0 || secs >= 24.0 {
        return None;
    }
    let frames = ((secs + MARGIN_S) * FRAMES_PER_SECOND).ceil() as i32;
    // Multiples of 64 keep the encoder's tensors aligned.
    let rounded = (frames + 63) / 64 * 64;
    Some(rounded.clamp(MIN_FRAMES, FULL))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_ctx_follows_short_clips_only() {
        let sr = 16_000_usize;
        // 3 s: (3 + 1.5) × 50 = 225 frames → the 384 floor.
        assert_eq!(audio_ctx_for(3 * sr, 16_000), Some(384));
        // 10 s: 575 frames → 576 (a multiple of 64).
        assert_eq!(audio_ctx_for(10 * sr, 16_000), Some(576));
        // 20 s: 1075 → 1088.
        assert_eq!(audio_ctx_for(20 * sr, 16_000), Some(1088));
        // Long clips keep the full window; an empty clip too.
        assert_eq!(audio_ctx_for(24 * sr, 16_000), None);
        assert_eq!(audio_ctx_for(0, 16_000), None);
        // Never more than the full window.
        assert!(audio_ctx_for(23 * sr, 16_000).is_some_and(|f| f <= 1500));
    }
}
