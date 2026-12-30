// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use core_metrics::providers::{DiskProvider, disk, smart, thermal};
use core_model::Metric;

#[test]
fn live_providers_are_honest() {
    match thermal::CpuTemperature::default().read() {
        Metric::Available { value } => assert!((0.0..=150.0).contains(&value)),
        Metric::Unavailable { reason } => assert!(!reason.is_empty()),
    }
    let map = smart::read_storage_map();
    let mut disks = disk::SystemDiskProvider::new().list();
    smart::enrich(&mut disks);
    for disk in &disks {
        if let core_model::DiskHealth::Unknown { reason } = &disk.health {
            assert!(!reason.is_empty(), "unknown health needs a reason");
        }
    }
    assert!(!map.predict.is_empty() || !disks.is_empty());
}
