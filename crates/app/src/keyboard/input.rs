// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, MAPVK_VK_TO_CHAR, MAPVK_VSC_TO_VK_EX, MapVirtualKeyW, VkKeyScanW,
};
use windows::Win32::UI::Input::{
    GetRawInputBuffer, GetRawInputData, GetRegisteredRawInputDevices, HRAWINPUT, RAWINPUTDEVICE,
    RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, HWND_MESSAGE, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, PostThreadMessageW, QS_ALLINPUT,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_INPUT,
};
use windows::core::w;

use super::parse::{
    CAPS_LOCK, Input, MOUSE_LEFT, MOUSE_MIDDLE, MOUSE_RIGHT, MOUSE_X1, MOUSE_X2, NUM_LOCK, PAUSE,
    SCROLL_LOCK, Tracker, for_each_block, read_block,
};

const STOP: u32 = WM_APP + 1;
const BATCH: Duration = Duration::from_millis(8);
const CHECK: Duration = Duration::from_secs(1);
const AFTER_LOCK: Duration = Duration::from_millis(80);
const MOUSE_USAGE: u16 = 2;
const KEYBOARD_USAGE: u16 = 6;

pub struct Listener {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    pub fn start(shown: Vec<u16>, send: impl Fn(Input) + Send + 'static) -> Option<Self> {
        let (ready, started) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("keyboard-overlay".to_owned())
            .spawn(move || run(shown, &send, &ready))
            .ok()?;
        match started.recv() {
            Ok(thread_id) => Some(Self {
                thread_id,
                thread: Some(thread),
            }),
            Err(_) => {
                let _ = thread.join();
                None
            }
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let posted =
            unsafe { PostThreadMessageW(self.thread_id, STOP, WPARAM(0), LPARAM(0)) }.is_ok();
        if posted && let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn registered(usage: u16) -> Option<RAWINPUTDEVICE> {
    let size = size_of::<RAWINPUTDEVICE>() as u32;
    let mut count = 0;
    unsafe { GetRegisteredRawInputDevices(None, &mut count, size) };
    let mut devices = vec![RAWINPUTDEVICE::default(); count as usize];
    let got = unsafe { GetRegisteredRawInputDevices(Some(devices.as_mut_ptr()), &mut count, size) };
    if got == u32::MAX {
        return None;
    }
    devices.truncate(got as usize);
    devices
        .into_iter()
        .find(|device| device.usUsagePage == 1 && device.usUsage == usage)
}

fn register(devices: &[RAWINPUTDEVICE]) -> bool {
    unsafe { RegisterRawInputDevices(devices, size_of::<RAWINPUTDEVICE>() as u32) }.is_ok()
}

fn run(shown: Vec<u16>, send: &dyn Fn(Input), ready: &mpsc::Sender<u32>) {
    let mouse = shown.iter().any(|code| is_mouse(*code));
    let keyboard = shown.iter().any(|code| !is_mouse(*code));
    let usages: Vec<u16> = [(mouse, MOUSE_USAGE), (keyboard, KEYBOARD_USAGE)]
        .into_iter()
        .filter_map(|(wanted, usage)| wanted.then_some(usage))
        .collect();
    let Ok(window) = (unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
    }) else {
        return;
    };
    let before: Vec<Option<RAWINPUTDEVICE>> = usages.iter().map(|u| registered(*u)).collect();
    let ours: Vec<RAWINPUTDEVICE> = usages
        .iter()
        .map(|usage| RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: *usage,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: window,
        })
        .collect();
    if register(&ours) {
        let _ = ready.send(unsafe { GetCurrentThreadId() });
        listen(&mut Tracker::new(shown), send);
        let back: Vec<RAWINPUTDEVICE> = usages
            .iter()
            .zip(before)
            .map(|(usage, before)| {
                before.unwrap_or(RAWINPUTDEVICE {
                    usUsagePage: 1,
                    usUsage: *usage,
                    dwFlags: RIDEV_REMOVE,
                    hwndTarget: HWND::default(),
                })
            })
            .collect();
        register(&back);
    }
    let _ = unsafe { DestroyWindow(window) };
}

fn listen(tracker: &mut Tracker, send: &dyn Fn(Input)) {
    let mut buffer = vec![0u64; 1024];
    let mut checked = Instant::now();
    let mut reread: Option<Instant> = None;
    let locks = tracker.locks().next().is_some();
    read_locks(tracker);
    if let Some(input) = tracker.take() {
        send(input);
    }
    loop {
        let timeout = if reread.is_some() {
            AFTER_LOCK.as_millis() as u32
        } else if tracker.holding() || locks {
            CHECK.as_millis() as u32
        } else {
            u32::MAX
        };
        unsafe {
            MsgWaitForMultipleObjectsEx(None, timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
        std::thread::sleep(BATCH);
        drain(&mut buffer, tracker);
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            match message.message {
                STOP => return,
                WM_INPUT => read_one(HRAWINPUT(message.lParam.0 as _), &mut buffer, tracker),
                _ => {}
            }
            unsafe { DispatchMessageW(&message) };
        }
        let due = reread.is_some_and(|at| Instant::now() >= at);
        if checked.elapsed() >= CHECK {
            if tracker.holding() {
                tracker.release_lost(is_down);
            }
            read_locks(tracker);
            checked = Instant::now();
        }
        if due {
            read_locks(tracker);
            reread = None;
        }
        if let Some(input) = tracker.take() {
            if input.tapped.iter().any(|code| is_lock(*code)) {
                reread = Some(Instant::now() + AFTER_LOCK);
            }
            send(input);
        }
    }
}

fn is_lock(code: u16) -> bool {
    matches!(code, CAPS_LOCK | NUM_LOCK | SCROLL_LOCK)
}

fn read_locks(tracker: &mut Tracker) {
    let codes: Vec<u16> = tracker.locks().collect();
    for code in codes {
        let vk = match code {
            CAPS_LOCK => 0x14,
            NUM_LOCK => 0x90,
            _ => 0x91,
        };
        let on = unsafe {
            GetKeyState(0);
            GetKeyState(vk) & 1 != 0
        };
        tracker.read_lock(code, on);
    }
}

fn bytes(buffer: &[u64]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast(), size_of_val(buffer)) }
}

fn drain(buffer: &mut [u64], tracker: &mut Tracker) {
    let header = size_of::<RAWINPUTHEADER>() as u32;
    loop {
        let mut size = size_of_val(buffer) as u32;
        let count =
            unsafe { GetRawInputBuffer(Some(buffer.as_mut_ptr().cast()), &mut size, header) };
        if count == 0 || count == u32::MAX {
            return;
        }
        for_each_block(bytes(buffer), count as usize, |raw| tracker.apply(raw));
    }
}

fn read_one(input: HRAWINPUT, buffer: &mut [u64], tracker: &mut Tracker) {
    let mut size = size_of_val(buffer) as u32;
    let got = unsafe {
        GetRawInputData(
            input,
            RID_INPUT,
            Some(buffer.as_mut_ptr().cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if got != u32::MAX
        && let Some(raw) = bytes(buffer).get(..got as usize).and_then(read_block)
    {
        tracker.apply(raw);
    }
}

fn is_mouse(code: u16) -> bool {
    code >= MOUSE_LEFT
}

fn virtual_key(code: u16) -> u32 {
    unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VSC_TO_VK_EX) }
}

fn is_down(code: u16) -> bool {
    let numpad = match code {
        0x47 => Some((0x67, 0x24)),
        0x48 => Some((0x68, 0x26)),
        0x49 => Some((0x69, 0x21)),
        0x4B => Some((0x64, 0x25)),
        0x4C => Some((0x65, 0x0C)),
        0x4D => Some((0x66, 0x27)),
        0x4F => Some((0x61, 0x23)),
        0x50 => Some((0x62, 0x28)),
        0x51 => Some((0x63, 0x22)),
        0x52 => Some((0x60, 0x2D)),
        0x53 => Some((0x6E, 0x2E)),
        _ => None,
    };
    let held = |vk: u32| {
        vk != 0 && unsafe { GetAsyncKeyState(vk as i32) } < 0
    };
    match (numpad, code) {
        (Some((digit, other)), _) => held(digit) || held(other),
        (None, MOUSE_LEFT) => held(0x01),
        (None, MOUSE_RIGHT) => held(0x02),
        (None, MOUSE_MIDDLE) => held(0x04),
        (None, MOUSE_X1) => held(0x05),
        (None, MOUSE_X2) => held(0x06),
        (None, PAUSE) => held(0x13) || held(0x03),
        (None, 0xE037) => held(0x2C),
        (None, 0x45) => held(0x90),
        (None, _) => held(virtual_key(code)),
    }
}

pub fn has_alt_gr() -> bool {
    "@\u{20ac}{}[]\\|~\u{b5}\u{b2}\u{a7}\u{df}\u{105}\u{159}\u{142}"
        .encode_utf16()
        .any(|unit| {
            let found = unsafe { VkKeyScanW(unit) };
            found != -1 && (found >> 8) & 6 == 6
        })
}

pub fn key_letter(code: u16) -> Option<String> {
    let vk = virtual_key(code);
    if vk == 0 {
        return None;
    }
    let value = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF;
    char::from_u32(value)
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .map(|c| c.to_uppercase().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "registers Raw Input, which needs a desktop session"]
    fn listens_and_gives_the_registration_back() {
        assert!(registered(KEYBOARD_USAGE).is_none() && registered(MOUSE_USAGE).is_none());
        let listener = Listener::start(vec![0x11], |_| {}).expect("listening");
        assert!(registered(KEYBOARD_USAGE).is_some());
        assert!(registered(MOUSE_USAGE).is_none(), "no mouse shown");
        drop(listener);
        let listener = Listener::start(vec![0x11, MOUSE_LEFT], |_| {}).expect("listening");
        assert!(registered(MOUSE_USAGE).is_some());
        drop(listener);
        assert!(registered(KEYBOARD_USAGE).is_none() && registered(MOUSE_USAGE).is_none());
    }
}
