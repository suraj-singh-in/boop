use crate::error::{ErrorCode, SayAIError};
use crate::hotkey::parse_hotkey;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum HotkeyMode {
    Hold,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum InsertionMethod {
    Paste,
    Type,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum HistoryRetention {
    #[serde(rename = "forever")]
    Forever,
    #[serde(rename = "30d")]
    Days30,
    #[serde(rename = "7d")]
    Days7,
    #[serde(rename = "none")]
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum OverlayPosition {
    BottomCenter,
    TopCenter,
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct AutoPolishSettings {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub provider_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct HotkeySettings {
    pub dictate: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
    pub mode: HotkeyMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hold_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct InsertionSettings {
    pub method: InsertionMethod,
    pub restore_clipboard: bool,
    pub paste_restore_delay_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct RetentionSettings {
    pub history: HistoryRetention,
    pub keep_audio: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct OverlaySettings {
    pub position: OverlayPosition,
    pub show_when_idle: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct UiSettings {
    pub theme: Theme,
    pub launch_at_login: bool,
    pub close_to_tray: bool,
    /// Set when the user finishes (or skips) onboarding; the app then opens on Home.
    /// Settings saved before this field existed read as false.
    #[serde(default)]
    pub onboarding_completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct WhisperSettings {
    pub unload_after_idle_minutes: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub threads: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub local_only: bool,
    pub model_root: String,
    pub active_speech_provider_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub active_ai_provider_id: Option<String>,
    pub auto_polish: AutoPolishSettings,
    pub language: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub input_device_id: Option<String>,
    pub hotkeys: HotkeySettings,
    pub insertion: InsertionSettings,
    pub retention: RetentionSettings,
    pub overlay: OverlaySettings,
    pub ui: UiSettings,
    pub whisper: WhisperSettings,
}

impl AppSettings {
    /// Defaults. The model folder and language come from the OS, so the caller passes them.
    pub fn defaults(model_root: impl Into<String>, language: impl Into<String>) -> Self {
        Self {
            local_only: false,
            model_root: model_root.into(),
            active_speech_provider_id: "whisper-local".to_string(),
            active_ai_provider_id: None,
            auto_polish: AutoPolishSettings {
                enabled: false,
                provider_id: None,
            },
            language: language.into(),
            input_device_id: None,
            hotkeys: HotkeySettings {
                dictate: "CapsLock".to_string(),
                note: None,
                mode: HotkeyMode::Hold,
                hold_ms: Some(300),
            },
            insertion: InsertionSettings {
                method: InsertionMethod::Paste,
                restore_clipboard: true,
                paste_restore_delay_ms: 400,
            },
            retention: RetentionSettings {
                history: HistoryRetention::Forever,
                keep_audio: false,
            },
            overlay: OverlaySettings {
                position: OverlayPosition::BottomCenter,
                show_when_idle: false,
            },
            ui: UiSettings {
                theme: Theme::System,
                launch_at_login: false,
                close_to_tray: true,
                onboarding_completed: false,
            },
            whisper: WhisperSettings {
                unload_after_idle_minutes: 10,
                threads: None,
            },
        }
    }

    /// Checks every rule below and returns the first failure.
    pub fn validate(&self) -> Result<(), SayAIError> {
        if !is_absolute_path(&self.model_root) {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "modelRoot must be an absolute path",
            ));
        }

        let validate_provider_id = |id: &Option<String>, field_name: &str| {
            if let Some(id) = id {
                if id.is_empty()
                    || id.len() > 64
                    || !id
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                {
                    return Err(SayAIError::new(
                        ErrorCode::SettingsInvalid,
                        format!("{field_name} is invalid"),
                    ));
                }
            }
            Ok(())
        };

        validate_provider_id(
            &Some(self.active_speech_provider_id.clone()),
            "activeSpeechProviderId",
        )?;
        validate_provider_id(&self.active_ai_provider_id, "activeAiProviderId")?;
        validate_provider_id(&self.auto_polish.provider_id, "autoPolish.providerId")?;

        if self.auto_polish.enabled && self.auto_polish.provider_id.is_none() {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "autoPolish.providerId is required when enabled",
            ));
        }

        if self.language != "auto"
            && self.language != "hinglish"
            && !(self.language.len() >= 2
                && self.language.len() <= 3
                && self.language.chars().all(|c| c.is_ascii_lowercase()))
        {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "language is invalid",
            ));
        }

        parse_hotkey(&self.hotkeys.dictate)?;
        if let Some(ref note) = self.hotkeys.note {
            parse_hotkey(note)?;
        }

        if let Some(ms) = self.hotkeys.hold_ms {
            if !(150..=1000).contains(&ms) {
                return Err(SayAIError::new(
                    ErrorCode::SettingsInvalid,
                    "hotkeys.holdMs must be 150-1000",
                ));
            }
        }

        if !(100..=2000).contains(&self.insertion.paste_restore_delay_ms) {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "insertion.pasteRestoreDelayMs must be 100-2000",
            ));
        }

        if !(1..=120).contains(&self.whisper.unload_after_idle_minutes) {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "whisper.unloadAfterIdleMinutes must be 1-120",
            ));
        }

        if let Some(threads) = self.whisper.threads {
            if !(1..=64).contains(&threads) {
                return Err(SayAIError::new(
                    ErrorCode::SettingsInvalid,
                    "whisper.threads must be 1-64",
                ));
            }
        }

        Ok(())
    }
}

/// True for `C:\x`, `c:/x` (drive letter + ':' + '\' or '/'), UNC `\\server\share`,
/// and, on non-Windows systems only, `/x`.
pub fn is_absolute_path(p: &str) -> bool {
    // On Windows a single leading '\' or '/' is relative to the current drive,
    // so only UNC (`\\`) counts there.
    if p.starts_with(r"\\") || (cfg!(not(windows)) && p.starts_with('/')) {
        return true;
    }
    let b = p.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ok() -> AppSettings {
        AppSettings::defaults(r"C:\Users\me\SayAI\models", "en")
    }

    #[test]
    fn defaults_are_valid() {
        let s = ok();
        assert!(s.validate().is_ok());
        assert_eq!(s.hotkeys.dictate, "CapsLock");
        assert_eq!(s.hotkeys.hold_ms, Some(300));
        assert_eq!(s.insertion.paste_restore_delay_ms, 400);
        assert!(!s.ui.onboarding_completed);
    }

    #[test]
    fn settings_saved_before_onboarding_flag_still_load() {
        let mut v = serde_json::to_value(ok()).unwrap();
        v["ui"]
            .as_object_mut()
            .unwrap()
            .remove("onboardingCompleted");
        let s: AppSettings = serde_json::from_value(v).unwrap();
        assert!(!s.ui.onboarding_completed);
        let mut done = ok();
        done.ui.onboarding_completed = true;
        let back: AppSettings =
            serde_json::from_value(serde_json::to_value(&done).unwrap()).unwrap();
        assert!(back.ui.onboarding_completed);
    }

    #[test]
    fn absolute_paths() {
        assert!(is_absolute_path(r"C:\x"));
        assert!(is_absolute_path("c:/x"));
        assert!(is_absolute_path(r"\\srv\share"));
        assert_eq!(is_absolute_path("/home/x"), cfg!(not(windows)));
        assert!(!is_absolute_path("models"));
        assert!(!is_absolute_path(r".\models"));
        assert!(!is_absolute_path("C:"));
        assert!(!is_absolute_path(""));
        assert!(!is_absolute_path(r"\models"));
        assert!(!is_absolute_path("1:/x"));
    }

    #[test]
    fn rejects_relative_model_root() {
        let mut s = ok();
        s.model_root = "models".to_string();
        let err = s.validate().unwrap_err();
        assert_eq!(err.code, ErrorCode::SettingsInvalid);
        assert!(err.message.contains("modelRoot"));
    }

    #[test]
    fn rejects_bad_provider_id() {
        let mut s = ok();
        s.active_ai_provider_id = Some("Whisper Local".to_string());
        let err = s.validate().unwrap_err();
        assert_eq!(err.code, ErrorCode::SettingsInvalid);
        assert!(err.message.contains("activeAiProviderId"));

        let mut s = ok();
        s.active_speech_provider_id = "Whisper-Local".to_string();
        assert!(s.validate().is_err());
        s.active_speech_provider_id = String::new();
        assert!(s.validate().is_err());
    }

    #[test]
    fn requires_polish_provider_when_enabled() {
        let mut s = ok();
        s.auto_polish.enabled = true;
        s.auto_polish.provider_id = None;
        assert!(s.validate().is_err());

        s.auto_polish.provider_id = Some("ollama".to_string());
        assert!(s.validate().is_ok());
    }

    #[test]
    fn language_rules() {
        let mut s = ok();
        s.language = "auto".to_string();
        assert!(s.validate().is_ok());
        s.language = "en".to_string();
        assert!(s.validate().is_ok());
        s.language = "haw".to_string();
        assert!(s.validate().is_ok());
        s.language = "hinglish".to_string();
        assert!(s.validate().is_ok());

        s.language = "EN".to_string();
        assert!(s.validate().is_err());
        s.language = "english".to_string();
        assert!(s.validate().is_err());
        s.language = "".to_string();
        assert!(s.validate().is_err());
    }

    #[test]
    fn rejects_bad_hotkey() {
        let mut s = ok();
        s.hotkeys.dictate = "Ctrl+Shift".to_string();
        assert!(s.validate().is_err());

        let mut s2 = ok();
        s2.hotkeys.note = Some("D".to_string());
        assert!(s2.validate().is_err());
    }

    #[test]
    fn hold_ms_bounds() {
        let mut s = ok();
        s.hotkeys.hold_ms = Some(149);
        assert!(s.validate().is_err());
        s.hotkeys.hold_ms = Some(150);
        assert!(s.validate().is_ok());
        s.hotkeys.hold_ms = Some(1000);
        assert!(s.validate().is_ok());
        s.hotkeys.hold_ms = Some(1001);
        assert!(s.validate().is_err());
        s.hotkeys.hold_ms = None;
        assert!(s.validate().is_ok());
    }

    #[test]
    fn paste_delay_bounds() {
        let mut s = ok();
        s.insertion.paste_restore_delay_ms = 99;
        assert!(s.validate().is_err());
        s.insertion.paste_restore_delay_ms = 100;
        assert!(s.validate().is_ok());
        s.insertion.paste_restore_delay_ms = 2000;
        assert!(s.validate().is_ok());
        s.insertion.paste_restore_delay_ms = 2001;
        assert!(s.validate().is_err());
    }

    #[test]
    fn whisper_bounds() {
        let mut s = ok();
        s.whisper.unload_after_idle_minutes = 0;
        assert!(s.validate().is_err());
        s.whisper.unload_after_idle_minutes = 121;
        assert!(s.validate().is_err());
        s.whisper.unload_after_idle_minutes = 10;

        s.whisper.threads = Some(0);
        assert!(s.validate().is_err());
        s.whisper.threads = Some(65);
        assert!(s.validate().is_err());
        s.whisper.threads = Some(8);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn json_shape() {
        let s = ok();
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["hotkeys"]["holdMs"], json!(300));
        assert_eq!(v["retention"]["history"], json!("forever"));
        assert_eq!(v["overlay"]["position"], json!("bottom_center"));
        assert!(v.get("activeAiProviderId").is_none());
    }

    #[test]
    fn history_30d_round_trips() {
        let val = serde_json::from_value::<HistoryRetention>(json!("30d")).unwrap();
        assert_eq!(val, HistoryRetention::Days30);
    }

    #[test]
    fn rejects_unknown_enum_value() {
        let res: Result<Theme, _> = serde_json::from_value(json!("blue"));
        assert!(res.is_err());
    }
}
