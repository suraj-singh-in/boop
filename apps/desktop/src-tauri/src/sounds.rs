//! Start/stop/error cue sounds (T-104).

use std::sync::OnceLock;

use sayai_audio::playback::{self, Sound};
use sayai_core::domain::CaptureStatus;
use sayai_core::settings::SoundSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    Start,
    Stop,
    Error,
}

/// Which cue a new capture status plays: recording starts (or resumes), the user stops,
/// or the session fails. Everything else is silent.
pub fn cue_for(status: CaptureStatus) -> Option<Cue> {
    match status {
        CaptureStatus::Capturing => Some(Cue::Start),
        CaptureStatus::Finalizing => Some(Cue::Stop),
        CaptureStatus::Failed => Some(Cue::Error),
        _ => None,
    }
}

const START: &[u8] = include_bytes!("../sounds/start.wav");
const STOP: &[u8] = include_bytes!("../sounds/stop.wav");
const ERROR: &[u8] = include_bytes!("../sounds/error.wav");

fn builtin(cue: Cue) -> Option<&'static Sound> {
    static CACHE: OnceLock<[Option<Sound>; 3]> = OnceLock::new();
    let all = CACHE.get_or_init(|| [START, STOP, ERROR].map(|bytes| Sound::from_wav(bytes).ok()));
    all[cue as usize].as_ref()
}

/// The user's own WAV for this cue, when set and readable; else the built-in one.
fn sound_for(cue: Cue, settings: &SoundSettings) -> Option<Sound> {
    let custom = match cue {
        Cue::Start => settings.start_path.as_deref(),
        Cue::Stop => settings.stop_path.as_deref(),
        Cue::Error => None,
    };
    custom
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| Sound::from_wav(&bytes).ok())
        .or_else(|| builtin(cue).cloned())
}

/// Plays the cue for `status` when sounds are on. Never blocks, never fails loudly.
pub fn play_for(status: CaptureStatus, settings: &SoundSettings) {
    if !settings.enabled {
        return;
    }
    if let Some(sound) = cue_for(status).and_then(|cue| sound_for(cue, settings)) {
        playback::play(&sound, settings.volume);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_follow_the_capture_states() {
        assert_eq!(cue_for(CaptureStatus::Capturing), Some(Cue::Start));
        assert_eq!(cue_for(CaptureStatus::Finalizing), Some(Cue::Stop));
        assert_eq!(cue_for(CaptureStatus::Failed), Some(Cue::Error));
        for quiet in [
            CaptureStatus::Idle,
            CaptureStatus::Starting,
            CaptureStatus::Inserting,
            CaptureStatus::Processing,
            CaptureStatus::Completed,
            CaptureStatus::Cancelled,
            CaptureStatus::Paused,
        ] {
            assert_eq!(cue_for(quiet), None, "{quiet:?}");
        }
    }

    #[test]
    fn builtin_sounds_decode_and_bad_custom_files_fall_back() {
        for cue in [Cue::Start, Cue::Stop, Cue::Error] {
            assert!(builtin(cue).is_some());
        }
        let s = SoundSettings {
            start_path: Some(r"C:\nope\missing.wav".into()),
            ..SoundSettings::default()
        };
        let got = sound_for(Cue::Start, &s).unwrap();
        assert_eq!(
            got.samples.len(),
            builtin(Cue::Start).unwrap().samples.len()
        );
    }
}

/// Plays a cue now with the saved volume, for "Play" in Settings › Audio (T-104).
/// `cue` is "start", "stop" or "error"; anything else is ignored.
#[tauri::command]
pub fn preview_cue(cue: String, settings: tauri::State<'_, crate::model_root::SettingsState>) {
    let cue = match cue.as_str() {
        "start" => Cue::Start,
        "stop" => Cue::Stop,
        "error" => Cue::Error,
        _ => return,
    };
    let s = settings.get().sounds;
    if let Some(sound) = sound_for(cue, &s) {
        playback::play(&sound, s.volume);
    }
}
