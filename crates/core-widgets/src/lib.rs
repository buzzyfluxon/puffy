// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


mod cards;
pub mod desktop;
pub mod keys;
pub mod lock;
pub mod options;
pub mod picture;
pub mod preview;
pub mod programs;
pub mod screens;
pub mod towns;
pub mod windows_apps;

use core_system::os::WINDOWS_11_BUILD;
use serde::Serialize;

pub const PROGRAM: &str = "utility-widgets.exe";
pub const SMOOTH_VERSION: &str = "0.6.0";

#[derive(Debug, thiserror::Error)]
pub enum WidgetError {
    #[error("{0}")]
    Settings(String),
    #[error("{0}")]
    Desktop(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Support {
    Full,
    Windows10,
    Arm,
    None,
}

fn support_for(build: Option<u32>, arm: bool) -> Support {
    match build {
        None => Support::None,
        Some(_) if arm => Support::Arm,
        Some(build) if build >= WINDOWS_11_BUILD => Support::Full,
        Some(_) => Support::Windows10,
    }
}

pub fn support() -> Support {
    support_for(core_system::os::windows_build(), is_arm())
}

#[cfg(windows)]
fn is_arm() -> bool {
    use windows_sys::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_ARM64;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
    let (mut process, mut native) = (0, 0);
    let ok = unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) };
    ok != 0 && native == IMAGE_FILE_MACHINE_ARM64
}

#[cfg(not(windows))]
fn is_arm() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_11_is_supported_and_windows_10_only_partly() {
        assert_eq!(support_for(Some(26_300), false), Support::Full);
        assert_eq!(support_for(Some(22_000), false), Support::Full);
        assert_eq!(support_for(Some(19_045), false), Support::Windows10);
        assert_eq!(support_for(Some(26_100), true), Support::Arm);
        assert_eq!(support_for(None, false), Support::None);
    }

    #[test]
    fn names_the_version_that_is_in_vendor() {
        let manifest = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/smooth/Cargo.toml"
        );
        let manifest = std::fs::read_to_string(manifest).unwrap();
        assert!(manifest.contains(&format!("version = \"{SMOOTH_VERSION}\"")));
    }
}
