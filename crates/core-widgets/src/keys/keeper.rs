// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    PM_REMOVE, PeekMessageW, QS_ALLINPUT,
};

use super::{KEEPER, Restarts, SWITCH, win};

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

pub fn run(program: PathBuf, data: PathBuf) {
    if win::message_window(KEEPER, Some(window_proc)).is_none() {
        return;
    }
    let mut restarts = Restarts::default();
    let mut helper: Option<(Child, Instant)> = None;
    loop {
        if let Some((child, since)) = &mut helper
            && let Ok(Some(status)) = child.try_wait()
        {
            let quick = since.elapsed() < Duration::from_secs(2) && wanted(&program, &data);
            if !status.success() || quick {
                restarts.failed(Instant::now());
            }
            helper = None;
        }
        if helper.is_none() && wanted(&program, &data) && restarts.may_start(Instant::now()) {
            helper = start().map(|child| (child, Instant::now()));
            if helper.is_none() {
                restarts.failed(Instant::now());
            }
        }
        let handle: Option<HANDLE> = helper
            .as_ref()
            .map(|(child, _)| child.as_raw_handle().cast());
        unsafe {
            let waited = MsgWaitForMultipleObjectsEx(
                u32::from(handle.is_some()),
                handle.as_ref().map_or(null(), std::ptr::from_ref),
                u32::MAX,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if waited == u32::MAX {
                std::thread::sleep(Duration::from_secs(1));
            }
            let mut message = MSG::default();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
        }
    }
}

fn wanted(program: &Path, data: &Path) -> bool {
    win::widgets(program, data).is_some_and(|(window, pid)| {
        win::wants(window).any() && win::integrity(pid) < win::integrity(std::process::id())
    })
}

fn start() -> Option<Child> {
    let exe = std::env::current_exe().ok()?;
    let mut command = Command::new(&exe);
    if let Some(folder) = exe.parent() {
        command.current_dir(folder);
    }
    command
        .arg(SWITCH)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()
}
