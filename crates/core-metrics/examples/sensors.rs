// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


fn main() {
    let mut sampler = core_metrics::Sampler::new();
    sampler.set_frame_counting(true);
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let snapshot = sampler.sample();
        println!(
            "fps {:?} | cpu {:?} C, {:?} W",
            snapshot.frame_rate, snapshot.cpu.temperature_c, snapshot.cpu.package_watts
        );
    }
}
