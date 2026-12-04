//! Maps the `whisper.device` setting to a whisper.cpp GPU choice (T-109).

use sayai_core::settings::ComputeDevice;

/// What to hand whisper.cpp for a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuPlan {
    /// Do not use a GPU.
    Cpu,
    /// Use a GPU: the given `gpu_device` index, or the best one when `None`.
    Gpu(Option<usize>),
}

/// `gpu_count` is how many GPUs the engine reports; a stored index that no longer exists
/// (card removed, driver change) falls back to the automatic choice instead of failing.
pub fn plan(device: ComputeDevice, gpu_count: usize) -> GpuPlan {
    match device {
        ComputeDevice::Cpu => GpuPlan::Cpu,
        ComputeDevice::Auto => GpuPlan::Gpu(None),
        ComputeDevice::Gpu(i) if (i as usize) < gpu_count => GpuPlan::Gpu(Some(i as usize)),
        ComputeDevice::Gpu(_) => GpuPlan::Gpu(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_lets_the_engine_pick() {
        assert_eq!(plan(ComputeDevice::Auto, 2), GpuPlan::Gpu(None));
    }

    #[test]
    fn cpu_never_uses_a_gpu() {
        assert_eq!(plan(ComputeDevice::Cpu, 2), GpuPlan::Cpu);
    }

    #[test]
    fn explicit_gpu_is_used_when_present() {
        assert_eq!(plan(ComputeDevice::Gpu(1), 2), GpuPlan::Gpu(Some(1)));
    }

    #[test]
    fn missing_gpu_falls_back_to_auto() {
        assert_eq!(plan(ComputeDevice::Gpu(2), 2), GpuPlan::Gpu(None));
        assert_eq!(plan(ComputeDevice::Gpu(0), 0), GpuPlan::Gpu(None));
    }
}
