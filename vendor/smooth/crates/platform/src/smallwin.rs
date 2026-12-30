use crate::util::{hwnd, id};
use smooth_core::placement::Spot;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

pub type Rise = (f32, f32, Box<dyn Fn(f32) -> f32 + Send>);

const FADE: f32 = 0.16;

pub fn screen(monitor: isize) -> Option<((i32, i32, i32, i32), f32)> {
    unsafe {
        let m = HMONITOR(monitor as _);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        Some(((i.rcWork.left, i.rcWork.top, i.rcWork.right, i.rcWork.bottom), x as f32 / 96.0))
    }
}

fn outer(h: isize, seen: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (mut r, mut q) = (RECT::default(), RECT::default());
    let ok = unsafe { GetWindowRect(hwnd(h), &mut r).is_ok() && DwmGetWindowAttribute(hwnd(h), DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_ok() };
    let e = if ok { [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.clamp(0, 32)) } else { [0; 4] };
    (seen.0 - e[0], seen.1 - e[1], seen.2 + e[0] + e[2], seen.3 + e[1] + e[3])
}

pub fn show_at(h: isize, seen: (i32, i32, i32, i32), spring: Option<Rise>) {
    crate::util::thread("small window", move || unsafe {
        let w = hwnd(h);
        if !IsWindow(Some(w)).as_bool() {
            return;
        }
        if IsZoomed(w).as_bool() || IsIconic(w).as_bool() {
            let _ = ShowWindow(w, SW_RESTORE);
        }
        let (x, y, cx, cy) = outer(id(w), seen);
        let style = GetWindowLongPtrW(w, GWL_EXSTYLE);
        let fade = spring.is_some() && style & WS_EX_LAYERED.0 as isize == 0;
        if fade {
            SetWindowLongPtrW(w, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 0, LWA_ALPHA);
        }
        let far = spring.as_ref().map_or(0.0, |s| s.0);
        let _ = SetWindowPos(w, None, x, y + far as i32, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        if let Some((far, time, left)) = spring {
            let start = Instant::now();
            loop {
                let t = start.elapsed().as_secs_f32();
                let end = t >= time.min(1.0);
                let dy = if end { 0 } else { (far * left(t)).round() as i32 };
                let _ = SetWindowPos(w, None, x, y + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                if fade {
                    let _ = SetLayeredWindowAttributes(w, COLORREF(0), (255.0 * (t / FADE).min(1.0)) as u8, LWA_ALPHA);
                }
                if end || !IsWindow(Some(w)).as_bool() {
                    break;
                }
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
        }
        if fade {
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(w, GWL_EXSTYLE, GetWindowLongPtrW(w, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as isize));
        }
    });
}

pub fn frame(h: isize) -> Option<(i32, i32, i32, i32)> {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(hwnd(h), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
            GetWindowRect(hwnd(h), &mut r).ok()?;
        }
    }
    Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
}

pub fn spot(h: isize) -> Option<Spot> {
    unsafe {
        let w = hwnd(h);
        let (style, ex) = (GetWindowLongPtrW(w, GWL_STYLE) as u32, GetWindowLongPtrW(w, GWL_EXSTYLE) as u32);
        if style & WS_THICKFRAME.0 == 0 || style & WS_MAXIMIZEBOX.0 == 0 || ex & WS_EX_TOPMOST.0 != 0 {
            return None;
        }
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let max = IsZoomed(w).as_bool() || IsIconic(w).as_bool() && p.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0;
        let mut r = RECT::default();
        if max || IsIconic(w).as_bool() {
            r = p.rcNormalPosition;
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut i).as_bool() {
                let (dx, dy) = (i.rcWork.left - i.rcMonitor.left, i.rcWork.top - i.rcMonitor.top);
                r = RECT { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy };
            }
        } else {
            GetWindowRect(w, &mut r).ok()?;
        }
        Some(Spot { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top, max })
    }
}

unsafe fn give(h: isize, to: Spot) {
    let w = hwnd(h);
    let r = RECT { left: to.x, top: to.y, right: to.x + to.w, bottom: to.y + to.h };
    let there = to.w > 0 && to.h > 0 && !unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }.is_invalid();
    unsafe {
        if IsZoomed(w).as_bool() {
            let _ = ShowWindow(w, SW_RESTORE);
        }
        if there {
            let _ = SetWindowPos(w, None, to.x, to.y, to.w, to.h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
        if to.max || !there {
            let _ = ShowWindow(w, SW_MAXIMIZE);
        }
    }
}

pub fn put(h: isize, to: Spot) {
    crate::util::thread("window place", move || unsafe {
        std::thread::sleep(Duration::from_millis(60));
        if IsWindow(Some(hwnd(h))).as_bool() && GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 {
            give(h, to);
        }
    });
}

pub fn close_down(h: isize, sink: Option<f32>, home: Option<Spot>) {
    crate::util::thread("small window", move || unsafe {
        let w = hwnd(h);
        if !IsWindow(Some(w)).as_bool() {
            return;
        }
        let close = || {
            let _ = PostMessageW(Some(w), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
        };
        let style = GetWindowLongPtrW(w, GWL_EXSTYLE);
        if style & WS_EX_LAYERED.0 as isize != 0 || IsIconic(w).as_bool() {
            return close();
        }
        let before = spot(h);
        let mut at = RECT::default();
        let _ = GetWindowRect(w, &mut at);
        SetWindowLongPtrW(w, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        if let Some(far) = sink {
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 255, LWA_ALPHA);
            let start = Instant::now();
            loop {
                let t = (start.elapsed().as_secs_f32() / FADE).min(1.0);
                let _ = SetWindowPos(w, None, at.left, at.top + (far * t * t) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                let _ = SetLayeredWindowAttributes(w, COLORREF(0), (255.0 * (1.0 - t)) as u8, LWA_ALPHA);
                if t >= 1.0 || !IsWindow(Some(w)).as_bool() {
                    break;
                }
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
        }
        let _ = SetLayeredWindowAttributes(w, COLORREF(0), 0, LWA_ALPHA);
        if let Some(home) = home {
            give(h, home);
            std::thread::sleep(Duration::from_millis(80));
        }
        close();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(20));
            if !IsWindow(Some(w)).as_bool() || !IsWindowVisible(w).as_bool() {
                return;
            }
        }
        if let Some(before) = before {
            give(h, before);
        }
        let _ = SetLayeredWindowAttributes(w, COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongPtrW(w, GWL_EXSTYLE, style);
    });
}
