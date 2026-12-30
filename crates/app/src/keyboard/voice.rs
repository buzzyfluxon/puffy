// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use serde::Serialize;

pub fn state_of(number: usize) -> Option<u8> {
    u8::try_from(number).ok().filter(|state| *state <= 4)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Voice {
    pub state: u8,
    pub widgets: bool,
}

#[cfg(windows)]
pub use imp::{Listener, widgets_running};

#[cfg(windows)]
mod imp {
    use std::sync::mpsc;
    use std::thread::JoinHandle;

    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
    use windows::Win32::System::Threading::{GetCurrentThreadId, OpenProcess, PROCESS_SYNCHRONIZE};
    use windows::Win32::UI::WindowsAndMessaging::{
        ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
        DispatchMessageW, FindWindowExW, GWLP_USERDATA, GetWindowLongPtrW,
        GetWindowThreadProcessId, HWND_MESSAGE, IsWindow, MSG, MSGFLT_ALLOW, MWMO_INPUTAVAILABLE,
        MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_REMOVE, PeekMessageW, PostMessageW,
        PostThreadMessageW, QS_ALLINPUT, RegisterClassW, RegisterWindowMessageW, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_APP, WNDCLASSW,
    };
    use windows::core::{PCWSTR, w};

    const STOP: u32 = WM_APP + 1;
    const LOOK_MS: u32 = 2_000;

    fn host() -> Option<HWND> {
        let mut after = None;
        loop {
            let window =
                unsafe { FindWindowExW(None, after, w!("SmoothShellHost"), PCWSTR::null()) }
                    .ok()?;
            if unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } == 0 {
                return Some(window);
            }
            after = Some(window);
        }
    }

    pub fn widgets_running() -> bool {
        host().is_some()
    }

    fn ask(message: u32) {
        if let Some(host) = host() {
            let _ = unsafe { PostMessageW(Some(host), message, WPARAM(0), LPARAM(0)) };
        }
    }

    struct Sender {
        window: HWND,
        process: Option<HANDLE>,
    }

    impl Sender {
        fn of(window: HWND) -> Self {
            let mut id = 0;
            unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
            let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) }.ok();
            Self { window, process }
        }
    }

    impl Drop for Sender {
        fn drop(&mut self) {
            if let Some(process) = self.process {
                let _ = unsafe { CloseHandle(process) };
            }
        }
    }

    pub struct Listener {
        thread_id: u32,
        thread: Option<JoinHandle<()>>,
    }

    impl Listener {
        pub fn start(said: impl Fn(u8) + Send + 'static) -> Option<Self> {
            let (ready, started) = mpsc::channel();
            let thread = std::thread::Builder::new()
                .name("keyboard-voice".to_owned())
                .spawn(move || run(&said, &ready))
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

    unsafe extern "system" fn view(
        window: HWND,
        message: u32,
        w: WPARAM,
        l: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        unsafe { DefWindowProcW(window, message, w, l) }
    }

    fn run(said: &dyn Fn(u8), ready: &mpsc::Sender<u32>) {
        let class = w!("UtilityVoiceView");
        let (state_message, ask_message) = unsafe {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(view),
                lpszClassName: class,
                ..Default::default()
            });
            (
                RegisterWindowMessageW(w!("UtilityVoiceState")),
                RegisterWindowMessageW(w!("UtilityVoiceAsk")),
            )
        };
        let Ok(window) = (unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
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
        let mut message = MSG::default();
        unsafe {
            let _ = ChangeWindowMessageFilterEx(window, state_message, MSGFLT_ALLOW, None);
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
            let _ = ready.send(GetCurrentThreadId());
        }
        ask(ask_message);

        let mut state = 0;
        let mut sender: Option<Sender> = None;
        'wait: loop {
            let process: Vec<HANDLE> = sender.iter().filter_map(|s| s.process).collect();
            let timeout = match &sender {
                Some(s) if s.process.is_none() => LOOK_MS,
                _ => u32::MAX,
            };
            let woke = unsafe {
                MsgWaitForMultipleObjectsEx(
                    Some(&process),
                    timeout,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };
            let ended = !process.is_empty() && woke == WAIT_OBJECT_0;
            let gone = sender.as_ref().is_some_and(|s| {
                ended || (s.process.is_none() && !unsafe { IsWindow(Some(s.window)) }.as_bool())
            });
            if gone {
                sender = None;
                state = 0;
                said(0);
            }
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                if message.message == STOP {
                    break 'wait;
                }
                if message.hwnd != window || message.message != state_message {
                    unsafe { DispatchMessageW(&message) };
                    continue;
                }
                let Some(new) = super::state_of(message.wParam.0) else {
                    continue;
                };
                let Some(from) = host() else {
                    continue;
                };
                sender = (new != 0).then(|| Sender::of(from));
                if new != state {
                    state = new;
                    said(new);
                }
            }
        }
        let _ = unsafe { DestroyWindow(window) };
        ask(ask_message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_five_states_are_taken() {
        for number in 0..=4 {
            assert_eq!(state_of(number), Some(number as u8));
        }
        for number in [5, 255, 256, 258, usize::MAX] {
            assert_eq!(state_of(number), None, "{number}");
        }
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "talks to the widgets on a desktop session"]
    fn the_view_comes_and_goes() {
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, HWND_MESSAGE};
        use windows::core::{PCWSTR, w};
        let find = || {
            unsafe {
                FindWindowExW(
                    Some(HWND_MESSAGE),
                    None,
                    w!("UtilityVoiceView"),
                    PCWSTR::null(),
                )
            }
        };
        let listener = Listener::start(|_| {}).expect("listening");
        assert!(find().is_ok());
        drop(listener);
        assert!(find().is_err());
    }
}
