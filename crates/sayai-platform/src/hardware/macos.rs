//! macOS GPU facts from `sysctl`. Apple Silicon has one integrated GPU that shares
//! the computer's memory, so the adapter reports its unified memory.

use std::process::Command;

use super::{apple_adapter, RawAdapter};

fn sysctl(name: &str) -> Result<String, String> {
    let out = Command::new("/usr/sbin/sysctl")
        .args(["-n", name])
        .output()
        .map_err(|e| format!("sysctl {name} failed: {e}"))?;
    if !out.status.success() {
        return Err(format!("sysctl {name} exited with {}", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub(super) fn apple_adapters() -> Result<Vec<RawAdapter>, String> {
    let brand = sysctl("machdep.cpu.brand_string")?;
    let mem = sysctl("hw.memsize")?;
    apple_adapter(&brand, &mem)
        .map(|a| vec![a])
        .ok_or_else(|| "no Apple GPU found (Intel Mac or unreadable sysctl output)".to_string())
}
