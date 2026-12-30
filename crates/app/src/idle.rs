// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::keyboard::KeyboardStore;
use crate::overlay::OverlayStore;

pub const EVENT: &str = "overlay://idle";
const BACK: Duration = Duration::from_millis(100);
const FILLED: Duration = Duration::from_secs(2);

static AWAY: AtomicBool = AtomicBool::new(false);
static WATCH: Mutex<Option<Sender<Duration>>> = Mutex::new(None);

#[tauri::command]
pub fn overlay_idle() -> bool {
    AWAY.load(Ordering::Relaxed)
}

pub fn sync(app: &AppHandle) {
    let statistics = app
        .try_state::<OverlayStore>()
        .map(|store| store.get())
        .is_some_and(|settings| settings.enabled && settings.hide_idle);
    let keys = app
        .try_state::<KeyboardStore>()
        .map(|store| store.get())
        .is_some_and(|settings| settings.enabled && settings.hide_idle);
    let mut watch = WATCH.lock().unwrap();
    if !statistics && !keys {
        *watch = None;
        return;
    }
    let after = Duration::from_secs(crate::ipc::widgets::idle_after().into());
    if watch.as_ref().is_some_and(|to| to.send(after).is_ok()) {
        return;
    }
    let (to, from) = channel();
    let handle = app.clone();
    let started = std::thread::Builder::new()
        .name("overlay-idle".to_owned())
        .spawn(move || run(&handle, after, &from));
    *watch = started.is_ok().then_some(to);
}

fn run(app: &AppHandle, mut after: Duration, wishes: &Receiver<Duration>) {
    let mut away = false;
    let mut say = |now: bool| {
        if std::mem::replace(&mut away, now) != now {
            AWAY.store(now, Ordering::Relaxed);
            let _ = app.emit(EVENT, now);
        }
    };
    loop {
        let (now, wait) = next(after, quiet_for(), screen_filled);
        say(now);
        match wishes.recv_timeout(wait) {
            Ok(wish) => after = wish,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return say(false),
        }
    }
}

fn next(after: Duration, quiet: Duration, filled: impl Fn() -> bool) -> (bool, Duration) {
    match after.checked_sub(quiet) {
        Some(left) if !left.is_zero() => (false, left + Duration::from_millis(15)),
        _ if filled() => (false, FILLED),
        _ => (true, BACK),
    }
}

#[cfg(windows)]
fn quiet_for() -> Duration {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        if !GetLastInputInfo(&mut last).as_bool() {
            return Duration::ZERO;
        }
        Duration::from_millis(GetTickCount().wrapping_sub(last.dwTime).into())
    }
}
#[cfg(not(windows))]
fn quiet_for() -> Duration {
    Duration::ZERO
}

#[cfg(windows)]
fn screen_filled() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsZoomed, WS_CAPTION,
    };
    unsafe {
        let front = GetForegroundWindow();
        let mut process = 0;
        GetWindowThreadProcessId(front, Some(&mut process));
        if front.is_invalid() || process == std::process::id() {
            return false;
        }
        let mut name = [0u16; 64];
        let length = GetClassNameW(front, &mut name).max(0) as usize;
        let name = String::from_utf16_lossy(&name[..length]);
        if ["Progman", "WorkerW"].contains(&name.as_str()) {
            return false;
        }
        let framed = GetWindowLongW(front, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        let mut window = RECT::default();
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if framed && IsZoomed(front).as_bool()
            || GetWindowRect(front, &mut window).is_err()
            || !GetMonitorInfoW(
                MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
            .as_bool()
        {
            return false;
        }
        let all = monitor.rcMonitor;
        window.left <= all.left
            && window.top <= all.top
            && window.right >= all.right
            && window.bottom >= all.bottom
    }
}
#[cfg(not(windows))]
fn screen_filled() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sleeps_until_the_time_is_up_and_is_back_at_once() {
        let half = Duration::from_secs(30);
        let left = |quiet: u64| next(half, Duration::from_millis(quiet), || false);
        assert_eq!(left(0), (false, Duration::from_millis(30_015)));
        assert_eq!(left(29_000), (false, Duration::from_millis(1_015)));
        assert_eq!(left(30_000), (true, BACK));
        assert_eq!(left(99_000), (true, BACK));
    }

    #[test]
    fn a_game_played_with_a_gamepad_keeps_its_statistics() {
        let quiet = Duration::from_secs(600);
        let after = Duration::from_secs(30);
        assert_eq!(next(after, quiet, || true), (false, FILLED));
        let (away, _) = next(after, Duration::ZERO, || unreachable!());
        assert!(!away);
    }

    #[cfg(windows)]
    #[test]
    fn windows_answers() {
        assert!(quiet_for() < Duration::from_secs(60 * 60 * 24 * 50));
        let _ = screen_filled();
    }
}
