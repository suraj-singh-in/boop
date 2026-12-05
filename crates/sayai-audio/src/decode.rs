//! Audio file import (T-106): decode common formats to 16 kHz mono, then split into pieces
//! a speech model can take (≤ 28 s, cut at the quietest moment near the limit).

use std::path::Path;

use sayai_core::error::{ErrorCode, SayAIError};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::resample::{resample_to_16k, STT_SAMPLE_RATE_HZ};

/// File types offered in the "Import audio" picker.
pub const SUPPORTED_EXTENSIONS: &[&str] =
    &["wav", "mp3", "m4a", "aac", "mp4", "ogg", "oga", "flac"];

/// Longest piece sent to the model (Whisper reads 30 s windows).
pub const MAX_PIECE_SECONDS: u32 = 28;
/// Imports longer than this are refused (memory: 3 h of 16 kHz f32 ≈ 690 MB is too much).
pub const MAX_IMPORT_SECONDS: u32 = 2 * 60 * 60;

fn unsupported(msg: impl Into<String>) -> SayAIError {
    SayAIError::new(ErrorCode::InvalidPath, msg)
}

/// Decodes `path` to 16 kHz mono f32.
pub fn decode_file(path: &Path) -> Result<Vec<f32>, SayAIError> {
    let file =
        std::fs::File::open(path).map_err(|e| unsupported(format!("cannot open the file: {e}")))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|_| {
            unsupported("This file type isn't supported. Try WAV, MP3, M4A, OGG or FLAC.")
        })?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| unsupported("The file has no audio."))?;
    let track_id = track.id;
    let rate = track
        .codec_params
        .sample_rate
        .ok_or_else(|| unsupported("The file has no sample rate."))?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|_| {
            unsupported("This audio format isn't supported (e.g. Opus). Try MP3 or WAV.")
        })?;

    let max_samples = u64::from(MAX_IMPORT_SECONDS) * u64::from(rate);
    let mut mono: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => return Err(unsupported(format!("The file is damaged: {e}"))),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // A bad frame is skipped, as players do.
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(unsupported(format!("The file is damaged: {e}"))),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        mono.extend(
            buf.samples()
                .chunks(channels)
                .map(|f| f.iter().sum::<f32>() / channels as f32),
        );
        if mono.len() as u64 > max_samples {
            return Err(unsupported("The recording is longer than 2 hours."));
        }
    }
    if mono.is_empty() {
        return Err(unsupported("The file has no audio."));
    }
    resample_to_16k(&mono, rate)
}

/// Splits 16 kHz audio into pieces of at most `MAX_PIECE_SECONDS`, cutting at the quietest
/// 50 ms window in the last 5 s before each limit so words are rarely split.
/// Returns `(offset_ms, samples)` pairs.
pub fn split_pieces(audio: &[f32]) -> Vec<(u64, Vec<f32>)> {
    let rate = STT_SAMPLE_RATE_HZ as usize;
    let max = MAX_PIECE_SECONDS as usize * rate;
    let search = 5 * rate;
    let win = rate / 20;
    let mut out = Vec::new();
    let mut start = 0;
    while start < audio.len() {
        let mut end = (start + max).min(audio.len());
        if end < audio.len() {
            let from = end.saturating_sub(search).max(start + win);
            let mut best = (f32::MAX, end);
            let mut i = from;
            while i + win <= end {
                let e = sayai_core::vad::rms(&audio[i..i + win]);
                if e < best.0 {
                    best = (e, i + win / 2);
                }
                i += win;
            }
            end = best.1;
        }
        let offset_ms = (start as u64 * 1000) / rate as u64;
        out.push((offset_ms, audio[start..end].to_vec()));
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_a_wav_fixture_to_16k() {
        let p = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/hello_en_3s.wav"
        ));
        let audio = decode_file(p).unwrap();
        let secs = audio.len() as f32 / 16_000.0;
        assert!((3.0..3.4).contains(&secs), "{secs}");
    }

    #[test]
    fn decodes_the_mp3_fixture() {
        let p = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/sample-speech-1m.mp3"
        ));
        let audio = decode_file(p).unwrap();
        let secs = audio.len() as f32 / 16_000.0;
        assert!((50.0..70.0).contains(&secs), "{secs}");
    }

    #[test]
    fn bad_files_are_clear_errors() {
        let dir = std::env::temp_dir();
        let txt = dir.join(format!("sayai-decode-{}.mp3", std::process::id()));
        std::fs::write(&txt, b"not audio at all").unwrap();
        assert!(decode_file(&txt).is_err());
        let _ = std::fs::remove_file(&txt);
        assert!(decode_file(Path::new(r"C:\nope\missing.wav")).is_err());
    }

    #[test]
    fn pieces_cover_everything_and_cut_in_quiet_places() {
        let rate = 16_000;
        // 70 s: loud tone with a silent gap at 25–25.5 s and 52–52.5 s.
        let mut audio: Vec<f32> = (0..70 * rate)
            .map(|i| (i as f32 * 0.05).sin() * 0.5)
            .collect();
        for gap in [25 * rate, 52 * rate] {
            for s in &mut audio[gap..gap + rate / 2] {
                *s = 0.0;
            }
        }
        let pieces = split_pieces(&audio);
        let total: usize = pieces.iter().map(|(_, p)| p.len()).sum();
        assert_eq!(total, audio.len());
        assert!(pieces.iter().all(|(_, p)| p.len() <= 28 * rate));
        // First cut lands inside the first gap.
        let first = pieces[0].1.len();
        assert!(
            (25 * rate..25 * rate + rate / 2).contains(&first),
            "{first}"
        );
        assert_eq!(pieces[1].0, first as u64 * 1000 / rate as u64);
        assert!(split_pieces(&[]).is_empty());
    }
}
