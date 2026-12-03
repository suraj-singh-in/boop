//! CPU, memory and OS version via `sysinfo` (all platforms).

use sayai_core::hardware::{CpuInfo, Fact, MemoryInfo};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

pub(super) struct SystemFacts {
    pub os_version: Fact<String>,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
}

const SOURCE: &str = "sysinfo";

pub(super) fn read() -> SystemFacts {
    let sys = System::new_with_specifics(
        RefreshKind::nothing()
            .with_memory(MemoryRefreshKind::nothing().with_ram())
            .with_cpu(CpuRefreshKind::nothing()),
    );
    let os_version = match System::long_os_version().or_else(|_| System::os_version()) {
        Ok(v) if !v.trim().is_empty() => Fact::known(v, SOURCE),
        _ => Fact::unknown("the OS did not report its version"),
    };
    let physical_cores = match System::physical_core_count() {
        Ok(n) if n > 0 => Fact::known(n as u32, SOURCE),
        _ => Fact::unknown("the OS did not report physical cores"),
    };

    let Ok(sys) = sys else {
        const WHY: &str = "system information unavailable";
        return SystemFacts {
            os_version,
            cpu: CpuInfo {
                brand: Fact::unknown(WHY),
                logical_cores: Fact::unknown(WHY),
                physical_cores,
                features: cpu_features(),
            },
            memory: MemoryInfo {
                total_bytes: Fact::unknown(WHY),
                available_bytes: Fact::unknown(WHY),
            },
        };
    };

    let cpus = sys.cpus();
    let brand = cpus
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|b| !b.is_empty());
    let logical = cpus.len();
    let known_bytes = |b: u64, what: &str| {
        if b > 0 {
            Fact::known(b, SOURCE)
        } else {
            Fact::unknown(format!("the OS did not report {what}"))
        }
    };
    SystemFacts {
        os_version,
        cpu: CpuInfo {
            brand: brand.map_or_else(
                || Fact::unknown("no CPU name reported"),
                |b| Fact::known(b, SOURCE),
            ),
            logical_cores: if logical > 0 {
                Fact::known(logical as u32, SOURCE)
            } else {
                Fact::unknown("no CPUs reported")
            },
            physical_cores,
            features: cpu_features(),
        },
        memory: MemoryInfo {
            total_bytes: known_bytes(sys.total_memory(), "total memory"),
            available_bytes: known_bytes(sys.available_memory(), "available memory"),
        },
    }
}

/// Instruction-set extensions whisper.cpp's CPU path benefits from.
fn cpu_features() -> Vec<String> {
    let mut f = Vec::new();
    #[cfg(target_arch = "x86_64")]
    {
        for (name, present) in [
            ("avx", std::arch::is_x86_feature_detected!("avx")),
            ("avx2", std::arch::is_x86_feature_detected!("avx2")),
            ("fma", std::arch::is_x86_feature_detected!("fma")),
            ("f16c", std::arch::is_x86_feature_detected!("f16c")),
            ("avx512f", std::arch::is_x86_feature_detected!("avx512f")),
        ] {
            if present {
                f.push(name.to_string());
            }
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        f.push("neon".to_string());
    }
    f
}
