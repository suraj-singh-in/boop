//! Kept recordings (T-105): when the user turns on "Keep audio recordings", each session's
//! 16 kHz audio is written as `<dir>/<session id>.wav`. Files whose session no longer exists
//! in History are removed by [`sweep`], so deleting history (one item, all, or by retention)
//! never leaves audio behind.

use std::collections::HashSet;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use sayai_core::error::{ErrorCode, SayAIError};

use crate::resample::STT_SAMPLE_RATE_HZ;

fn io(e: impl std::fmt::Display) -> SayAIError {
    SayAIError::new(
        ErrorCode::Internal,
        format!("cannot save the recording: {e}"),
    )
}

/// Session ids are UUIDs; anything else is refused so a file name can never escape `dir`.
pub fn is_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Where a session's recording lives.
pub fn path_for(dir: &Path, session_id: &str) -> Option<PathBuf> {
    is_session_id(session_id).then(|| dir.join(format!("{session_id}.wav")))
}

/// Streams 16 kHz mono audio to a WAV file as it arrives (notes can be long).
pub struct AudioKeeper {
    path: PathBuf,
    writer: hound::WavWriter<BufWriter<File>>,
}

impl AudioKeeper {
    pub fn create(dir: &Path, session_id: &str) -> Result<Self, SayAIError> {
        let path = path_for(dir, session_id).ok_or_else(|| io("bad session id"))?;
        std::fs::create_dir_all(dir).map_err(io)?;
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: STT_SAMPLE_RATE_HZ,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let writer = hound::WavWriter::create(&path, spec).map_err(io)?;
        Ok(Self { path, writer })
    }

    pub fn append(&mut self, samples: &[f32]) -> Result<(), SayAIError> {
        for s in samples {
            let v = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
            self.writer.write_sample(v).map_err(io)?;
        }
        Ok(())
    }

    /// Completes the file and returns its path.
    pub fn finish(self) -> Result<PathBuf, SayAIError> {
        self.writer.finalize().map_err(io)?;
        Ok(self.path)
    }

    /// Drops the recording (session cancelled or nothing saved).
    pub fn discard(self) {
        let path = self.path.clone();
        drop(self.writer);
        let _ = std::fs::remove_file(path);
    }
}

/// Removes every `<id>.wav` in `dir` whose id is not in `live` (sessions still in History).
/// Returns how many files were removed.
pub fn sweep(dir: &Path, live: &HashSet<String>) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(stem) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|_| path.extension().is_some_and(|e| e == "wav"))
        else {
            continue;
        };
        if is_session_id(stem) && !live.contains(stem) && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sayai-keep-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn writes_a_readable_wav_and_sweeps_orphans() {
        let dir = temp_dir("sweep");
        let id = "0b5c6f3e-1111-4a2b-9c3d-123456789abc";
        let mut k = AudioKeeper::create(&dir, id).unwrap();
        k.append(&vec![0.25; 8_000]).unwrap();
        k.append(&vec![-0.25; 8_000]).unwrap();
        let path = k.finish().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let (rate, ch, samples) = sayai_core::wav::decode_wav_pcm16(&bytes).unwrap();
        assert_eq!((rate, ch, samples.len()), (16_000, 1, 16_000));

        // Another app's file and non-wav files are never touched.
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        std::fs::write(dir.join("not-a-session!.wav"), "x").unwrap();

        let mut live = HashSet::new();
        live.insert(id.to_string());
        assert_eq!(sweep(&dir, &live), 0);
        assert!(path.exists());
        assert_eq!(sweep(&dir, &HashSet::new()), 1);
        assert!(!path.exists());
        assert!(dir.join("notes.txt").exists());
        assert!(dir.join("not-a-session!.wav").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ids_cannot_escape_the_folder() {
        let dir = Path::new(r"C:\data\audio");
        assert!(path_for(dir, "..\\..\\x").is_none());
        assert!(path_for(dir, "a/b").is_none());
        assert!(path_for(dir, "").is_none());
        assert!(path_for(dir, "0b5c6f3e-1111").is_some());
    }

    #[test]
    fn discard_removes_the_file() {
        let dir = temp_dir("discard");
        let k = AudioKeeper::create(&dir, "abc-123").unwrap();
        let path = dir.join("abc-123.wav");
        assert!(path.exists());
        k.discard();
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
