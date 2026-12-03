//! Bounded `f32` sample buffer that drops the oldest samples on overflow.
//!
//! Pure and single-threaded; the audio crate wraps it for cross-thread use.

use std::collections::VecDeque;

/// Fixed-capacity FIFO of audio samples. Storage is preallocated, so
/// `push_slice` never allocates after construction.
#[derive(Debug, Clone)]
pub struct SampleRing {
    buf: VecDeque<f32>,
    capacity: usize,
    dropped_total: u64,
}

impl SampleRing {
    /// Creates a ring holding up to `capacity` samples (0 is treated as 1).
    pub fn with_capacity(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            buf: VecDeque::with_capacity(capacity),
            capacity,
            dropped_total: 0,
        }
    }

    /// Ring sized for `seconds` of audio at the given rate and channel count.
    pub fn for_duration(seconds: u32, sample_rate_hz: u32, channels: u16) -> Self {
        let n = (seconds as usize)
            .saturating_mul(sample_rate_hz as usize)
            .saturating_mul(channels as usize);
        Self::with_capacity(n)
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Appends samples, dropping the oldest if they do not fit. Returns the
    /// number of samples dropped. If `samples` is longer than the capacity,
    /// only its last `capacity` samples are kept.
    pub fn push_slice(&mut self, samples: &[f32]) -> usize {
        let incoming = samples.len();
        let kept = if incoming > self.capacity {
            &samples[incoming - self.capacity..]
        } else {
            samples
        };
        let overflow = (self.buf.len() + kept.len()).saturating_sub(self.capacity);
        for _ in 0..overflow {
            self.buf.pop_front();
        }
        self.buf.extend(kept.iter().copied());
        let dropped = (incoming - kept.len()) + overflow;
        self.dropped_total = self.dropped_total.saturating_add(dropped as u64);
        dropped
    }

    /// Moves all buffered samples (oldest first) onto the end of `out`.
    /// Returns the number moved; the ring is empty afterwards.
    pub fn drain_into(&mut self, out: &mut Vec<f32>) -> usize {
        let n = self.buf.len();
        out.extend(self.buf.drain(..));
        n
    }

    /// Total samples dropped since creation.
    pub fn dropped_total(&self) -> u64 {
        self.dropped_total
    }

    /// Empties the ring (the dropped counter is kept).
    pub fn clear(&mut self) {
        self.buf.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(range: std::ops::Range<u32>) -> Vec<f32> {
        range.map(|v| v as f32).collect()
    }

    #[test]
    fn fill_exactly_to_capacity_drops_nothing() {
        let mut r = SampleRing::with_capacity(5);
        assert_eq!(r.push_slice(&seq(0..5)), 0);
        assert_eq!(r.len(), 5);
        assert_eq!(r.dropped_total(), 0);
    }

    #[test]
    fn overflow_by_three_drops_oldest_and_keeps_order() {
        let mut r = SampleRing::with_capacity(5);
        r.push_slice(&seq(0..5));
        assert_eq!(r.push_slice(&seq(5..8)), 3);
        let mut out = Vec::new();
        r.drain_into(&mut out);
        assert_eq!(out, seq(3..8));
    }

    #[test]
    fn single_push_larger_than_capacity_keeps_last_samples() {
        let mut r = SampleRing::with_capacity(4);
        r.push_slice(&[100.0]);
        assert_eq!(r.push_slice(&seq(0..10)), 7);
        assert_eq!(r.len(), 4);
        let mut out = Vec::new();
        r.drain_into(&mut out);
        assert_eq!(out, seq(6..10));
        assert_eq!(r.dropped_total(), 7);
    }

    #[test]
    fn drain_preserves_order_across_wraparound() {
        let mut r = SampleRing::with_capacity(4);
        r.push_slice(&seq(0..3));
        let mut first = Vec::new();
        r.drain_into(&mut first);
        r.push_slice(&seq(3..6));
        r.push_slice(&seq(6..8));
        let mut out = vec![-1.0];
        assert_eq!(r.drain_into(&mut out), 4);
        assert_eq!(out, vec![-1.0, 4.0, 5.0, 6.0, 7.0]);
    }

    #[test]
    fn drain_empties_and_second_drain_moves_zero() {
        let mut r = SampleRing::with_capacity(4);
        r.push_slice(&seq(0..3));
        let mut out = Vec::new();
        assert_eq!(r.drain_into(&mut out), 3);
        assert!(r.is_empty());
        assert_eq!(r.drain_into(&mut out), 0);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn dropped_total_accumulates() {
        let mut r = SampleRing::with_capacity(3);
        r.push_slice(&seq(0..5)); // 2 dropped
        r.push_slice(&seq(5..7)); // 2 dropped
        assert_eq!(r.dropped_total(), 4);
        r.clear();
        assert!(r.is_empty());
        assert_eq!(r.dropped_total(), 4);
    }

    #[test]
    fn zero_capacity_becomes_one() {
        let mut r = SampleRing::with_capacity(0);
        assert_eq!(r.capacity(), 1);
        assert_eq!(r.push_slice(&[1.0, 2.0]), 1);
        let mut out = Vec::new();
        r.drain_into(&mut out);
        assert_eq!(out, vec![2.0]);
    }

    #[test]
    fn for_duration_computes_capacity() {
        assert_eq!(SampleRing::for_duration(2, 16_000, 1).capacity(), 32_000);
        assert_eq!(SampleRing::for_duration(2, 48_000, 2).capacity(), 192_000);
    }

    #[test]
    fn cap_08_ring_buffer_overflow_drops_oldest_and_memory_bounded() {
        // 2 s mono at 16 kHz; the producer outruns the consumer by 0.5 s.
        let mut r = SampleRing::for_duration(2, 16_000, 1);
        let cap = r.capacity();
        let total = cap + 8_000;
        let all: Vec<f32> = (0..total).map(|v| v as f32).collect();
        let mut dropped = 0;
        for chunk in all.chunks(320) {
            dropped += r.push_slice(chunk);
            assert!(r.len() <= cap, "buffer must stay bounded");
        }
        // Overflow is reported (basis for the `audio_overflow` event).
        assert_eq!(dropped, 8_000);
        assert_eq!(r.dropped_total(), 8_000);
        // Oldest dropped: what remains is the newest `cap` samples, in order.
        let mut out = Vec::new();
        r.drain_into(&mut out);
        assert_eq!(out.len(), cap);
        assert_eq!(out[0], 8_000.0);
        assert_eq!(out[cap - 1], (total - 1) as f32);
        assert!(out.windows(2).all(|w| w[1] == w[0] + 1.0));
    }
}
