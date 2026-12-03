//! Benchmark measurements: real-time factor, latency fit and human text.
//! See docs/MODEL_STRATEGY.md section 5.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::hardware::RuntimeCapability;
use crate::recommend::BenchmarkResult;

/// One raw benchmark measurement for an installed artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BenchmarkRun {
    pub artifact_id: String,
    #[ts(type = "number")]
    pub audio_ms: u64,
    #[ts(type = "number")]
    pub load_ms: u64,
    #[ts(type = "number")]
    pub process_ms: u64,
    pub backend: RuntimeCapability,
}

impl BenchmarkRun {
    /// Real-time factor (processing / audio). `None` when there is no audio.
    pub fn rtf(&self) -> Option<f64> {
        if self.audio_ms == 0 {
            return None;
        }
        Some(self.process_ms as f64 / self.audio_ms as f64)
    }

    /// Maps to the result type consumed by the recommendation engine.
    pub fn to_result(&self) -> Option<BenchmarkResult> {
        self.rtf().map(|rtf| BenchmarkResult {
            artifact_id: self.artifact_id.clone(),
            rtf,
        })
    }
}

/// `clamp(1 - rtf / rtf_zero, 0, 1)`; invalid input scores 0.
pub fn latency_fit_from_rtf(rtf: f64, rtf_zero: f64) -> f64 {
    if !rtf.is_finite() || rtf < 0.0 || !rtf_zero.is_finite() || rtf_zero <= 0.0 {
        return 0.0;
    }
    (1.0 - rtf / rtf_zero).clamp(0.0, 1.0)
}

/// Human text such as "About 0.15× real time — a 10-second dictation takes about 1.5 s".
pub fn describe_rtf(rtf: f64) -> String {
    if !rtf.is_finite() || rtf < 0.0 {
        return "Speed unknown".to_string();
    }
    let factor = if rtf < 1.0 {
        format!("{rtf:.2}")
    } else {
        format!("{rtf:.1}")
    };
    let secs = rtf * 10.0;
    let secs_text = if secs < 10.0 {
        format!("{secs:.1}")
    } else {
        format!("{secs:.0}")
    };
    let mut text =
        format!("About {factor}× real time — a 10-second dictation takes about {secs_text} s");
    if rtf >= 1.0 {
        text.push_str(" (slower than real time)");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(audio_ms: u64, process_ms: u64) -> BenchmarkRun {
        BenchmarkRun {
            artifact_id: "whisper-small-en".into(),
            audio_ms,
            load_ms: 800,
            process_ms,
            backend: RuntimeCapability::Vulkan,
        }
    }

    #[test]
    fn rtf_normal() {
        let r = run(10_000, 1_500).rtf();
        assert!((r.unwrap() - 0.15).abs() < 1e-9);
    }

    #[test]
    fn rtf_zero_audio_is_none() {
        assert_eq!(run(0, 500).rtf(), None);
        assert!(run(0, 500).to_result().is_none());
    }

    #[test]
    fn latency_fit_boundaries() {
        assert_eq!(latency_fit_from_rtf(0.0, 0.5), 1.0);
        assert!((latency_fit_from_rtf(0.25, 0.5) - 0.5).abs() < 1e-9);
        assert!((latency_fit_from_rtf(0.1, 0.5) - 0.8).abs() < 1e-9);
        assert_eq!(latency_fit_from_rtf(0.5, 0.5), 0.0);
        assert_eq!(latency_fit_from_rtf(3.0, 0.5), 0.0);
        assert_eq!(latency_fit_from_rtf(f64::NAN, 0.5), 0.0);
        assert_eq!(latency_fit_from_rtf(f64::INFINITY, 0.5), 0.0);
        assert_eq!(latency_fit_from_rtf(-0.1, 0.5), 0.0);
    }

    #[test]
    fn describe_rtf_cases() {
        assert_eq!(
            describe_rtf(0.15),
            "About 0.15× real time — a 10-second dictation takes about 1.5 s"
        );
        assert_eq!(
            describe_rtf(0.05),
            "About 0.05× real time — a 10-second dictation takes about 0.5 s"
        );
        assert_eq!(
            describe_rtf(0.8),
            "About 0.80× real time — a 10-second dictation takes about 8.0 s"
        );
        assert_eq!(
            describe_rtf(1.0),
            "About 1.0× real time — a 10-second dictation takes about 10 s (slower than real time)"
        );
        assert_eq!(
            describe_rtf(2.5),
            "About 2.5× real time — a 10-second dictation takes about 25 s (slower than real time)"
        );
        assert_eq!(describe_rtf(f64::NAN), "Speed unknown");
        assert_eq!(describe_rtf(-1.0), "Speed unknown");
    }

    #[test]
    fn to_result_maps_fields() {
        let res = run(10_000, 2_000).to_result().unwrap();
        assert_eq!(res.artifact_id, "whisper-small-en");
        assert!((res.rtf - 0.2).abs() < 1e-9);
    }

    #[test]
    fn serde_camel_case_shape() {
        let v = serde_json::to_value(run(10_000, 1_500)).unwrap();
        assert_eq!(v["artifactId"], "whisper-small-en");
        assert_eq!(v["audioMs"], 10_000);
        assert_eq!(v["loadMs"], 800);
        assert_eq!(v["processMs"], 1_500);
        assert_eq!(v["backend"], "vulkan");
    }
}
