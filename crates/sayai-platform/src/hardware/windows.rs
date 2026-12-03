//! Windows reads: display adapters (DXGI) and free disk space.

use std::path::Path;

use windows::core::HSTRING;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND,
};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

use super::RawAdapter;

/// Every adapter DXGI lists, including software ones (filtered by the caller).
pub(super) fn dxgi_adapters() -> Result<Vec<RawAdapter>, String> {
    // SAFETY: plain COM factory creation and enumeration; interfaces are released on drop.
    unsafe {
        let factory: IDXGIFactory1 =
            CreateDXGIFactory1().map_err(|e| format!("DXGI unavailable: {e}"))?;
        let mut out = Vec::new();
        for i in 0.. {
            let adapter = match factory.EnumAdapters1(i) {
                Ok(a) => a,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(format!("listing GPUs failed: {e}")),
            };
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            let len = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            out.push(RawAdapter {
                name: String::from_utf16_lossy(&desc.Description[..len]),
                pci_vendor_id: desc.VendorId,
                dedicated_bytes: desc.DedicatedVideoMemory as u64,
                software: desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0,
            });
        }
        Ok(out)
    }
}

/// `GetDriveTypeW` value for a local fixed disk (WindowsProgramming::DRIVE_FIXED).
const DRIVE_FIXED: u32 = 3;

/// Every drive letter with its type and free space.
pub(super) fn list_drives() -> Vec<sayai_core::model_root::DriveInfo> {
    // SAFETY: no arguments; returns a bitmask of present drive letters.
    let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    (0..26_u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| {
            let root = format!("{}:\\", char::from(b'A' + i));
            let wide = HSTRING::from(root.as_str());
            // SAFETY: valid NUL-terminated root path.
            let kind =
                unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide.as_ptr()) };
            let fixed = kind == DRIVE_FIXED;
            sayai_core::model_root::DriveInfo {
                // Only query space on fixed disks: an empty card reader or a sleeping
                // network share can block for seconds.
                free_bytes: if fixed {
                    free_disk_bytes(&root).ok()
                } else {
                    None
                },
                root,
                fixed,
            }
        })
        .collect()
}

/// Free bytes available to this user at `path`, or at its nearest existing parent
/// (the model folder may not exist yet).
pub(super) fn free_disk_bytes(path: &str) -> Result<u64, String> {
    let mut dir = Path::new(path);
    while !dir.exists() {
        dir = dir
            .parent()
            .ok_or_else(|| format!("no existing folder above {path}"))?;
    }
    let wide = HSTRING::from(dir.as_os_str());
    let mut free = 0_u64;
    // SAFETY: `wide` is a valid NUL-terminated UTF-16 path; the out-pointer is valid;
    // the two optional totals are not requested.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        Err(format!("could not read free space for {}", dir.display()))
    } else {
        Ok(free)
    }
}
