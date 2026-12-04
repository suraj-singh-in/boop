//! Energy-based voice activity detection, level helpers and silence trimming.
//! Pure logic on mono f32 samples in [-1, 1]; no I/O.

/// Pad kept around speech when trimming, so word edges are not cut.
pub const DEFAULT_TRIM_PAD_MS: u32 = 200;

const FLOOR_DB: f32 = -100.0;
const TRIM_THRESHOLD_DB: f32 = -40.0;
const TRIM_WINDOW_MS: u64 = 10;

/// Root-mean-square level; 0.0 for an empty slice.
pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    (sum / samples.len() as f64).sqrt() as f32
}

/// Largest absolute sample; 0.0 for an empty slice.
pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |m, &x| m.max(x.abs()))
}

/// Linear level to dBFS, floored at -100 so callers never see -inf or NaN.
pub fn to_dbfs(level: f32) -> f32 {
    if level.is_nan() || level <= 1e-5 {
        return FLOOR_DB;
    }
    (20.0 * level.log10()).max(FLOOR_DB)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadEvent {
    SpeechStart,
    SpeechEnd,
    None,
}

/// Simple RMS-threshold VAD with debounce (`min_speech_ms`) and hangover (`hang_ms`).
#[derive(Debug, Clone)]
pub struct EnergyVad {
    pub threshold_db: f32,
    pub hang_ms: u32,
    pub min_speech_ms: u32,
    sample_rate_hz: u32,
    speaking: bool,
    // Counted in samples (not float seconds) to avoid drift.
    loud_run: u64,
    quiet_run: u64,
}

impl EnergyVad {
    pub fn new(sample_rate_hz: u32) -> Self {
        Self {
            threshold_db: -40.0,
            hang_ms: 700,
            min_speech_ms: 100,
            sample_rate_hz,
            speaking: false,
            loud_run: 0,
            quiet_run: 0,
        }
    }

    fn ms_to_samples(&self, ms: u32) -> u64 {
        u64::from(ms) * u64::from(self.sample_rate_hz) / 1000
    }

    pub fn is_speaking(&self) -> bool {
        self.speaking
    }

    pub fn reset(&mut self) {
        self.speaking = false;
        self.loud_run = 0;
        self.quiet_run = 0;
    }

    pub fn process(&mut self, frame: &[f32]) -> VadEvent {
        let len = frame.len() as u64;
        let loud = to_dbfs(rms(frame)) >= self.threshold_db;
        if self.speaking {
            if loud {
                self.quiet_run = 0;
            } else {
                self.quiet_run += len;
                if self.quiet_run >= self.ms_to_samples(self.hang_ms) {
                    self.reset();
                    return VadEvent::SpeechEnd;
                }
            }
        } else if loud {
            self.loud_run += len;
            if self.loud_run >= self.ms_to_samples(self.min_speech_ms) {
                self.speaking = true;
                self.loud_run = 0;
                self.quiet_run = 0;
                return VadEvent::SpeechStart;
            }
        } else {
            self.loud_run = 0;
        }
        VadEvent::None
    }
}

/// Speech gate (T-102): lower than the VAD threshold so quiet speakers still count.
pub const SPEECH_GATE_DB: f32 = -50.0;
/// Less speech than this in a clip means nothing worth transcribing (Whisper invents
/// "Thank you." on near-silence).
pub const MIN_SPEECH_MS: u32 = 150;
const GATE_WINDOW_MS: u32 = 30;

/// Milliseconds of audio in 30 ms windows whose level reaches `SPEECH_GATE_DB`.
pub fn speech_ms(samples: &[f32], sample_rate_hz: u32) -> u32 {
    let win = ((sample_rate_hz * GATE_WINDOW_MS / 1000) as usize).max(1);
    let loud = samples
        .chunks(win)
        .filter(|w| w.len() == win && to_dbfs(rms(w)) >= SPEECH_GATE_DB)
        .count();
    u32::try_from(loud)
        .unwrap_or(u32::MAX)
        .saturating_mul(GATE_WINDOW_MS)
}

/// True when the clip has enough speech to send to a speech model.
pub fn has_speech(samples: &[f32], sample_rate_hz: u32) -> bool {
    speech_ms(samples, sample_rate_hz) >= MIN_SPEECH_MS
}

/// All (or nearly all) zeros: a muted or broken microphone, not a quiet room.
pub fn is_digital_silence(samples: &[f32]) -> bool {
    rms(samples) < 1e-5
}

/// Drops leading/trailing silence, keeping `pad_ms` around the speech.
/// Returns an empty slice when nothing is loud enough.
pub fn trim_silence(samples: &[f32], sample_rate_hz: u32, pad_ms: u32) -> &[f32] {
    let win = ((TRIM_WINDOW_MS * u64::from(sample_rate_hz) / 1000) as usize).max(1);
    let is_loud = |w: &[f32]| to_dbfs(rms(w)) >= TRIM_THRESHOLD_DB;
    let Some(first) = samples.chunks(win).position(is_loud) else {
        return &[];
    };
    let last = samples.chunks(win).rposition(is_loud).unwrap_or(first);
    let pad = (u64::from(pad_ms) * u64::from(sample_rate_hz) / 1000) as usize;
    let start = (first * win).saturating_sub(pad);
    let end = ((last + 1) * win).saturating_add(pad).min(samples.len());
    &samples[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: u32, amp: f32) -> Vec<f32> {
        (0..(16 * ms) as usize)
            .map(|i| (i as f32 * 0.12).sin() * amp)
            .collect()
    }

    #[test]
    fn t102_speech_gate() {
        // Digital silence, room hiss, a short click: no speech.
        assert!(!has_speech(&vec![0.0; 16_000], 16_000));
        assert!(is_digital_silence(&vec![0.0; 16_000]));
        assert!(!has_speech(&tone(1_000, 0.001), 16_000)); // ≈ -63 dBFS
        let mut click = vec![0.0; 16_000];
        click.extend(tone(60, 0.5));
        assert!(!has_speech(&click, 16_000));
        // Quiet but real speech (≈ -43 dBFS) and normal speech count.
        assert!(has_speech(&tone(400, 0.01), 16_000));
        assert!(has_speech(&tone(1_000, 0.3), 16_000));
        assert!(!is_digital_silence(&tone(1_000, 0.001)));
        assert_eq!(speech_ms(&tone(300, 0.3), 16_000), 300);
    }

    const RATE: u32 = 16_000;

    fn sine(freq: f32, amp: f32, ms: u32, rate: u32) -> Vec<f32> {
        let n = (ms * rate / 1000) as usize;
        (0..n)
            .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin())
            .collect()
    }

    fn silence(ms: u32, rate: u32) -> Vec<f32> {
        vec![0.0; (ms * rate / 1000) as usize]
    }

    /// Feeds 20 ms frames; returns (event, ms-at-end-of-frame) for non-None events.
    fn run(vad: &mut EnergyVad, signal: &[f32]) -> Vec<(VadEvent, u32)> {
        let frame = (20 * RATE / 1000) as usize;
        let mut out = Vec::new();
        for (i, f) in signal.chunks(frame).enumerate() {
            let ev = vad.process(f);
            if ev != VadEvent::None {
                out.push((ev, (i as u32 + 1) * 20));
            }
        }
        out
    }

    #[test]
    fn rms_of_full_scale_sine_is_inv_sqrt2() {
        let s = sine(440.0, 1.0, 1000, RATE);
        assert!((rms(&s) - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01);
        assert_eq!(rms(&[]), 0.0);
    }

    #[test]
    fn peak_is_max_abs() {
        assert_eq!(peak(&[0.1, -0.8, 0.5]), 0.8);
        assert_eq!(peak(&[]), 0.0);
    }

    #[test]
    fn dbfs_is_floored_and_finite() {
        assert!(to_dbfs(1.0).abs() < 1e-6);
        assert_eq!(to_dbfs(0.0), -100.0);
        assert_eq!(to_dbfs(f32::NAN), -100.0);
        assert!((to_dbfs(0.1) + 20.0).abs() < 1e-4);
    }

    #[test]
    fn silence_produces_no_events() {
        let mut vad = EnergyVad::new(RATE);
        assert!(run(&mut vad, &silence(2000, RATE)).is_empty());
        assert!(!vad.is_speaking());
    }

    #[test]
    fn short_click_is_ignored() {
        let mut vad = EnergyVad::new(RATE);
        let mut sig = silence(200, RATE);
        sig.extend(sine(440.0, 0.5, 40, RATE));
        sig.extend(silence(1000, RATE));
        assert!(run(&mut vad, &sig).is_empty());
    }

    #[test]
    fn speech_then_hang_emits_start_and_end_once() {
        let mut vad = EnergyVad::new(RATE);
        let mut sig = sine(440.0, 0.5, 300, RATE);
        sig.extend(silence(800, RATE));
        let events = run(&mut vad, &sig);
        let kinds: Vec<_> = events.iter().map(|e| e.0).collect();
        assert_eq!(kinds, vec![VadEvent::SpeechStart, VadEvent::SpeechEnd]);
        // Speech ends at 300 ms; 700 ms of quiet is reached at 1000 ms, not before.
        assert_eq!(events[1].1, 1000);
        assert!(!vad.is_speaking());
    }

    #[test]
    fn short_gap_inside_speech_does_not_end_it() {
        let mut vad = EnergyVad::new(RATE);
        let mut sig = sine(440.0, 0.5, 300, RATE);
        sig.extend(silence(300, RATE));
        sig.extend(sine(440.0, 0.5, 300, RATE));
        let events = run(&mut vad, &sig);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, VadEvent::SpeechStart);
        assert!(vad.is_speaking());
    }

    #[test]
    fn trim_keeps_speech_plus_padding() {
        let mut sig = silence(500, RATE);
        sig.extend(sine(440.0, 0.5, 300, RATE));
        sig.extend(silence(500, RATE));
        let out = trim_silence(&sig, RATE, DEFAULT_TRIM_PAD_MS);
        let expected = (700 * RATE / 1000) as i64;
        let window = (10 * RATE / 1000) as i64;
        assert!((out.len() as i64 - expected).abs() <= window);
    }

    #[test]
    fn trim_of_all_silence_is_empty() {
        assert!(trim_silence(&silence(500, RATE), RATE, 200).is_empty());
        assert!(trim_silence(&[], RATE, 200).is_empty());
    }

    #[test]
    fn trim_pad_is_clamped_at_edges() {
        let mut sig = silence(50, RATE);
        sig.extend(sine(440.0, 0.5, 100, RATE));
        sig.extend(silence(50, RATE));
        let out = trim_silence(&sig, RATE, 200);
        assert_eq!(out.len(), sig.len());
    }
}
