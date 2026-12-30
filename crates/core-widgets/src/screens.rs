// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub key: String,
    pub number: u32,
    pub name: String,
    pub primary: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub work: [i32; 4],
    pub dpi: u32,
    pub taskbar: bool,
}

pub(crate) use core_system::displays::is_key;

#[cfg(windows)]
mod imp {
    use super::Screen;
    use core_system::displays;
    use windows_sys::Win32::Graphics::Gdi::{
        HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromWindow,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowExW;
    use windows_sys::w;

    fn second_taskbars() -> Vec<HMONITOR> {
        let mut out = Vec::new();
        let mut window = std::ptr::null_mut();
        loop {
            unsafe {
                window = FindWindowExW(
                    std::ptr::null_mut(),
                    window,
                    w!("Shell_SecondaryTrayWnd"),
                    std::ptr::null(),
                );
                if window.is_null() {
                    return out;
                }
                out.push(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST));
            }
        }
    }

    pub fn list() -> Vec<Screen> {
        let taskbars = second_taskbars();
        displays::list()
            .into_iter()
            .map(|display| Screen {
                taskbar: display.primary || taskbars.contains(&(display.handle as HMONITOR)),
                key: display.key,
                number: display.number,
                name: display.name,
                primary: display.primary,
                x: display.x,
                y: display.y,
                width: display.width,
                height: display.height,
                work: display.work,
                dpi: display.dpi,
            })
            .collect()
    }
}

#[cfg(windows)]
pub fn list() -> Vec<Screen> {
    imp::list()
}

#[cfg(not(windows))]
pub fn list() -> Vec<Screen> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_screen_comes_first() {
        let screens = list();
        println!("{screens:#?}");
        if let Some(first) = screens.first() {
            assert!(first.primary && first.taskbar && first.width > 0);
            assert!(first.work[2] > 0 && first.work[2] <= first.width);
            assert!(
                screens
                    .iter()
                    .all(|screen| (96..=960).contains(&screen.dpi))
            );
            assert!(screens.iter().all(|screen| is_key(&screen.key)));
        }
    }
}
