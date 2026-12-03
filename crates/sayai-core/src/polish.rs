//! Auto-polish decision (P0-14, AI-04): pure logic deciding whether the AI
//! "cleanup" action runs on a dictation transcript before insertion.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::{CaptureMode, ProcessingLocation};
use crate::settings::AppSettings;

/// Everything the decision depends on.
pub struct PolishInputs<'a> {
    pub settings: &'a AppSettings,
    pub mode: CaptureMode,
    /// Location of the configured AI provider, or `None` if it is not set up / not found.
    pub provider_location: Option<ProcessingLocation>,
    /// Disclosure accepted for that provider (cloud providers need it).
    pub disclosure_accepted: bool,
    pub text: &'a str,
}

/// Why Auto-polish was skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SkipReason {
    Disabled,
    EmptyText,
    UnsupportedMode,
    NoProvider,
    LocalOnlyBlocksCloud,
    DisclosureRequired,
}

impl SkipReason {
    /// Short user-facing notice, or `None` when the skip is silent.
    pub fn notice(self) -> Option<&'static str> {
        match self {
            SkipReason::Disabled | SkipReason::EmptyText | SkipReason::UnsupportedMode => None,
            SkipReason::NoProvider => Some("Polish skipped: no AI provider is set up"),
            SkipReason::LocalOnlyBlocksCloud => Some("Polish skipped: Local-only mode is on"),
            SkipReason::DisclosureRequired => {
                Some("Polish skipped: cloud provider disclosure not accepted")
            }
        }
    }
}

/// Outcome of [`decide`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolishDecision {
    Run { provider_id: String },
    Skip(SkipReason),
}

/// Decide whether Auto-polish should run. Rules are applied in order.
pub fn decide(inputs: &PolishInputs) -> PolishDecision {
    let polish = &inputs.settings.auto_polish;
    if !polish.enabled {
        return PolishDecision::Skip(SkipReason::Disabled);
    }
    if inputs.text.trim().is_empty() {
        return PolishDecision::Skip(SkipReason::EmptyText);
    }
    // Developer decision 2026-12-04: polish dictation and notes; captions/commands never.
    if !matches!(inputs.mode, CaptureMode::Dictation | CaptureMode::Note) {
        return PolishDecision::Skip(SkipReason::UnsupportedMode);
    }
    let (Some(provider_id), Some(location)) =
        (polish.provider_id.as_ref(), inputs.provider_location)
    else {
        return PolishDecision::Skip(SkipReason::NoProvider);
    };
    if location == ProcessingLocation::Cloud {
        if inputs.settings.local_only {
            return PolishDecision::Skip(SkipReason::LocalOnlyBlocksCloud);
        }
        if !inputs.disclosure_accepted {
            return PolishDecision::Skip(SkipReason::DisclosureRequired);
        }
    }
    PolishDecision::Run {
        provider_id: provider_id.clone(),
    }
}

#[cfg(test)]
mod polish_tests {
    use super::*;

    fn settings() -> AppSettings {
        let mut s = AppSettings::defaults(r"C:\m", "en");
        s.auto_polish.enabled = true;
        s.auto_polish.provider_id = Some("claude".to_string());
        s
    }

    fn run(
        s: &AppSettings,
        mode: CaptureMode,
        loc: Option<ProcessingLocation>,
        disclosed: bool,
        text: &str,
    ) -> PolishDecision {
        decide(&PolishInputs {
            settings: s,
            mode,
            provider_location: loc,
            disclosure_accepted: disclosed,
            text,
        })
    }

    fn skip(r: SkipReason) -> PolishDecision {
        PolishDecision::Skip(r)
    }

    const D: CaptureMode = CaptureMode::Dictation;
    const CLOUD: Option<ProcessingLocation> = Some(ProcessingLocation::Cloud);
    const LOCAL: Option<ProcessingLocation> = Some(ProcessingLocation::Local);

    #[test]
    fn disabled_skips_silently() {
        let mut s = settings();
        s.auto_polish.enabled = false;
        let d = run(&s, D, LOCAL, true, "hello");
        assert_eq!(d, skip(SkipReason::Disabled));
        assert_eq!(SkipReason::Disabled.notice(), None);
    }

    #[test]
    fn blank_text_skips_silently() {
        let s = settings();
        for t in ["", "   ", "\n\t"] {
            assert_eq!(run(&s, D, LOCAL, true, t), skip(SkipReason::EmptyText));
        }
        assert_eq!(SkipReason::EmptyText.notice(), None);
    }

    #[test]
    fn only_dictation_and_notes_are_polished() {
        let s = settings();
        for m in [CaptureMode::Caption, CaptureMode::Command] {
            assert_eq!(
                run(&s, m, LOCAL, true, "hi"),
                skip(SkipReason::UnsupportedMode)
            );
        }
        assert_eq!(SkipReason::UnsupportedMode.notice(), None);
        // Notes are polished too (developer decision 2026-12-04).
        assert!(matches!(
            run(&s, CaptureMode::Note, LOCAL, true, "hi"),
            PolishDecision::Run { .. }
        ));
    }

    #[test]
    fn missing_provider_skips_with_notice() {
        let s = settings();
        assert_eq!(run(&s, D, None, true, "hi"), skip(SkipReason::NoProvider));
        let mut s2 = settings();
        s2.auto_polish.provider_id = None;
        assert_eq!(run(&s2, D, LOCAL, true, "hi"), skip(SkipReason::NoProvider));
        assert!(SkipReason::NoProvider.notice().is_some());
    }

    #[test]
    fn ai_04_local_only_with_cloud_claude_skips_with_notice() {
        let mut s = settings();
        s.local_only = true;
        let d = run(&s, D, CLOUD, true, "raw text");
        assert_eq!(d, skip(SkipReason::LocalOnlyBlocksCloud));
        assert!(SkipReason::LocalOnlyBlocksCloud
            .notice()
            .is_some_and(|n| n.contains("Local-only")));
    }

    #[test]
    fn local_provider_runs_in_local_only() {
        let mut s = settings();
        s.local_only = true;
        s.auto_polish.provider_id = Some("ollama".to_string());
        assert_eq!(
            run(&s, D, LOCAL, false, "hi"),
            PolishDecision::Run {
                provider_id: "ollama".to_string()
            }
        );
    }

    #[test]
    fn cloud_requires_disclosure() {
        let s = settings();
        assert_eq!(
            run(&s, D, CLOUD, false, "hi"),
            skip(SkipReason::DisclosureRequired)
        );
        assert!(SkipReason::DisclosureRequired.notice().is_some());
        assert_eq!(
            run(&s, D, CLOUD, true, "hi"),
            PolishDecision::Run {
                provider_id: "claude".to_string()
            }
        );
    }

    #[test]
    fn precedence() {
        // Disabled beats everything.
        let mut s = settings();
        s.auto_polish.enabled = false;
        s.local_only = true;
        assert_eq!(
            run(&s, CaptureMode::Note, None, false, ""),
            skip(SkipReason::Disabled)
        );
        // Local-only beats disclosure.
        let mut s = settings();
        s.local_only = true;
        assert_eq!(
            run(&s, D, CLOUD, false, "hi"),
            skip(SkipReason::LocalOnlyBlocksCloud)
        );
        // Empty text beats missing provider.
        assert_eq!(
            run(&settings(), D, None, false, " "),
            skip(SkipReason::EmptyText)
        );
    }
}
