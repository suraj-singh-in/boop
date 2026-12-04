//! Hardware profile schema (MODEL_STRATEGY §3). Detection lives elsewhere;
//! this module only defines the data and the confidence rule.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A detected value that may be unknown. Unknown is never represented as 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "status", rename_all = "camelCase")]
#[ts(export)]
pub enum Fact<T> {
    Known { value: T, source: String },
    Unknown { reason: String },
}

impl<T> Fact<T> {
    pub fn known(value: T, source: impl Into<String>) -> Self {
        Fact::Known {
            value,
            source: source.into(),
        }
    }

    pub fn unknown(reason: impl Into<String>) -> Self {
        Fact::Unknown {
            reason: reason.into(),
        }
    }

    pub fn is_known(&self) -> bool {
        matches!(self, Fact::Known { .. })
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Fact::Known { value, .. } => Some(value),
            Fact::Unknown { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum OsFamily {
    Windows,
    Macos,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum CpuArch {
    #[serde(rename = "x86_64")]
    #[ts(rename = "x86_64")]
    X86_64,
    #[serde(rename = "aarch64")]
    #[ts(rename = "aarch64")]
    Aarch64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Apple,
    Other,
}

/// Inference backend a GPU/runtime can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum GpuBackend {
    Vulkan,
    Cuda,
    Metal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum RuntimeCapability {
    Cpu,
    Vulkan,
    Cuda,
    Metal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OsInfo {
    pub family: OsFamily,
    pub version: Fact<String>,
    pub arch: CpuArch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CpuInfo {
    pub brand: Fact<String>,
    pub logical_cores: Fact<u32>,
    pub physical_cores: Fact<u32>,
    /// e.g. `["avx2", "fma"]`
    pub features: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryInfo {
    #[ts(as = "Fact<f64>")]
    pub total_bytes: Fact<u64>,
    #[ts(as = "Fact<f64>")]
    pub available_bytes: Fact<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: GpuVendor,
    #[ts(as = "Fact<f64>")]
    pub dedicated_memory_bytes: Fact<u64>,
    pub integrated: bool,
    /// Backends this build can use on this GPU.
    pub backends: Vec<GpuBackend>,
}

/// One GPU the speech engine can run on (T-109). `index` is the engine's device index
/// (the value stored in `whisper.device`), not necessarily the Windows adapter order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GpuDevice {
    pub index: u32,
    pub name: String,
    #[ts(as = "Option<f64>")]
    pub vram_mb: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskInfo {
    pub model_root: String,
    #[ts(as = "Fact<f64>")]
    pub free_bytes: Fact<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HardwareProfile {
    /// ISO 8601 timestamp.
    pub scanned_at: String,
    pub os: OsInfo,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub gpus: Vec<GpuInfo>,
    pub disk: DiskInfo,
    pub runtime_capabilities: Vec<RuntimeCapability>,
    pub confidence: Confidence,
}

impl HardwareProfile {
    /// Computes confidence from the facts (the stored `confidence` field is
    /// - `Low` if total RAM is unknown, or any discrete GPU's dedicated memory is
    ///   unknown (integrated GPUs share RAM, so their VRAM is unknown by design).
    /// - `Low` if total RAM is unknown, or any GPU's dedicated memory is unknown.
    /// - else `Medium` if any other fact is unknown (OS version, CPU brand/cores,
    ///   available RAM, free disk).
    /// - else `High`.
    pub fn confidence(&self) -> Confidence {
        if !self.memory.total_bytes.is_known()
            || self
                .gpus
                .iter()
                .any(|g| !g.integrated && !g.dedicated_memory_bytes.is_known())
        {
            return Confidence::Low;
        }
        let all_known = self.os.version.is_known()
            && self.cpu.brand.is_known()
            && self.cpu.logical_cores.is_known()
            && self.cpu.physical_cores.is_known()
            && self.memory.available_bytes.is_known()
            && self.disk.free_bytes.is_known();
        if all_known {
            Confidence::High
        } else {
            Confidence::Medium
        }
    }

    /// Returns the profile with the stored `confidence` field recomputed.
    pub fn with_computed_confidence(mut self) -> Self {
        self.confidence = self.confidence();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURES: [(&str, &str, Confidence); 5] = [
        (
            "laptop_rtx3050_16gb",
            include_str!("../../../tests/fixtures/hardware/laptop_rtx3050_16gb.json"),
            Confidence::High,
        ),
        (
            "office_cpu_8gb",
            include_str!("../../../tests/fixtures/hardware/office_cpu_8gb.json"),
            Confidence::High,
        ),
        (
            "unknown_gpu",
            include_str!("../../../tests/fixtures/hardware/unknown_gpu.json"),
            Confidence::Low,
        ),
        (
            "apple_m2_16gb",
            include_str!("../../../tests/fixtures/hardware/apple_m2_16gb.json"),
            Confidence::High,
        ),
        (
            "low_disk",
            include_str!("../../../tests/fixtures/hardware/low_disk.json"),
            Confidence::High,
        ),
    ];

    fn load(json: &str) -> HardwareProfile {
        serde_json::from_str(json).expect("fixture parses")
    }

    #[test]
    fn fixtures_deserialize_and_match_expected_confidence() {
        for (name, json, expected) in FIXTURES {
            let p = load(json);
            assert_eq!(p.confidence(), expected, "{name}");
            assert_eq!(p.confidence, expected, "{name}: stored field");
        }
    }

    #[test]
    fn fixtures_round_trip() {
        for (name, json, _) in FIXTURES {
            let p = load(json);
            let again: HardwareProfile =
                serde_json::from_str(&serde_json::to_string(&p).expect("ser")).expect("de");
            assert_eq!(p, again, "{name}");
        }
    }

    #[test]
    fn json_shape_is_camel_case_and_tagged() {
        let p = load(FIXTURES[0].1);
        let v = serde_json::to_value(&p).expect("ser");
        assert!(v.get("scannedAt").is_some());
        assert!(v.get("runtimeCapabilities").is_some());
        assert_eq!(v["memory"]["totalBytes"]["status"], "known");
        assert!(v["memory"]["totalBytes"]["value"].is_number());
        assert!(v["cpu"]["logicalCores"].is_object());
        assert!(v["gpus"][0].get("dedicatedMemoryBytes").is_some());
        assert_eq!(v["os"]["arch"], "x86_64");
    }

    #[test]
    fn unknown_fact_serializes_as_unknown_without_value() {
        let f: Fact<u64> = Fact::unknown("no driver");
        let v = serde_json::to_value(&f).expect("ser");
        assert_eq!(v["status"], "unknown");
        assert_eq!(v["reason"], "no driver");
        assert!(v.get("value").is_none());
        assert_eq!(f.value(), None);
        let back: Fact<u64> = serde_json::from_value(v).expect("de");
        assert_eq!(back, f);
    }

    #[test]
    fn integrated_gpu_without_vram_keeps_confidence() {
        // Ryzen laptop: Radeon iGPU (VRAM unknown by design) + RTX 3050 (4 GB known).
        let mut p = load(FIXTURES[0].1); // laptop_rtx3050_16gb (high)
        p.gpus.push(GpuInfo {
            name: "AMD Radeon(TM) Graphics".into(),
            vendor: GpuVendor::Amd,
            dedicated_memory_bytes: Fact::unknown("integrated GPU: shares system memory"),
            integrated: true,
            backends: vec![],
        });
        assert_eq!(p.confidence(), Confidence::High);
    }

    #[test]
    fn unknown_total_ram_is_low() {
        let mut p = load(FIXTURES[0].1);
        p.memory.total_bytes = Fact::unknown("query failed");
        assert_eq!(p.confidence(), Confidence::Low);
    }

    #[test]
    fn unknown_minor_fact_is_medium() {
        let mut p = load(FIXTURES[0].1);
        p.cpu.brand = Fact::unknown("not reported");
        assert_eq!(p.confidence(), Confidence::Medium);
        p.memory.available_bytes = Fact::unknown("n/a");
        assert_eq!(p.confidence(), Confidence::Medium);
    }

    #[test]
    fn no_gpu_with_known_ram_is_high() {
        let p = load(FIXTURES[1].1);
        assert!(p.gpus.is_empty());
        assert_eq!(p.confidence(), Confidence::High);
    }

    #[test]
    fn with_computed_confidence_updates_field() {
        let mut p = load(FIXTURES[0].1);
        p.gpus[0].dedicated_memory_bytes = Fact::unknown("x");
        assert_eq!(p.with_computed_confidence().confidence, Confidence::Low);
    }
}
