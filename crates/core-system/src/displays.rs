// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    pub key: String,
    pub device: String,
    pub number: u32,
    pub name: String,
    pub adapter: String,
    pub primary: bool,
    pub advanced_color: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub work: [i32; 4],
    pub dpi: u32,
    pub handle: isize,
}

fn key_of(path: &str) -> String {
    path.trim_start_matches(r"\\?\")
        .split("#{")
        .next()
        .unwrap_or(path)
        .to_uppercase()
}

pub fn is_key(text: &str) -> bool {
    text.len() <= 300
        && text.starts_with("DISPLAY#")
        && text
            .chars()
            .all(|letter| letter.is_ascii_graphic() && !"\"'\\".contains(letter))
}

fn number_of(device: &str) -> u32 {
    device
        .trim_start_matches(|letter: char| !letter.is_ascii_digit())
        .parse()
        .unwrap_or(0)
}

#[cfg(windows)]
mod imp {
    use super::{Display, key_of, number_of};
    use windows_sys::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
        QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    };
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
        MONITORINFO, MONITORINFOEXW,
    };
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

    fn dpi_of(monitor: HMONITOR) -> u32 {
        let (mut across, mut down) = (96, 96);
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut across, &mut down) };
        across.max(96)
    }

    fn text(units: &[u16]) -> String {
        let end = units.iter().position(|unit| *unit == 0);
        String::from_utf16_lossy(&units[..end.unwrap_or(units.len())])
    }

    unsafe extern "system" fn note(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> i32 {
        unsafe { (*(list as *mut Vec<HMONITOR>)).push(monitor) };
        1
    }

    fn monitors() -> Vec<(HMONITOR, String, RECT, RECT, bool)> {
        let mut handles: Vec<HMONITOR> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(note),
                &raw mut handles as LPARAM,
            );
        }
        handles
            .into_iter()
            .filter_map(|handle| {
                let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
                info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
                let ok = unsafe { GetMonitorInfoW(handle, (&raw mut info).cast::<MONITORINFO>()) };
                (ok != 0).then(|| {
                    let main = info.monitorInfo.dwFlags & 1 != 0;
                    (
                        handle,
                        text(&info.szDevice),
                        info.monitorInfo.rcMonitor,
                        info.monitorInfo.rcWork,
                        main,
                    )
                })
            })
            .collect()
    }

    struct Named {
        device: String,
        key: String,
        model: String,
        advanced_color: bool,
    }

    fn names() -> Vec<Named> {
        let (mut path_count, mut mode_count) = (0, 0);
        unsafe {
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
                != 0
            {
                return Vec::new();
            }
            let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> =
                vec![std::mem::zeroed(); path_count as usize];
            let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> =
                vec![std::mem::zeroed(); mode_count as usize];
            let result = QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                std::ptr::null_mut(),
            );
            if result != 0 {
                return Vec::new();
            }
            paths.truncate(path_count as usize);
            let mut out: Vec<Named> = Vec::new();
            for path in &paths {
                let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
                source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of_val(&source) as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                };
                let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
                target.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of_val(&target) as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                };
                if DisplayConfigGetDeviceInfo(&mut source.header) != 0
                    || DisplayConfigGetDeviceInfo(&mut target.header) != 0
                {
                    continue;
                }
                let device = text(&source.viewGdiDeviceName);
                if out.iter().any(|known| known.device == device) {
                    continue;
                }
                let mut color: DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO = std::mem::zeroed();
                color.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                    size: size_of_val(&color) as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                };
                let advanced_color = DisplayConfigGetDeviceInfo(&mut color.header) == 0
                    && color.Anonymous.value & 2 != 0;
                out.push(Named {
                    device,
                    key: key_of(&text(&target.monitorDevicePath)),
                    model: text(&target.monitorFriendlyDeviceName),
                    advanced_color,
                });
            }
            out
        }
    }

    fn adapters() -> Vec<(String, String)> {
        let mut out = Vec::new();
        for index in 0..64 {
            let mut found: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
            found.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            if unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut found, 0) } == 0 {
                break;
            }
            out.push((text(&found.DeviceName), text(&found.DeviceString)));
        }
        out
    }

    pub fn list() -> Vec<Display> {
        let names = names();
        let adapters = adapters();
        let mut displays: Vec<Display> = monitors()
            .into_iter()
            .filter_map(|(handle, device, place, work, primary)| {
                let named = names.iter().find(|known| known.device == device)?;
                Some(Display {
                    key: named.key.clone(),
                    number: number_of(&device),
                    name: named.model.clone(),
                    adapter: adapters
                        .iter()
                        .find(|(known, _)| *known == device)
                        .map(|(_, name)| name.clone())
                        .unwrap_or_default(),
                    primary,
                    advanced_color: named.advanced_color,
                    x: place.left,
                    y: place.top,
                    width: place.right - place.left,
                    height: place.bottom - place.top,
                    work: [
                        work.left,
                        work.top,
                        work.right - work.left,
                        work.bottom - work.top,
                    ],
                    dpi: dpi_of(handle),
                    handle: handle as isize,
                    device,
                })
            })
            .collect();
        displays.sort_by_key(|display| (!display.primary, display.x, display.y));
        displays
    }
}

#[cfg(windows)]
pub fn list() -> Vec<Display> {
    imp::list()
}

#[cfg(not(windows))]
pub fn list() -> Vec<Display> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_those_the_widgets_use() {
        let path = r"\\?\DISPLAY#ACR0B4D#5&2a8c&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        let key = key_of(path);
        assert_eq!(key, "DISPLAY#ACR0B4D#5&2A8C&0&UID4352");
        assert!(is_key(&key));
        for wrong in ["", "ACR0B4D", "DISPLAY#a b", "DISPLAY#a\"b", "DISPLAY#a\\b"] {
            assert!(!is_key(wrong), "{wrong}");
        }
        assert_eq!(number_of(r"\\.\DISPLAY12"), 12);
        let theirs = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/smooth/crates/platform/src/util.rs"
        );
        assert!(std::fs::read_to_string(theirs).unwrap().contains(&key));
    }

    #[test]
    fn reading_them_gives_keys() {
        let displays = list();
        assert!(displays.iter().all(|display| is_key(&display.key)));
        assert!(
            displays
                .first()
                .is_none_or(|first| first.primary && first.width > 0)
        );
    }
}
