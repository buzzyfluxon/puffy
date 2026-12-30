// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


pub mod afterburner;
pub mod cpu_clock;
pub mod disk;
pub mod frames;
pub mod gpu;
pub mod smart;
pub mod smart_native;
pub mod thermal;

use core_model::{DiskInfo, GpuSnapshot};

pub trait GpuProvider: Send {
    fn sample(&mut self) -> GpuSnapshot;
}

pub trait DiskProvider: Send + Sync {
    fn list(&self) -> Vec<DiskInfo>;
}

pub struct NoGpuProvider {
    reason: String,
}

impl NoGpuProvider {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl GpuProvider for NoGpuProvider {
    fn sample(&mut self) -> GpuSnapshot {
        use core_model::Metric;
        GpuSnapshot {
            name: "GPU".to_owned(),
            usage_percent: Metric::unavailable(self.reason.clone()),
            temperature_c: Metric::unavailable(self.reason.clone()),
            power_watts: Metric::unavailable(self.reason.clone()),
            memory_used_mb: Metric::unavailable(self.reason.clone()),
            memory_total_mb: Metric::unavailable(self.reason.clone()),
            core_clock_mhz: Metric::unavailable(self.reason.clone()),
            memory_clock_mhz: Metric::unavailable(self.reason.clone()),
            fan_percent: Metric::unavailable(self.reason.clone()),
        }
    }
}

pub fn default_gpu_provider() -> Box<dyn GpuProvider> {
    #[cfg(all(windows, feature = "nvidia"))]
    if let Some(provider) = gpu::NvidiaGpuProvider::init() {
        return Box::new(provider);
    }
    Box::new(NoGpuProvider::new(
        "Requires an NVIDIA GPU with driver support; other vendors are not reported by stock Windows",
    ))
}
