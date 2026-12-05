//! Hardware profile commands (T-033). The probe takes tens of milliseconds, so it
//! runs on a blocking thread and the result is cached until "Scan again".

use std::sync::Mutex;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::hardware::{Fact, GpuDevice, GpuInfo, HardwareProfile};
use tauri::{AppHandle, Manager, Runtime, State};

#[derive(Default)]
pub struct HardwareCache(Mutex<Option<HardwareProfile>>);

impl HardwareCache {
    /// Forget the cached profile (e.g. after the model folder moved drives).
    pub fn clear(&self) {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// The configured model folder (disk free space is measured there).
fn model_root<R: Runtime>(app: &AppHandle<R>) -> Result<String, SayAIError> {
    app.try_state::<crate::model_root::SettingsState>()
        .map(|s| s.get().model_root)
        .ok_or_else(|| SayAIError::new(ErrorCode::Internal, "settings are not ready yet"))
}

/// GPU backends compiled into this build. Only Metal is reported so far (the Vulkan
/// build, T-053, still reports none).
fn build_backends() -> Vec<sayai_core::hardware::GpuBackend> {
    if cfg!(feature = "metal") {
        vec![sayai_core::hardware::GpuBackend::Metal]
    } else {
        Vec::new()
    }
}

async fn scan<R: Runtime>(app: &AppHandle<R>) -> Result<HardwareProfile, SayAIError> {
    let root = model_root(app)?;
    let backends = build_backends();
    tauri::async_runtime::spawn_blocking(move || sayai_platform::hardware::probe(&root, &backends))
        .await
        .map_err(|e| SayAIError::new(ErrorCode::Internal, format!("hardware scan failed: {e}")))
}

/// Cached profile, scanning on first use. Shared by every command that needs the profile.
pub async fn cached_profile<R: Runtime>(
    app: &AppHandle<R>,
    cache: &HardwareCache,
) -> Result<HardwareProfile, SayAIError> {
    if let Some(p) = cache.0.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        return Ok(p);
    }
    let profile = scan(app).await?;
    *cache.0.lock().unwrap_or_else(|p| p.into_inner()) = Some(profile.clone());
    Ok(profile)
}

/// Cached profile, scanning on first use.
#[tauri::command]
pub async fn get_hardware_profile<R: Runtime>(
    app: AppHandle<R>,
    cache: State<'_, HardwareCache>,
) -> Result<HardwareProfile, SayAIError> {
    cached_profile(&app, &cache).await
}

/// "Scan again": always probes and refreshes the cache.
#[tauri::command]
pub async fn rescan_hardware<R: Runtime>(
    app: AppHandle<R>,
    cache: State<'_, HardwareCache>,
) -> Result<HardwareProfile, SayAIError> {
    let profile = scan(&app).await?;
    *cache.0.lock().unwrap_or_else(|p| p.into_inner()) = Some(profile.clone());
    Ok(profile)
}

/// GPUs for the Settings › Speech "Processor" picker (T-109). With the `whisper` feature
/// the list and its indices come from whisper.cpp/ggml itself, so the index stored in
/// `whisper.device` is exactly what `gpu_device` takes. Without it (dev builds) only the
/// Windows adapter list (DXGI) is available; its order can differ from Vulkan's, but
/// those builds have no GPU engine, so the choice has no effect there.
#[tauri::command]
pub async fn list_gpus<R: Runtime>(
    app: AppHandle<R>,
    cache: State<'_, HardwareCache>,
) -> Result<Vec<GpuDevice>, SayAIError> {
    #[cfg(feature = "whisper")]
    {
        let _ = (&app, &cache);
        tauri::async_runtime::spawn_blocking(sayai_stt::whisper_local::list_gpu_devices)
            .await
            .map_err(|e| SayAIError::new(ErrorCode::Internal, format!("GPU scan failed: {e}")))
    }
    #[cfg(not(feature = "whisper"))]
    {
        let profile = cached_profile(&app, &cache).await?;
        Ok(gpus_from_profile(&profile.gpus))
    }
}

/// Adapter-order fallback list (see [`list_gpus`]).
#[cfg_attr(feature = "whisper", allow(dead_code))]
fn gpus_from_profile(gpus: &[GpuInfo]) -> Vec<GpuDevice> {
    gpus.iter()
        .enumerate()
        .map(|(i, g)| GpuDevice {
            index: i as u32,
            name: g.name.clone(),
            vram_mb: match &g.dedicated_memory_bytes {
                Fact::Known { value, .. } if *value > 0 => Some(value / (1024 * 1024)),
                _ => None,
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sayai_core::hardware::GpuVendor;

    #[test]
    fn gpu_list_keeps_order_and_converts_memory() {
        let gpu = |name: &str, bytes: Fact<u64>| GpuInfo {
            name: name.into(),
            vendor: GpuVendor::Nvidia,
            dedicated_memory_bytes: bytes,
            integrated: false,
            backends: vec![],
        };
        let list = gpus_from_profile(&[
            gpu("iGPU", Fact::unknown("shared")),
            gpu("RTX", Fact::known(4096 * 1024 * 1024, "dxgi")),
        ]);
        assert_eq!(list[0].index, 0);
        assert_eq!(list[0].vram_mb, None);
        assert_eq!(list[1].index, 1);
        assert_eq!(list[1].vram_mb, Some(4096));
    }
}
