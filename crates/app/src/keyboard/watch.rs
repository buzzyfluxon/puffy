// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    KillTimer, MSG, PM_NOREMOVE, PM_REMOVE, PeekMessageW, PostThreadMessageW, RegisterClassW,
    SPI_SETWORKAREA, SetTimer, WM_APP, WM_DISPLAYCHANGE, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

const STOP: u32 = WM_APP + 1;
const CHANGED: u32 = WM_APP + 2;
const FOLLOW: u32 = WM_APP + 3;
const LOOK_MS: u32 = 500;
const SETTLE: Duration = Duration::from_millis(600);

pub struct Watcher {
    thread_id: u32,
}

impl Watcher {
    pub fn start(changed: impl Fn() + Send + 'static) -> Option<Self> {
        let (ready, started) = mpsc::channel();
        std::thread::Builder::new()
            .name("keyboard-screens".to_owned())
            .spawn(move || run(&changed, &ready))
            .ok()?;
        started.recv().ok().map(|thread_id| Self { thread_id })
    }

    pub fn follow(&self, from: Option<isize>) {
        let (on, from) = match from {
            Some(monitor) => (1, monitor),
            None => (0, 0),
        };
        let _ = unsafe { PostThreadMessageW(self.thread_id, FOLLOW, WPARAM(on), LPARAM(from)) };
    }
}

pub fn pointer_monitor() -> Option<isize> {
    let mut at = POINT::default();
    unsafe {
        GetCursorPos(&mut at).ok()?;
        Some(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST).0 as isize)
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.thread_id, STOP, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn notice(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let work_area = message == WM_SETTINGCHANGE && w.0 == SPI_SETWORKAREA.0 as usize;
    if message == WM_DISPLAYCHANGE || work_area {
        let _ = unsafe { PostThreadMessageW(GetCurrentThreadId(), CHANGED, WPARAM(0), LPARAM(0)) };
    }
    unsafe { DefWindowProcW(window, message, w, l) }
}

fn run(changed: &dyn Fn(), ready: &mpsc::Sender<u32>) {
    let class = w!("UtilityKeyboardScreens");
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(notice),
            lpszClassName: class,
            ..Default::default()
        });
    }
    let Ok(window) = (unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
    }) else {
        return;
    };
    let mut message = MSG::default();
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let _ = ready.send(GetCurrentThreadId());
        let mut timer = 0;
        let mut under = 0;
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            match message.message {
                STOP => break,
                FOLLOW => {
                    under = message.lParam.0;
                    if message.wParam.0 == 0 {
                        if timer != 0 {
                            let _ = KillTimer(None, timer);
                            timer = 0;
                        }
                    } else if timer == 0 {
                        timer = SetTimer(None, 0, LOOK_MS, None);
                    }
                }
                WM_TIMER if message.hwnd.is_invalid() => {
                    if let Some(now) = pointer_monitor()
                        && now != under
                    {
                        under = now;
                        changed();
                    }
                }
                CHANGED => {
                    std::thread::sleep(SETTLE);
                    while PeekMessageW(&mut message, None, CHANGED, CHANGED, PM_REMOVE).as_bool() {}
                    changed();
                }
                _ => {
                    DispatchMessageW(&message);
                }
            }
        }
        let _ = DestroyWindow(window);
    }
}
