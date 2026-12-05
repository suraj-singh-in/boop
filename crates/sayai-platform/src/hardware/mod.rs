//! Hardware probe (T-033, MODEL_STRATEGY §3): what this computer can run.
//!
//! Every value is a `Fact`: if a read fails we record *why* instead of guessing, so
//! the UI shows "Couldn't detect", never "0". Pure helpers live here and are tested
//! on any OS; OS reads are in `system.rs` (sysinfo) and `windows.rs` (DXGI, disk).

#[cfg(target_os = "macos")]
mod macos;
mod system;
#[cfg(windows)]
mod windows;

use std::time::{SystemTime, UNIX_EPOCH};

use sayai_core::hardware::{
    Confidence, CpuArch, DiskInfo, Fact, GpuBackend, GpuInfo, GpuVendor, HardwareProfile, OsFamily,
    OsInfo, RuntimeCapability,
};

/// Below this much dedicated VRAM an adapter is treated as integrated (it shares RAM).
pub const INTEGRATED_VRAM_LIMIT: u64 = 512 * 1024 * 1024;

/// One display adapter as the OS reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawAdapter {
    pub name: String,
    pub pci_vendor_id: u32,
    pub dedicated_bytes: u64,
    pub software: bool,
}

/// PCI vendor id → vendor.
pub fn vendor_from_pci_id(id: u32) -> GpuVendor {
    match id {
        0x10DE => GpuVendor::Nvidia,
        0x1002 | 0x1022 => GpuVendor::Amd,
        0x8086 => GpuVendor::Intel,
        0x106B => GpuVendor::Apple,
        _ => GpuVendor::Other,
    }
}

/// Turns raw adapters into `GpuInfo`s: drops software renderers ("Microsoft Basic
/// Render Driver") and duplicates (one GPU can be listed per output), and marks
/// small-VRAM parts as integrated. `build_backends` are the GPU backends this build
/// of Boop was compiled with (empty until whisper's Vulkan build lands).
pub fn gpus_from_adapters(adapters: &[RawAdapter], build_backends: &[GpuBackend]) -> Vec<GpuInfo> {
    let mut out: Vec<GpuInfo> = Vec::new();
    for a in adapters.iter().filter(|a| !a.software) {
        let vendor = vendor_from_pci_id(a.pci_vendor_id);
        let name = a.name.trim().to_string();
        if out.iter().any(|g| g.name == name) {
            continue;
        }
        // Apple GPUs share the computer's memory but can use most of it, so they count
        // as having that much VRAM (the adapter already carries the estimate).
        let unified = vendor == GpuVendor::Apple;
        let integrated = !unified && a.dedicated_bytes < INTEGRATED_VRAM_LIMIT;
        // Integrated parts report a token carve-out, not usable VRAM.
        let dedicated = if unified {
            Fact::known(a.dedicated_bytes, "unified memory (estimate)")
        } else if integrated {
            Fact::unknown("integrated GPU: shares system memory")
        } else {
            Fact::known(a.dedicated_bytes, "DXGI")
        };
        let backends = build_backends
            .iter()
            .copied()
            .filter(|b| match b {
                GpuBackend::Vulkan => vendor != GpuVendor::Apple,
                GpuBackend::Cuda => vendor == GpuVendor::Nvidia,
                GpuBackend::Metal => vendor == GpuVendor::Apple,
            })
            .collect();
        out.push(GpuInfo {
            name,
            vendor,
            dedicated_memory_bytes: dedicated,
            integrated,
            backends,
        });
    }
    out
}

/// Share of unified memory Metal can use for a model (its recommended working set is
/// roughly three quarters of RAM).
const APPLE_GPU_MEMORY_SHARE: (u64, u64) = (3, 4);

/// Builds the Apple GPU adapter from `machdep.cpu.brand_string` and `hw.memsize`.
/// `None` for Intel Macs (their GPU isn't read yet) and for unreadable values.
pub fn apple_adapter(cpu_brand: &str, memsize: &str) -> Option<RawAdapter> {
    let name = cpu_brand.trim();
    if !name.starts_with("Apple") {
        return None;
    }
    let total: u64 = memsize.trim().parse().ok().filter(|&m| m > 0)?;
    Some(RawAdapter {
        name: name.to_string(),
        pci_vendor_id: 0x106B,
        dedicated_bytes: total / APPLE_GPU_MEMORY_SHARE.1 * APPLE_GPU_MEMORY_SHARE.0,
        software: false,
    })
}

/// What can run: always the CPU, plus each GPU backend some GPU supports.
pub fn runtime_capabilities(gpus: &[GpuInfo]) -> Vec<RuntimeCapability> {
    let mut caps = vec![RuntimeCapability::Cpu];
    for (backend, cap) in [
        (GpuBackend::Vulkan, RuntimeCapability::Vulkan),
        (GpuBackend::Cuda, RuntimeCapability::Cuda),
        (GpuBackend::Metal, RuntimeCapability::Metal),
    ] {
        if gpus.iter().any(|g| g.backends.contains(&backend)) {
            caps.push(cap);
        }
    }
    caps
}

/// `seconds` since the Unix epoch → `YYYY-MM-DDTHH:MM:SSZ` (UTC, no dependencies).
pub fn iso_utc(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let secs = seconds % 86_400;
    // Civil-from-days (H. Hinnant), valid for the whole u64-seconds range we use.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    iso_utc(secs)
}

fn os_family() -> OsFamily {
    if cfg!(target_os = "macos") {
        OsFamily::Macos
    } else if cfg!(target_os = "linux") {
        OsFamily::Linux
    } else {
        OsFamily::Windows
    }
}

fn arch() -> CpuArch {
    if cfg!(target_arch = "aarch64") {
        CpuArch::Aarch64
    } else {
        CpuArch::X86_64
    }
}

#[cfg(windows)]
fn read_adapters() -> Result<Vec<RawAdapter>, String> {
    windows::dxgi_adapters()
}

#[cfg(target_os = "macos")]
fn read_adapters() -> Result<Vec<RawAdapter>, String> {
    macos::apple_adapters()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn read_adapters() -> Result<Vec<RawAdapter>, String> {
    Err("GPU detection is only implemented on Windows and macOS".into())
}

#[cfg(windows)]
fn free_bytes(path: &str) -> Fact<u64> {
    match windows::free_disk_bytes(path) {
        Ok(b) => Fact::known(b, "GetDiskFreeSpaceExW"),
        Err(e) => Fact::unknown(e),
    }
}

#[cfg(not(windows))]
fn free_bytes(_path: &str) -> Fact<u64> {
    Fact::unknown("disk space detection is only implemented on Windows")
}

/// Free space at `path` (or its nearest existing parent), as a fact.
pub fn free_space(path: &str) -> Fact<u64> {
    free_bytes(path)
}

/// The model folder Boop suggests on this computer (ADR-016).
#[cfg(windows)]
pub fn suggested_model_root() -> String {
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let app_data = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned());
    sayai_core::model_root::suggest_model_root(&windows::list_drives(), &system, &app_data)
}

/// Non-Windows: the per-user data folder (no drive letters to compare). The folder
/// is still called SayAI: it is a storage location that existing installs rely on.
#[cfg(not(windows))]
pub fn suggested_model_root() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    unix_model_root(&home, cfg!(target_os = "macos"))
}

/// Default model folder under `home`: `~/Library/Application Support/SayAI/models` on
/// macOS, `~/.local/share/SayAI/models` elsewhere.
#[cfg_attr(windows, allow(dead_code))]
pub fn unix_model_root(home: &str, macos: bool) -> String {
    let home = home.trim_end_matches('/');
    if macos {
        format!("{home}/Library/Application Support/SayAI/models")
    } else {
        format!("{home}/.local/share/SayAI/models")
    }
}

/// Probes this computer. Slow-ish (tens of ms): call off the UI thread.
pub fn probe(model_root: &str, build_backends: &[GpuBackend]) -> HardwareProfile {
    let sys = system::read();
    let gpus = match read_adapters() {
        Ok(adapters) => gpus_from_adapters(&adapters, build_backends),
        // No GPU list is still a valid profile: CPU-only recommendations.
        Err(_) => Vec::new(),
    };
    HardwareProfile {
        scanned_at: now_iso(),
        os: OsInfo {
            family: os_family(),
            version: sys.os_version,
            arch: arch(),
        },
        cpu: sys.cpu,
        memory: sys.memory,
        runtime_capabilities: runtime_capabilities(&gpus),
        gpus,
        disk: DiskInfo {
            model_root: model_root.to_string(),
            free_bytes: free_bytes(model_root),
        },
        confidence: Confidence::Low,
    }
    .with_computed_confidence()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * 1024 * 1024;

    fn adapter(name: &str, vendor: u32, dedicated: u64, software: bool) -> RawAdapter {
        RawAdapter {
            name: name.into(),
            pci_vendor_id: vendor,
            dedicated_bytes: dedicated,
            software,
        }
    }

    #[test]
    fn vendor_mapping() {
        assert_eq!(vendor_from_pci_id(0x10DE), GpuVendor::Nvidia);
        assert_eq!(vendor_from_pci_id(0x1002), GpuVendor::Amd);
        assert_eq!(vendor_from_pci_id(0x1022), GpuVendor::Amd);
        assert_eq!(vendor_from_pci_id(0x8086), GpuVendor::Intel);
        assert_eq!(vendor_from_pci_id(0x106B), GpuVendor::Apple);
        assert_eq!(vendor_from_pci_id(0x1414), GpuVendor::Other); // Microsoft
        assert_eq!(vendor_from_pci_id(0), GpuVendor::Other);
    }

    #[test]
    fn laptop_hybrid_graphics() {
        // Ryzen 4800H + RTX 3050: Radeon iGPU with a 512 MB carve-out is still integrated
        // only below the limit; 512 MB exactly counts as dedicated.
        let raw = [
            adapter("NVIDIA GeForce RTX 3050 Laptop GPU ", 0x10DE, 4 * GB, false),
            adapter("AMD Radeon(TM) Graphics", 0x1002, 256 * 1024 * 1024, false),
            adapter("Microsoft Basic Render Driver", 0x1414, 0, true),
            adapter("NVIDIA GeForce RTX 3050 Laptop GPU", 0x10DE, 4 * GB, false),
        ];
        let gpus = gpus_from_adapters(&raw, &[GpuBackend::Vulkan]);
        assert_eq!(gpus.len(), 2, "software and duplicate adapters dropped");
        assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 3050 Laptop GPU");
        assert_eq!(gpus[0].vendor, GpuVendor::Nvidia);
        assert!(!gpus[0].integrated);
        assert_eq!(gpus[0].dedicated_memory_bytes.value(), Some(&(4 * GB)));
        assert_eq!(gpus[0].backends, [GpuBackend::Vulkan]);
        assert!(gpus[1].integrated);
        assert!(
            !gpus[1].dedicated_memory_bytes.is_known(),
            "never a fake number"
        );
    }

    #[test]
    fn backends_follow_build_and_vendor() {
        let raw = [
            adapter("RTX", 0x10DE, 8 * GB, false),
            adapter("Arc", 0x8086, 8 * GB, false),
        ];
        let gpus = gpus_from_adapters(&raw, &[GpuBackend::Vulkan, GpuBackend::Cuda]);
        assert_eq!(gpus[0].backends, [GpuBackend::Vulkan, GpuBackend::Cuda]);
        assert_eq!(gpus[1].backends, [GpuBackend::Vulkan]);
        assert!(gpus_from_adapters(&raw, &[])[0].backends.is_empty());
    }

    #[test]
    fn apple_silicon_reports_unified_memory_as_vram() {
        let a = apple_adapter("Apple M2 Pro\n", "17179869184\n").unwrap();
        assert_eq!(a.dedicated_bytes, 12 * GB);
        let gpus = gpus_from_adapters(&[a], &[GpuBackend::Metal]);
        assert_eq!(gpus[0].vendor, GpuVendor::Apple);
        assert!(!gpus[0].integrated);
        assert_eq!(gpus[0].dedicated_memory_bytes.value(), Some(&(12 * GB)));
        assert_eq!(gpus[0].backends, [GpuBackend::Metal]);
        assert_eq!(
            runtime_capabilities(&gpus),
            [RuntimeCapability::Cpu, RuntimeCapability::Metal]
        );
    }

    #[test]
    fn metal_only_for_apple_gpus() {
        let raw = [adapter("RTX", 0x10DE, 8 * GB, false)];
        let gpus = gpus_from_adapters(&raw, &[GpuBackend::Metal]);
        assert!(gpus[0].backends.is_empty());
    }

    #[test]
    fn intel_mac_and_garbage_give_no_apple_adapter() {
        assert!(apple_adapter("Intel(R) Core(TM) i7-9750H", "17179869184").is_none());
        assert!(apple_adapter("Apple M1", "lots").is_none());
        assert!(apple_adapter("Apple M1", "0").is_none());
    }

    #[test]
    fn unix_model_roots() {
        assert_eq!(
            unix_model_root("/Users/sam", true),
            "/Users/sam/Library/Application Support/SayAI/models"
        );
        assert_eq!(
            unix_model_root("/home/sam/", false),
            "/home/sam/.local/share/SayAI/models"
        );
    }

    #[test]
    fn capabilities_always_include_cpu() {
        assert_eq!(runtime_capabilities(&[]), [RuntimeCapability::Cpu]);
        let gpus = gpus_from_adapters(
            &[adapter("RTX", 0x10DE, 4 * GB, false)],
            &[GpuBackend::Vulkan],
        );
        assert_eq!(
            runtime_capabilities(&gpus),
            [RuntimeCapability::Cpu, RuntimeCapability::Vulkan]
        );
    }

    #[test]
    fn iso_dates() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_utc(1_796_302_800), "2026-12-03T13:00:00Z");
        assert_eq!(iso_utc(4_107_542_399), "2100-02-28T23:59:59Z");
    }

    #[test]
    fn probe_on_this_machine_is_well_formed() {
        let dir = std::env::temp_dir();
        let p = probe(&dir.to_string_lossy(), &[]);
        assert!(p.runtime_capabilities.contains(&RuntimeCapability::Cpu));
        assert!(p.scanned_at.ends_with('Z'));
        if let Some(total) = p.memory.total_bytes.value() {
            assert!(*total > 512 * 1024 * 1024, "{total}");
        }
        assert!(p.gpus.iter().all(|g| !g.name.is_empty()));
    }
}
