//! Model recommendatassert!(en.assert!(en.infeasible.iter().all(|i| i.artifact_id != SWIFT));nfeasible.iter().all(|i| i.artifact_id != SWIFT), "not listed as ruled out");on (MODEL_STRATEGY §5): a pure function from a hardware
//! profile, a catalogue and a user request to a ranked, explained result.
//!
//! Interpretations of places where the doc is open (kept simple on purpose):
//! - `latency_fit` is the (backend-adjusted) `speed_prior` divided by
//!   `RecommendationPolicy::latency_saturation` and clamped to 0..1, so any
//!   model that is "fast enough" scores 1 and speed stops dominating quality.
//! - `language_fit` is 1.0 for a direct match, `multilingual_english_fit` for a
//!   multilingual model when English is required.
//! - `preference_fit`: speed = `speed_prior`; quality = `quality_prior`;
//!   balanced = their mean; battery = `speed_prior`, reduced when a GPU is used.
//! - Backend: the first usable GPU backend of Metal, Vulkan, Cuda (Vulkan is the
//!   MVP default, CUDA is a later build). A GPU is used only when its dedicated
//!   memory is known and `size_bytes * vram_factor` fits; integrated GPUs with
//!   unknown memory silently mean "CPU".
//! - Unknown RAM/GPU memory/disk never become numbers: they add warnings, lower
//!   confidence (via `HardwareProfile::confidence`) and `resource_headroom` is 0
//!   when there is no budget to compare against.
//! - `min_ram_bytes` is catalogue data not used by §5, so it is ignored here.
//! - Alternatives are distinct models: Faster, More accurate and Smaller each
//!   pick the best-scoring remaining candidate that satisfies the criterion
//!   (faster = higher adjusted speed, more accurate = higher `quality_prior`,
//!   smaller = at most `smaller_size_fraction` of the top model's bytes). The language variant may repeat one of them.
//! - Resource class: `est_working_memory_bytes` thresholds from the policy,
//!   bumped one step for quality-tier models running on CPU.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::catalogue::{Artifact, Catalogue, Tier, SHERPA_RUNTIME};
use crate::hardware::{
    Confidence, GpuBackend, GpuInfo, HardwareProfile, OsFamily, RuntimeCapability,
};

const GIB: f64 = 1_073_741_824.0;
const MIB: f64 = 1_048_576.0;

pub const ONLINE_SUGGESTION_TEXT: &str =
    "Your computer may be slow with local models. You can use an online provider instead.";

/// Weights and thresholds. Versioned so a saved recommendation can be explained.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecommendationPolicy {
    pub version: u32,
    pub weight_language: f64,
    pub weight_latency: f64,
    pub weight_quality: f64,
    pub weight_headroom: f64,
    pub weight_preference: f64,
    /// Disk needed = `size * disk_margin_factor + disk_reserve_bytes`.
    pub disk_margin_factor: f64,
    pub disk_reserve_bytes: u64,
    /// `budget = min(available * this, total * budget_total_fraction)`.
    pub budget_available_fraction: f64,
    pub budget_total_fraction: f64,
    /// `est_working_memory > total * this` is infeasible.
    pub infeasible_total_fraction: f64,
    /// GPU use needs `size_bytes * vram_factor <= dedicated memory`.
    pub vram_factor: f64,
    /// Adjusted speed at or above this counts as latency_fit 1.0.
    pub latency_saturation: f64,
    /// Speed multiplier for quality-tier models on CPU.
    pub cpu_quality_penalty: f64,
    /// Measured RTF at which latency_fit reaches 0.
    pub benchmark_rtf_zero: f64,
    /// No feasible model with latency_fit at least this => suggest online.
    pub online_latency_threshold: f64,
    pub multilingual_english_fit: f64,
    pub battery_gpu_factor: f64,
    /// "Smaller" alternative must be at most this fraction of the top model's size.
    pub smaller_size_fraction: f64,
    /// Resource class: <= low_max is Low, <= moderate_max is Moderate, else High.
    pub class_low_max_bytes: u64,
    pub class_moderate_max_bytes: u64,
    /// Added to the score of the CPU-only engine (Parakeet) on computers without a
    /// usable GPU, where it beats Whisper base/small on speed and accuracy (ADR-019).
    pub cpu_engine_bonus: f64,
}

impl Default for RecommendationPolicy {
    fn default() -> Self {
        Self {
            version: 1,
            weight_language: 0.30,
            weight_latency: 0.25,
            weight_quality: 0.20,
            weight_headroom: 0.15,
            weight_preference: 0.10,
            disk_margin_factor: 1.1,
            disk_reserve_bytes: 200_000_000,
            budget_available_fraction: 0.6,
            budget_total_fraction: 0.4,
            infeasible_total_fraction: 0.6,
            vram_factor: 1.5,
            latency_saturation: 0.5,
            cpu_quality_penalty: 0.5,
            benchmark_rtf_zero: 0.5,
            online_latency_threshold: 0.4,
            multilingual_english_fit: 0.95,
            battery_gpu_factor: 0.8,
            smaller_size_fraction: 0.5,
            class_low_max_bytes: 500_000_000,
            class_moderate_max_bytes: 1_500_000_000,
            cpu_engine_bonus: 0.05,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Preference {
    Speed,
    #[default]
    Balanced,
    Quality,
    Battery,
}

/// What the user asked for. `required_language: None` means English.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecommendationRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub required_language: Option<String>,
    #[serde(default)]
    pub preference: Preference,
}

/// A measured real-time factor for an installed artifact (processing / audio).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BenchmarkResult {
    pub artifact_id: String,
    pub rtf: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ResourceClass {
    Low,
    Moderate,
    High,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelRecommendation {
    pub artifact_id: String,
    pub display_name: String,
    pub tier: Tier,
    pub estimated_resource_class: ResourceClass,
    #[ts(type = "number")]
    pub size_bytes: u64,
    #[ts(type = "number")]
    pub required_disk_bytes: u64,
    pub backend: RuntimeCapability,
    pub confidence: Confidence,
    /// Internal ranking value only; never present it as an accuracy percentage.
    pub score: f64,
    pub latency_fit: f64,
    pub reasons: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InfeasibleModel {
    pub artifact_id: String,
    pub display_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Recommendation {
    pub policy_version: u32,
    pub confidence: Confidence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recommended: Option<ModelRecommendation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub faster: Option<ModelRecommendation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub more_accurate: Option<ModelRecommendation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub smaller: Option<ModelRecommendation>,
    /// Best candidate of the other language class (English-only vs multilingual).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub language_variant: Option<ModelRecommendation>,
    pub suggest_online: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub online_message: Option<String>,
    /// Profile-level unknowns that limit the advice.
    pub hardware_warnings: Vec<String>,
    pub infeasible: Vec<InfeasibleModel>,
}

struct Candidate {
    rec: ModelRecommendation,
    speed_adj: f64,
    quality_prior: f64,
    multilingual: bool,
}

struct GpuPick<'a> {
    gpu: &'a GpuInfo,
    vram: u64,
    backend: RuntimeCapability,
}

/// Disk and download sizes: decimal units (1 GB = 10^9 B), like `formatBytes` in the
/// UI and the model sizes shown next to each model.
fn fmt_disk_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else {
        format!("{} MB", (b / 1e6).round() as u64)
    }
}

/// Memory (RAM/VRAM): binary units, labelled GB the way memory is sold ("16 GB").
fn fmt_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= GIB {
        let v = (b / GIB * 10.0).round() / 10.0;
        if (v - v.round()).abs() < f64::EPSILON {
            format!("{} GB", v.round() as u64)
        } else {
            format!("{v:.1} GB")
        }
    } else {
        format!("{} MB", (b / MIB).round() as u64)
    }
}

fn round4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}

fn platform_id(profile: &HardwareProfile) -> String {
    let os = match profile.os.family {
        OsFamily::Windows => "windows",
        OsFamily::Macos => "macos",
        OsFamily::Linux => "linux",
    };
    let arch = match profile.os.arch {
        crate::hardware::CpuArch::X86_64 => "x86_64",
        crate::hardware::CpuArch::Aarch64 => "aarch64",
    };
    format!("{os}-{arch}")
}

fn gpu_backend_capability(b: GpuBackend) -> RuntimeCapability {
    match b {
        GpuBackend::Vulkan => RuntimeCapability::Vulkan,
        GpuBackend::Cuda => RuntimeCapability::Cuda,
        GpuBackend::Metal => RuntimeCapability::Metal,
    }
}

/// First usable backend of the GPU in preference order Metal, Vulkan, Cuda.
fn usable_backend(gpu: &GpuInfo, profile: &HardwareProfile) -> Option<RuntimeCapability> {
    [GpuBackend::Metal, GpuBackend::Vulkan, GpuBackend::Cuda]
        .into_iter()
        .filter(|b| gpu.backends.contains(b))
        .map(gpu_backend_capability)
        .find(|c| profile.runtime_capabilities.contains(c))
}

fn is_english(request: &RecommendationRequest) -> bool {
    match request.required_language.as_deref() {
        None => true,
        Some(l) => {
            let l = l.trim().to_ascii_lowercase();
            l.is_empty() || l == "en" || l.starts_with("en-")
        }
    }
}

/// True when the model supports neither English nor every language, and not the
/// requested one either.
fn is_other_language_only(art: &Artifact, request: &RecommendationRequest) -> bool {
    let wanted = if is_english(request) {
        "en".to_string()
    } else {
        request
            .required_language
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
    };
    !art.languages
        .iter()
        .any(|l| l == "en" || l == "multilingual" || *l == wanted)
}

fn resource_class(
    art: &Artifact,
    backend: RuntimeCapability,
    p: &RecommendationPolicy,
) -> ResourceClass {
    let base = if art.est_working_memory_bytes <= p.class_low_max_bytes {
        ResourceClass::Low
    } else if art.est_working_memory_bytes <= p.class_moderate_max_bytes {
        ResourceClass::Moderate
    } else {
        ResourceClass::High
    };
    if backend == RuntimeCapability::Cpu && art.tier == Tier::Quality {
        match base {
            ResourceClass::Low => ResourceClass::Moderate,
            _ => ResourceClass::High,
        }
    } else {
        base
    }
}

/// Memory budget for model working memory, if any RAM figure is known.
fn ram_budget(profile: &HardwareProfile, p: &RecommendationPolicy) -> Option<f64> {
    let total = profile
        .memory
        .total_bytes
        .value()
        .map(|v| *v as f64 * p.budget_total_fraction);
    let avail = profile
        .memory
        .available_bytes
        .value()
        .map(|v| *v as f64 * p.budget_available_fraction);
    match (total, avail) {
        (Some(t), Some(a)) => Some(t.min(a)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

fn hardware_warnings(profile: &HardwareProfile) -> Vec<String> {
    let mut w = Vec::new();
    if !profile.memory.total_bytes.is_known() {
        w.push(
            "Total memory (RAM) could not be detected — memory fit is not verified.".to_string(),
        );
    } else if !profile.memory.available_bytes.is_known() {
        w.push(
            "Available memory could not be detected — estimate uses total RAM only.".to_string(),
        );
    }
    for g in &profile.gpus {
        if !g.integrated && !g.dedicated_memory_bytes.is_known() {
            w.push(format!(
                "GPU memory for {} could not be detected — estimate assumes CPU.",
                g.name
            ));
        }
    }
    if !profile.disk.free_bytes.is_known() {
        w.push("Free disk space could not be detected.".to_string());
    }
    w
}

#[allow(clippy::too_many_arguments)] // one internal call site; a context struct would only add noise
fn evaluate(
    art: &Artifact,
    profile: &HardwareProfile,
    request: &RecommendationRequest,
    benchmarks: &[BenchmarkResult],
    policy: &RecommendationPolicy,
    gpu: Option<&GpuPick>,
    unknown_vram_gpu: bool,
    budget: Option<f64>,
) -> Result<Candidate, InfeasibleModel> {
    let infeasible = |reason: String| InfeasibleModel {
        artifact_id: art.id.clone(),
        display_name: art.display_name.clone(),
        reason,
    };
    let mut reasons = Vec::new();
    let mut warnings = Vec::new();

    // Platform
    let platform = platform_id(profile);
    if !art.supported_platforms.contains(&platform) {
        return Err(infeasible(format!("Not available for {platform}.")));
    }

    // Language
    let multilingual = art.languages.iter().any(|l| l == "multilingual");
    let language_fit = if is_english(request) {
        if art.languages.iter().any(|l| l == "en") {
            1.0
        } else if multilingual {
            policy.multilingual_english_fit
        } else {
            return Err(infeasible("Does not support English.".to_string()));
        }
    } else {
        let lang = request
            .required_language
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if multilingual || art.languages.contains(&lang) {
            1.0
        } else if art.languages.len() > 1 {
            return Err(infeasible(format!("It does not support '{lang}'.")));
        } else {
            return Err(infeasible(format!(
                "English-only model; it cannot transcribe '{lang}'."
            )));
        }
    };
    if multilingual {
        reasons.push("Supports English and 98 other languages".to_string());
    } else if art.languages.len() > 1 {
        reasons.push(format!(
            "Supports English and {} other languages",
            art.languages.len() - 1
        ));
    } else {
        reasons.push("Optimised for English".to_string());
    }

    // Disk
    let size_bytes = art.total_size_bytes();
    let required_disk =
        (size_bytes as f64 * policy.disk_margin_factor) as u64 + policy.disk_reserve_bytes;
    match profile.disk.free_bytes.value() {
        Some(free) if *free < required_disk => {
            return Err(infeasible(format!(
                "Needs about {} of free disk space; only {} is free.",
                fmt_disk_bytes(required_disk),
                fmt_disk_bytes(*free)
            )));
        }
        Some(_) => {}
        None => warnings.push("Free disk space could not be detected.".to_string()),
    }

    // RAM
    let est = art.est_working_memory_bytes as f64;
    match profile.memory.total_bytes.value() {
        Some(total) => {
            if est > *total as f64 * policy.infeasible_total_fraction {
                return Err(infeasible(format!(
                    "Needs about {} of working memory; this computer has {} of RAM.",
                    fmt_bytes(art.est_working_memory_bytes),
                    fmt_bytes(*total)
                )));
            }
            match budget {
                Some(b) if est > b => warnings.push(format!(
                    "Needs about {} of memory, more than the roughly {} that can be used comfortably.",
                    fmt_bytes(art.est_working_memory_bytes),
                    fmt_bytes(b as u64)
                )),
                _ => reasons.push(format!("Fits comfortably in your {} of RAM", fmt_bytes(*total))),
            }
        }
        None => {
            warnings.push("RAM could not be detected — memory fit is not verified.".to_string())
        }
    }

    // GPU / backend
    let mut backend = RuntimeCapability::Cpu;
    match gpu {
        Some(pick) => {
            if art.size_bytes as f64 * policy.vram_factor <= pick.vram as f64 {
                backend = pick.backend;
                reasons.push(format!(
                    "Your {} ({}) can run it with {}",
                    pick.gpu.name,
                    fmt_bytes(pick.vram),
                    backend_name(pick.backend)
                ));
            } else {
                warnings.push(format!(
                    "Needs about {} of GPU memory but {} has {} — it will run on CPU.",
                    fmt_bytes((art.size_bytes as f64 * policy.vram_factor) as u64),
                    pick.gpu.name,
                    fmt_bytes(pick.vram)
                ));
            }
        }
        None if unknown_vram_gpu => {
            warnings.push("GPU memory could not be detected — estimate assumes CPU.".to_string());
        }
        None => {}
    }
    if art.gpu_recommended && backend == RuntimeCapability::Cpu {
        warnings.push("Will run on CPU and may be slow.".to_string());
    }

    // Latency
    let speed_adj = if backend == RuntimeCapability::Cpu && art.tier == Tier::Quality {
        art.speed_prior * policy.cpu_quality_penalty
    } else {
        art.speed_prior
    };
    let bench = benchmarks.iter().find(|b| b.artifact_id == art.id);
    let latency_fit = match bench {
        Some(b) => {
            reasons.push(format!(
                "Measured about {:.2}x real time on this computer",
                b.rtf
            ));
            crate::benchmark::latency_fit_from_rtf(b.rtf, policy.benchmark_rtf_zero)
        }
        None => (speed_adj / policy.latency_saturation).clamp(0.0, 1.0),
    };

    // Headroom
    let headroom = match budget {
        Some(b) if b > 0.0 => (1.0 - est / b).clamp(0.0, 1.0),
        _ => 0.0,
    };

    // Preference
    let preference_fit = match request.preference {
        Preference::Speed => art.speed_prior,
        Preference::Quality => art.quality_prior,
        Preference::Balanced => (art.speed_prior + art.quality_prior) / 2.0,
        Preference::Battery => {
            if backend == RuntimeCapability::Cpu {
                art.speed_prior
            } else {
                art.speed_prior * policy.battery_gpu_factor
            }
        }
    }
    .clamp(0.0, 1.0);

    // The CPU-only engine is only offered where it is the better choice (no usable GPU).
    let engine_bonus = if art.runtime_id == SHERPA_RUNTIME {
        reasons.push(
            "Runs on your processor, faster and more accurate than Whisper base or small"
                .to_string(),
        );
        policy.cpu_engine_bonus
    } else {
        0.0
    };
    let score = engine_bonus
        + policy.weight_language * language_fit
        + policy.weight_latency * latency_fit
        + policy.weight_quality * art.quality_prior
        + policy.weight_headroom * headroom
        + policy.weight_preference * preference_fit;

    Ok(Candidate {
        rec: ModelRecommendation {
            artifact_id: art.id.clone(),
            display_name: art.display_name.clone(),
            tier: art.tier,
            estimated_resource_class: resource_class(art, backend, policy),
            size_bytes,
            required_disk_bytes: required_disk,
            backend,
            confidence: profile.confidence(),
            score: round4(score),
            latency_fit: round4(latency_fit),
            reasons,
            warnings,
        },
        speed_adj,
        quality_prior: art.quality_prior,
        multilingual,
    })
}

fn backend_name(b: RuntimeCapability) -> &'static str {
    match b {
        RuntimeCapability::Cpu => "CPU",
        RuntimeCapability::Vulkan => "Vulkan",
        RuntimeCapability::Cuda => "CUDA",
        RuntimeCapability::Metal => "Metal",
    }
}

/// Best candidate (highest score, then id) matching `pred` and not in `used`.
fn best<'a>(
    cands: &'a [Candidate],
    used: &[&str],
    pred: impl Fn(&Candidate) -> bool,
) -> Option<&'a Candidate> {
    cands
        .iter()
        .filter(|c| !used.contains(&c.rec.artifact_id.as_str()) && pred(c))
        .min_by(|a, b| {
            b.rec
                .score
                .total_cmp(&a.rec.score)
                .then_with(|| a.rec.artifact_id.cmp(&b.rec.artifact_id))
        })
}

/// Pure recommendation (MODEL_STRATEGY §5, stages A–C).
pub fn recommend(
    profile: &HardwareProfile,
    catalogue: &Catalogue,
    request: &RecommendationRequest,
    benchmarks: &[BenchmarkResult],
    policy: &RecommendationPolicy,
) -> Recommendation {
    let budget = ram_budget(profile, policy);

    // Largest usable GPU with known memory; remember discrete GPUs with unknown memory.
    let usable: Vec<(&GpuInfo, RuntimeCapability)> = profile
        .gpus
        .iter()
        .filter_map(|g| usable_backend(g, profile).map(|b| (g, b)))
        .collect();
    let gpu_pick = usable
        .iter()
        .filter_map(|(g, b)| {
            g.dedicated_memory_bytes.value().map(|v| GpuPick {
                gpu: g,
                vram: *v,
                backend: *b,
            })
        })
        .max_by_key(|p| p.vram);
    let unknown_vram_gpu = usable
        .iter()
        .any(|(g, _)| !g.integrated && !g.dedicated_memory_bytes.is_known());

    let mut cands = Vec::new();
    let mut infeasible = Vec::new();
    for art in &catalogue.artifacts {
        // With a usable GPU, Whisper on the GPU is the better choice: the CPU-only engine
        // is not suggested (it stays available in the Models list).
        if art.runtime_id == SHERPA_RUNTIME && gpu_pick.is_some() {
            continue;
        }
        // A model made for one other language (Hinglish) is not an option to rule out here:
        // it is simply not part of the question, so it is not listed as infeasible either.
        if is_other_language_only(art, request) {
            continue;
        }
        match evaluate(
            art,
            profile,
            request,
            benchmarks,
            policy,
            gpu_pick.as_ref(),
            unknown_vram_gpu,
            budget,
        ) {
            Ok(c) => cands.push(c),
            Err(i) => infeasible.push(i),
        }
    }

    let top = best(&cands, &[], |_| true);
    let mut used: Vec<&str> = Vec::new();
    let mut faster = None;
    let mut more_accurate = None;
    let mut smaller = None;
    let mut language_variant = None;
    if let Some(top) = top {
        used.push(&top.rec.artifact_id);
        if let Some(c) = best(&cands, &used, |c| c.speed_adj > top.speed_adj) {
            used.push(&c.rec.artifact_id);
            faster = Some(c.rec.clone());
        }
        if let Some(c) = best(&cands, &used, |c| c.quality_prior > top.quality_prior) {
            used.push(&c.rec.artifact_id);
            more_accurate = Some(c.rec.clone());
        }
        if let Some(c) = best(&cands, &used, |c| {
            (c.rec.size_bytes as f64) <= top.rec.size_bytes as f64 * policy.smaller_size_fraction
        }) {
            used.push(&c.rec.artifact_id);
            smaller = Some(c.rec.clone());
        }
        language_variant = best(&cands, &[top.rec.artifact_id.as_str()], |c| {
            c.multilingual != top.multilingual
        })
        .map(|c| c.rec.clone());
    }

    let suggest_online = !cands
        .iter()
        .any(|c| c.rec.latency_fit >= policy.online_latency_threshold);

    Recommendation {
        policy_version: policy.version,
        confidence: profile.confidence(),
        recommended: top.map(|c| c.rec.clone()),
        faster,
        more_accurate,
        smaller,
        language_variant,
        suggest_online,
        online_message: suggest_online.then(|| ONLINE_SUGGESTION_TEXT.to_string()),
        hardware_warnings: hardware_warnings(profile),
        infeasible,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::parse_catalogue;
    use crate::hardware::{CpuArch, Fact};

    const CATALOGUE: &str = include_str!("../../../model-catalogue/catalogue.v1.json");

    fn catalogue() -> Catalogue {
        parse_catalogue(CATALOGUE).expect("catalogue parses")
    }

    fn profile(json: &str) -> HardwareProfile {
        serde_json::from_str(json).expect("fixture parses")
    }

    fn laptop() -> HardwareProfile {
        profile(include_str!(
            "../../../tests/fixtures/hardware/laptop_rtx3050_16gb.json"
        ))
    }

    fn run(p: &HardwareProfile) -> Recommendation {
        recommend(
            p,
            &catalogue(),
            &RecommendationRequest::default(),
            &[],
            &RecommendationPolicy::default(),
        )
    }

    fn id(m: &Option<ModelRecommendation>) -> Option<&str> {
        m.as_ref().map(|m| m.artifact_id.as_str())
    }

    #[test]
    fn rec01_snapshot_laptop_rtx3050() {
        insta::assert_json_snapshot!("laptop_rtx3050_16gb", run(&laptop()));
    }

    #[test]
    fn rec01_snapshot_office_cpu_8gb() {
        let p = profile(include_str!(
            "../../../tests/fixtures/hardware/office_cpu_8gb.json"
        ));
        insta::assert_json_snapshot!("office_cpu_8gb", run(&p));
    }

    #[test]
    fn rec01_snapshot_unknown_gpu() {
        let p = profile(include_str!(
            "../../../tests/fixtures/hardware/unknown_gpu.json"
        ));
        insta::assert_json_snapshot!("unknown_gpu", run(&p));
    }

    #[test]
    fn rec01_snapshot_apple_m2() {
        let p = profile(include_str!(
            "../../../tests/fixtures/hardware/apple_m2_16gb.json"
        ));
        insta::assert_json_snapshot!("apple_m2_16gb", run(&p));
    }

    #[test]
    fn rec01_snapshot_low_disk() {
        let p = profile(include_str!(
            "../../../tests/fixtures/hardware/low_disk.json"
        ));
        insta::assert_json_snapshot!("low_disk", run(&p));
    }

    #[test]
    fn policy_weights_sum_to_one() {
        let p = RecommendationPolicy::default();
        let sum = p.weight_language
            + p.weight_latency
            + p.weight_quality
            + p.weight_headroom
            + p.weight_preference;
        assert!((sum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn worked_example_developer_laptop() {
        let rec = run(&laptop());
        let top = rec.recommended.as_ref().expect("recommended");
        assert_eq!(top.artifact_id, "whisper-large-v3-turbo-q5_0");
        assert_eq!(top.backend, RuntimeCapability::Vulkan);
        assert_eq!(id(&rec.faster), Some("whisper-small-en"));
        assert_eq!(id(&rec.more_accurate), Some("whisper-large-v3-turbo"));
        assert_eq!(id(&rec.smaller), Some("whisper-base-en"));
        assert_eq!(id(&rec.language_variant), Some("whisper-small-en"));
        assert!(!rec.suggest_online);
        assert!(top
            .reasons
            .iter()
            .any(|r| r.contains("RTX 3050") && r.contains("Vulkan")));
        assert!(top.reasons.iter().any(|r| r.contains("16 GB of RAM")));

        // Numeric check: 0.30*0.95 + 0.25*1 + 0.20*0.85 + 0.15*headroom + 0.10*0.70.
        let budget = (9_663_676_416.0_f64 * 0.6).min(17_179_869_184.0 * 0.4);
        let headroom = 1.0 - 1_200_000_000.0 / budget;
        let expected = 0.30 * 0.95 + 0.25 + 0.20 * 0.85 + 0.15 * headroom + 0.10 * 0.70;
        assert!(
            (top.score - expected).abs() < 1e-4,
            "{} vs {}",
            top.score,
            expected
        );
    }

    #[test]
    fn rec02_unknown_ram_and_gpu_memory() {
        let mut p = laptop();
        p.memory.total_bytes = Fact::unknown("not reported");
        p.memory.available_bytes = Fact::unknown("not reported");
        p.gpus[0].dedicated_memory_bytes = Fact::unknown("not reported");
        let p = p.with_computed_confidence();
        let rec = run(&p);
        assert_eq!(rec.confidence, Confidence::Low);
        assert!(!rec.hardware_warnings.is_empty());
        let top = rec
            .recommended
            .as_ref()
            .expect("still recommends something");
        assert_eq!(top.confidence, Confidence::Low);
        assert_eq!(top.backend, RuntimeCapability::Cpu, "no invented VRAM");
        assert!(top
            .warnings
            .iter()
            .any(|w| w.contains("RAM could not be detected")));
        assert!(top
            .warnings
            .iter()
            .any(|w| w.contains("GPU memory could not be detected")));
        // No memory-fit claim and no invented headroom.
        assert!(!top.reasons.iter().any(|r| r.contains("Fits comfortably")));
    }

    #[test]
    fn unknown_disk_is_warning_not_infeasible() {
        let mut p = laptop();
        p.disk.free_bytes = Fact::unknown("no access");
        let rec = run(&p);
        assert!(rec.infeasible.is_empty());
        assert!(rec
            .recommended
            .as_ref()
            .is_some_and(|r| r.warnings.iter().any(|w| w.contains("disk"))));
    }

    #[test]
    fn insufficient_disk_is_infeasible_with_reason() {
        let p = profile(include_str!(
            "../../../tests/fixtures/hardware/low_disk.json"
        ));
        let rec = run(&p);
        let turbo = rec
            .infeasible
            .iter()
            .find(|i| i.artifact_id == "whisper-large-v3-turbo")
            .expect("turbo infeasible");
        assert!(turbo.reason.contains("free disk space"), "{}", turbo.reason);
        assert!(rec.recommended.is_some());
    }

    #[test]
    fn insufficient_ram_is_infeasible_with_reason() {
        let mut p = laptop();
        p.memory.total_bytes = Fact::known(2_000_000_000, "test");
        p.memory.available_bytes = Fact::known(1_500_000_000, "test");
        let rec = run(&p);
        // 0.6 * 2 GB = 1.2 GB: working sets above that are out.
        let turbo = rec
            .infeasible
            .iter()
            .find(|i| i.artifact_id == "whisper-large-v3-turbo")
            .expect("turbo infeasible");
        assert!(turbo.reason.contains("working memory"), "{}", turbo.reason);
        assert!(rec
            .infeasible
            .iter()
            .all(|i| i.artifact_id != "whisper-small-en"));
        let small = rec
            .recommended
            .as_ref()
            .filter(|r| r.artifact_id == "whisper-small-en");
        if let Some(s) = small {
            assert!(s.warnings.iter().any(|w| w.contains("Needs about")));
        }
    }

    #[test]
    fn non_english_makes_en_models_infeasible() {
        let rec = recommend(
            &laptop(),
            &catalogue(),
            &RecommendationRequest {
                required_language: Some("de".to_string()),
                preference: Preference::Balanced,
            },
            &[],
            &RecommendationPolicy::default(),
        );
        let top = rec.recommended.as_ref().expect("recommended");
        assert!(top.reasons.iter().any(|r| r.contains("98 other languages")));
        assert_eq!(rec.infeasible.len(), 3);
        assert!(rec
            .infeasible
            .iter()
            .all(|i| i.artifact_id.ends_with("-en")));
        assert!(rec.language_variant.is_none());
    }

    #[test]
    fn platform_mismatch_everything_infeasible_suggests_online() {
        let mut p = laptop();
        p.os.arch = CpuArch::Aarch64; // windows-aarch64 is not in the catalogue
        let rec = run(&p);
        assert!(rec.recommended.is_none());
        assert_eq!(rec.infeasible.len(), 8);
        assert!(rec.suggest_online);
        assert_eq!(rec.online_message.as_deref(), Some(ONLINE_SUGGESTION_TEXT));
    }

    #[test]
    fn benchmark_rtf_replaces_latency_fit() {
        let policy = RecommendationPolicy::default();
        let bench: Vec<BenchmarkResult> = catalogue()
            .artifacts
            .iter()
            .map(|a| BenchmarkResult {
                artifact_id: a.id.clone(),
                rtf: if a.id == "whisper-small-en" { 0.1 } else { 0.4 },
            })
            .collect();
        let rec = recommend(
            &laptop(),
            &catalogue(),
            &RecommendationRequest::default(),
            &bench,
            &policy,
        );
        let top = rec.recommended.as_ref().expect("recommended");
        assert_eq!(
            top.artifact_id, "whisper-small-en",
            "slow measured RTF demotes q5_0"
        );
        assert!((top.latency_fit - 0.8).abs() < 1e-9);
        assert!(top.reasons.iter().any(|r| r.contains("0.10x real time")));
    }

    #[test]
    fn slow_measured_everything_suggests_online() {
        let bench: Vec<BenchmarkResult> = catalogue()
            .artifacts
            .iter()
            .map(|a| BenchmarkResult {
                artifact_id: a.id.clone(),
                rtf: 0.45,
            })
            .collect();
        let rec = recommend(
            &laptop(),
            &catalogue(),
            &RecommendationRequest::default(),
            &bench,
            &RecommendationPolicy::default(),
        );
        assert!(rec.suggest_online);
        assert!(rec.recommended.is_some(), "best local option is still kept");
    }

    fn cpu_machine() -> HardwareProfile {
        profile(include_str!(
            "../../../tests/fixtures/hardware/office_cpu_8gb.json"
        ))
    }

    fn ask(p: &HardwareProfile, lang: &str) -> Recommendation {
        recommend(
            p,
            &catalogue(),
            &RecommendationRequest {
                required_language: Some(lang.into()),
                preference: Preference::Balanced,
            },
            &[],
            &RecommendationPolicy::default(),
        )
    }

    const PARAKEET: &str = "parakeet-tdt-0.6b-v3-int8";

    #[test]
    fn without_a_gpu_parakeet_beats_whisper_base_and_small() {
        let top = run(&cpu_machine()).recommended.expect("recommended");
        assert_eq!(top.artifact_id, PARAKEET);
        assert_eq!(top.backend, RuntimeCapability::Cpu);
        assert!(top
            .reasons
            .iter()
            .any(|r| r.contains("Runs on your processor")));
        let german = ask(&cpu_machine(), "de");
        assert_eq!(id(&german.recommended), Some(PARAKEET));
    }

    #[test]
    fn parakeet_is_never_recommended_for_hindi() {
        let rec = ask(&cpu_machine(), "hi");
        assert_ne!(id(&rec.recommended), Some(PARAKEET));
        let why = rec
            .infeasible
            .iter()
            .find(|i| i.artifact_id == PARAKEET)
            .expect("parakeet is ruled out");
        assert!(why.reason.contains("'hi'"), "{}", why.reason);
    }

    const SWIFT: &str = "whisper-hinglish-swift";

    #[test]
    fn the_hinglish_model_is_never_recommended_for_english_or_hindi() {
        for p in [cpu_machine(), laptop()] {
            for lang in ["en", "hi", "de"] {
                let rec = ask(&p, lang);
                let all = [&rec.recommended, &rec.faster, &rec.more_accurate]
                    .into_iter()
                    .chain([&rec.smaller, &rec.language_variant]);
                for m in all {
                    assert_ne!(id(m), Some(SWIFT), "{lang}");
                }
            }
            assert_ne!(id(&run(&p).recommended), Some(SWIFT));
        }
    }

    #[test]
    fn the_hinglish_model_is_feasible_for_hinglish_only() {
        let rec = ask(&cpu_machine(), "hinglish");
        let all = [&rec.recommended, &rec.faster, &rec.more_accurate]
            .into_iter()
            .chain([&rec.smaller, &rec.language_variant]);
        assert!(all.into_iter().any(|m| id(m) == Some(SWIFT)), "{rec:?}");
        let en = ask(&cpu_machine(), "en");
        assert!(en.infeasible.iter().all(|i| i.artifact_id != SWIFT));
    }

    #[test]
    fn with_a_good_gpu_the_choices_do_not_change() {
        let rec = run(&laptop());
        let everywhere = [&rec.recommended, &rec.faster, &rec.more_accurate]
            .into_iter()
            .chain([&rec.smaller, &rec.language_variant]);
        for m in everywhere {
            assert_ne!(id(m), Some(PARAKEET));
        }
        assert!(rec.infeasible.iter().all(|i| i.artifact_id != PARAKEET));
    }
}
