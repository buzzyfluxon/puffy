// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


pub const WINDOWS_11_BUILD: u32 = 22_000;

pub const ACRYLIC_MIN_BUILD: u32 = 17_763;

#[cfg(windows)]
pub fn windows_build() -> Option<u32> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()?;
    let build: String = key.get_value("CurrentBuildNumber").ok()?;
    build.trim().parse().ok()
}

#[cfg(not(windows))]
pub fn windows_build() -> Option<u32> {
    None
}

pub fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

#[cfg(windows)]
pub fn current_user_string(key: &str, name: &str) -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let value: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(key)
        .ok()?
        .get_value(name)
        .ok()?;
    Some(value.trim().to_owned()).filter(|value| !value.is_empty())
}

#[cfg(not(windows))]
pub fn current_user_string(_key: &str, _name: &str) -> Option<String> {
    None
}

#[cfg(windows)]
pub fn has_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    let mut status = SYSTEM_POWER_STATUS::default();
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    ok != 0 && status.BatteryFlag != UNKNOWN && status.BatteryFlag & NO_BATTERY == 0
}

#[cfg(not(windows))]
pub fn has_battery() -> bool {
    false
}

#[cfg(windows)]
pub fn accent_colour(dark: bool) -> Option<String> {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let plain = user
        .open_subkey(r"Software\Microsoft\Windows\DWM")
        .and_then(|key| key.get_value::<u32, _>("AccentColor"))
        .ok()
        .map(hex_of);
    let palette = user
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
        .and_then(|key| key.get_raw_value("AccentPalette"))
        .map(|value| value.bytes.to_vec())
        .unwrap_or_default();
    shade_of(&palette, plain, dark)
}

#[cfg(not(windows))]
pub fn accent_colour(_dark: bool) -> Option<String> {
    None
}

fn shade_of(palette: &[u8], plain: Option<String>, dark: bool) -> Option<String> {
    let shade = |index: usize| {
        let [r, g, b, _] = *palette.as_chunks::<4>().0.get(index)?;
        Some(format!("#{r:02x}{g:02x}{b:02x}"))
    };
    let current = plain.is_none() || shade(3) == plain;
    shade(if dark { 1 } else { 4 })
        .filter(|_| current)
        .or(plain)
}

#[cfg(windows)]
pub fn low_level_hooks_timeout() -> Option<u32> {
    let desktop = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\Desktop")
        .ok()?;
    let name = "LowLevelHooksTimeout";
    desktop.get_value::<u32, _>(name).ok().or_else(|| {
        let text: String = desktop.get_value(name).ok()?;
        text.trim().parse().ok()
    })
}

#[cfg(windows)]
pub fn transparency() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_value::<u32, _>("EnableTransparency"))
        .is_ok_and(|on| on != 0)
}

#[cfg(not(windows))]
pub fn transparency() -> bool {
    true
}

#[cfg_attr(not(windows), allow(dead_code))]
fn hex_of(abgr: u32) -> String {
    let [r, g, b, _] = abgr.to_le_bytes();
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn supported_backdrop(requested: &str, build: Option<u32>) -> &'static str {
    let build = build.unwrap_or(0);
    match requested {
        "mica" if build >= WINDOWS_11_BUILD => "mica",
        "mica" | "acrylic" => "acrylic",
        "glass" => "glass",
        _ => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mica_needs_windows_11() {
        assert_eq!(supported_backdrop("mica", Some(26_100)), "mica");
        assert_eq!(supported_backdrop("mica", Some(19_045)), "acrylic");
        assert_eq!(supported_backdrop("mica", Some(17_134)), "acrylic");
        assert_eq!(supported_backdrop("mica", None), "acrylic");
    }

    #[test]
    fn reads_the_byte_order_of_windows_colours() {
        assert_eq!(hex_of(0xffd4_7800), "#0078d4");
    }

    #[test]
    fn the_accent_is_the_shade_windows_shows() {
        let palette: Vec<u8> = [
            0x99eb_ff00_u32,
            0x4cc2_ff00,
            0x0091_f800,
            0x0078_d400,
            0x0067_c000,
            0x003e_9200,
        ]
        .into_iter()
        .flat_map(u32::to_be_bytes)
        .collect();
        let plain = || Some("#0078d4".to_owned());
        assert_eq!(shade_of(&palette, plain(), true).unwrap(), "#4cc2ff");
        assert_eq!(shade_of(&palette, plain(), false).unwrap(), "#0067c0");
        assert_eq!(shade_of(&[], plain(), true), plain());
        let red = Some("#ff0000".to_owned());
        assert_eq!(shade_of(&palette, red.clone(), true), red);
        assert_eq!(shade_of(&[], None, true), None);
    }

    #[test]
    fn acrylic_and_none_are_respected() {
        assert_eq!(supported_backdrop("acrylic", Some(26_100)), "acrylic");
        assert_eq!(supported_backdrop("none", Some(26_100)), "none");
        assert_eq!(supported_backdrop("glass", Some(26_100)), "glass");
        assert_eq!(supported_backdrop("glass", None), "glass");
        assert_eq!(supported_backdrop("bogus", Some(26_100)), "none");
    }
}
