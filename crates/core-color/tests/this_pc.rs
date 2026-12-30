// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


#![cfg(windows)]

use std::time::Instant;

use core_color::{Hardware, System};
use windows_sys::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

fn memory() -> usize {
    let mut counters: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast(), size) };
    counters.PrivateUsage / 1024
}

fn processor() -> f64 {
    let mut times = [unsafe { std::mem::zeroed() }; 4];
    let [a, b, kernel, user] = &mut times;
    unsafe { GetProcessTimes(GetCurrentProcess(), a, b, kernel, user) };
    let ms = |t: &windows_sys::Win32::Foundation::FILETIME| {
        ((u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)) as f64 / 10_000.0
    };
    ms(kernel) + ms(user)
}

#[test]
#[ignore = "reads the real screens and graphics driver"]
fn reads_this_pc() {
    let mut system = System;
    let at_start = memory();
    let displays = system.displays();
    for display in &displays {
        println!(
            "display {} \"{}\" on {}: {}x{} primary {} advanced colour {}",
            display.number,
            display.name,
            display.adapter,
            display.width,
            display.height,
            display.primary,
            display.advanced_color
        );
        match system.read_ramp(&display.device) {
            Ok(ramp) => {
                for (name, channel) in ["red", "green", "blue"].iter().zip(&ramp) {
                    println!(
                        "  ramp {name}: {:?} step {}",
                        [0, 1, 64, 128, 192, 255].map(|i| channel[i]),
                        channel[1] - channel[0]
                    );
                }
            }
            Err(error) => println!("  ramp: {error}"),
        }
    }
    let before_driver = memory();
    for display in &displays {
        println!(
            "  driver {}: {:?}",
            display.number,
            system.read_driver(display)
        );
    }
    println!(
        "private memory: {at_start} KiB, {before_driver} KiB after ramps, {} KiB with the driver library",
        memory()
    );
    for with_driver in [false, true] {
        let (rounds, clock, cpu) = (200, Instant::now(), processor());
        for _ in 0..rounds {
            for display in system.displays() {
                let _ = system.read_ramp(&display.device);
                if with_driver {
                    let _ = system.read_driver(&display);
                }
            }
        }
        println!(
            "one look (driver: {with_driver}): {:.2} ms, processor {:.2} ms",
            clock.elapsed().as_secs_f64() * 1000.0 / f64::from(rounds),
            (processor() - cpu) / f64::from(rounds)
        );
    }
}
