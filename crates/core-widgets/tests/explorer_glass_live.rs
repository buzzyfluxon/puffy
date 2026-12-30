// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

#![cfg(windows)]

mod report;

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use core_widgets::desktop::{Desktop, Mode};
use serde_json::json;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_HWNDNEXT, GWL_EXSTYLE, GetClassNameW, GetLayeredWindowAttributes, GetWindow,
    GetWindowLongPtrW, GetWindowRect, IsWindowVisible, MoveWindow, PostMessageW, SW_MINIMIZE,
    SW_RESTORE, ShowWindowAsync, WM_CLOSE, WS_EX_LAYERED,
};

const NONE: HWND = std::ptr::null_mut();

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let since = Instant::now();
    while !done() {
        assert!(since.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn explorer_window() -> HWND {
    let class: Vec<u16> = "CabinetWClass\0".encode_utf16().collect();
    unsafe { FindWindowExW(NONE, NONE, class.as_ptr(), std::ptr::null()) }
}

fn see_through(window: HWND) -> bool {
    let mut alpha = 255;
    unsafe {
        GetWindowLongPtrW(window, GWL_EXSTYLE) & WS_EX_LAYERED as isize != 0
            && GetLayeredWindowAttributes(
                window,
                std::ptr::null_mut(),
                &mut alpha,
                std::ptr::null_mut(),
            ) != 0
            && (150..255).contains(&alpha)
    }
}

fn sheet(window: HWND) -> Option<HWND> {
    let mut at = window;
    loop {
        at = unsafe { GetWindow(at, GW_HWNDNEXT) };
        if at.is_null() {
            return None;
        }
        if unsafe { IsWindowVisible(at) } != 0 {
            let mut name = [0u16; 64];
            let length = unsafe { GetClassNameW(at, name.as_mut_ptr(), 64) } as usize;
            return (String::from_utf16_lossy(&name[..length]) == "SmoothShell").then_some(at);
        }
    }
}

fn describe(window: HWND) -> String {
    let mut lines = Vec::new();
    let mut at = window;
    let (mut alpha, mut frame) = (0, RECT::default());
    unsafe {
        GetLayeredWindowAttributes(
            window,
            std::ptr::null_mut(),
            &mut alpha,
            std::ptr::null_mut(),
        );
        GetWindowRect(window, &mut frame);
    }
    lines.push(format!(
        "style {:#x}, alpha {alpha}, visible {}, at {},{} to {},{}",
        unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) },
        unsafe { IsWindowVisible(window) },
        frame.left,
        frame.top,
        frame.right,
        frame.bottom
    ));
    while lines.len() < 6 && !at.is_null() {
        at = unsafe { GetWindow(at, GW_HWNDNEXT) };
        if !at.is_null() && unsafe { IsWindowVisible(at) } != 0 {
            let mut name = [0u16; 64];
            let length = unsafe { GetClassNameW(at, name.as_mut_ptr(), 64) } as usize;
            lines.push(String::from_utf16_lossy(&name[..length]));
        }
    }
    lines.join("; ")
}

fn has_glass(window: HWND) -> bool {
    see_through(window) && sheet(window).is_some_and(|sheet| covers(sheet, window))
}

fn wait_for_glass(what: &str, window: HWND) {
    let since = Instant::now();
    while !has_glass(window) {
        assert!(
            since.elapsed() < Duration::from_secs(20),
            "{what}: {}",
            describe(window)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn covers(sheet: HWND, window: HWND) -> bool {
    let (mut a, mut b) = (RECT::default(), RECT::default());
    unsafe {
        GetWindowRect(sheet, &mut a);
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut b).cast(),
            size_of::<RECT>() as u32,
        );
    }
    let near = |a: i32, b: i32| (a - b).abs() <= 2;
    near(a.left, b.left) && near(a.top, b.top) && near(a.right, b.right) && near(a.bottom, b.bottom)
}

#[test]
fn explorer_gets_glass_and_is_put_back() {
    if std::env::var_os("CI").is_none() {
        eprintln!("skipped: this test opens windows and replaces the taskbar, so only on CI");
        return;
    }
    if core_system::os::windows_build().is_none_or(|build| build < 22000) {
        eprintln!("skipped: the glass needs Windows 11");
        return;
    }
    report::failures();
    let (themes, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .unwrap();
    themes.set_value("EnableTransparency", &1u32).unwrap();

    let folder = std::env::temp_dir().join("aio explorer glass");
    std::fs::create_dir_all(&folder).unwrap();
    let program = folder.join(core_widgets::PROGRAM);
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/smooth/target/release/smooth.exe");
    std::fs::copy(built, &program).expect("build vendor/smooth first");
    let desktop = Desktop::new(program).unwrap();
    let glass = |on: bool| {
        let patch = json!({ "glassApps": if on { json!(["explorer"]) } else { json!([]) }, "glass": "live" });
        desktop.configure(patch.as_object().unwrap()).unwrap();
    };

    Command::new("explorer.exe").arg(&folder).status().unwrap();
    wait("File Explorer opens", || {
        let window = explorer_window();
        !window.is_null() && unsafe { IsWindowVisible(window) } != 0
    });
    let window = explorer_window();
    let style = || unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } & WS_EX_LAYERED as isize;
    assert_eq!(style(), 0);

    glass(false);
    desktop.start(Mode::Full).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(style(), 0, "nothing is changed while it is off");

    glass(true);
    wait_for_glass("the window gets glass", window);
    unsafe { MoveWindow(window, 60, 40, 900, 600, 1) };
    wait_for_glass("the glass goes along", window);
    let behind = sheet(window).unwrap();
    unsafe { ShowWindowAsync(window, SW_MINIMIZE) };
    wait("the glass hides with it", || {
        let shown = unsafe { IsWindowVisible(behind) };
        shown == 0
    });
    unsafe { ShowWindowAsync(window, SW_RESTORE) };
    wait_for_glass("and comes back", window);

    unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
    wait("it closes", || explorer_window().is_null());
    wait("its glass goes", || unsafe { IsWindowVisible(behind) } == 0);
    Command::new("explorer.exe").arg(&folder).status().unwrap();
    wait("another opens", || !explorer_window().is_null());
    let window = explorer_window();
    let style = || unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } & WS_EX_LAYERED as isize;
    wait_for_glass("the new one has glass", window);
    std::thread::sleep(Duration::from_secs(2));
    assert!(has_glass(window), "{}", describe(window));

    glass(false);
    wait("switched off", || style() == 0 && sheet(window).is_none());

    glass(true);
    wait("switched on again", || see_through(window));
    let kill = r#"$own = Get-CimInstance Win32_Process -Filter "Name='utility-widgets.exe'" | Where-Object { $_.CommandLine -notmatch '--watch|--guard' }; $own | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }"#;
    let killed = Command::new("powershell")
        .args(["-NoProfile", "-Command", kill])
        .status();
    assert!(killed.unwrap().success());
    wait("the guard puts it back", || style() == 0);

    desktop.stop().unwrap();
    glass(false);
    unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
}
