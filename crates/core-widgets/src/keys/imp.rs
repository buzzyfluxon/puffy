// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::cell::RefCell;
use std::path::Path;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
    KEYEVENTF_KEYUP, LASTINPUTINFO, SendInput, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::filter::{Filter, Held, Wants, is_alt};
use super::win::{self, Owned, SECURITY_MEDIUM, integrity, pid_of, wide};
use super::{Answer, HELPER, Limits, Passed, is_full_screen};

const GIVE_UP: u8 = 3;
const REQUEST_TIME: Duration = Duration::from_millis(1500);
const SETTLED: Duration = Duration::from_millis(1500);
const GUARD: Duration = Duration::from_secs(3);
const MARK: usize = 0x534d_4f4f;
const NOTHING: u16 = 0xE8;

struct Front {
    window: HWND,
    full_screen: bool,
    moves: HWINEVENTHOOK,
}

struct Helper {
    app: u32,
    integrity: u32,
    limits: Limits,
    widgets: HWND,
    widgets_pid: u32,
    widgets_integrity: u32,
    key_message: u32,
    taken_message: u32,
    ask_message: u32,
    front: Option<Front>,
    hook: HHOOK,
    again: Option<Instant>,
    input: u32,
    filter: Filter,
    unanswered: u8,
    last: u32,
    handed: Option<Instant>,
    look: bool,
    came: bool,
}

thread_local! {
    static STATE: RefCell<Option<Helper>> = const { RefCell::new(None) };
}

fn with<T>(work: impl FnOnce(&mut Helper) -> T) -> Option<T> {
    STATE.with(|state| Some(work(state.try_borrow_mut().ok()?.as_mut()?)))
}

pub fn run(program: &Path, data: &Path) -> Option<()> {
    let (app, app_process) = win::app_that_started_us()?;
    let Some((widgets, widgets_pid)) = win::widgets(program, data) else {
        return Some(());
    };
    let widgets_process = win::open_to_wait(widgets_pid)?;
    let message = |name| unsafe { RegisterWindowMessageW(wide(name).as_ptr()) };
    let helper = Helper {
        app,
        integrity: integrity(unsafe { GetCurrentProcessId() })?,
        limits: Limits::new(core_system::os::low_level_hooks_timeout()),
        widgets,
        widgets_pid,
        widgets_integrity: integrity(widgets_pid)?,
        key_message: message("SmoothShellKey"),
        taken_message: message("SmoothShellKeyTaken"),
        ask_message: win::ask_message(),
        front: None,
        hook: null_mut(),
        again: None,
        input: 0,
        filter: Filter::default(),
        unanswered: 0,
        last: 0,
        handed: None,
        look: true,
        came: true,
    };
    if helper.key_message == 0 || helper.taken_message == 0 || helper.ask_message == 0 {
        return None;
    }
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    STATE.set(Some(helper));
    win::message_window(HELPER, Some(window_proc))?;
    for event in [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_DESKTOPSWITCH] {
        unsafe {
            SetWinEventHook(
                event,
                event,
                null_mut(),
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
        }
    }
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    listen(&app_process, &widgets_process);
    with(Helper::unhook);
    Some(())
}

fn listen(app: &Owned, widgets: &Owned) {
    let ends: [HANDLE; 2] = [app.0, widgets.0];
    while with(Helper::settle).unwrap_or(false) {
        let pause = with(|helper| helper.pause()).unwrap_or(u32::MAX);
        unsafe {
            let waited = MsgWaitForMultipleObjectsEx(
                2,
                ends.as_ptr(),
                pause,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if waited < 2 || waited == u32::MAX {
                return;
            }
            let mut message = MSG::default();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let asked = with(|helper| message == helper.ask_message).unwrap_or(false);
    if !asked {
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    }
    if wparam == 0 {
        with(|helper| helper.look = true);
        return 0;
    }
    let target = wparam as HWND;
    let allowed = with(|helper| helper.may_bring_forward(target)).unwrap_or(false);
    (allowed && bring_forward(target)).into()
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    with(|helper| match event {
        EVENT_OBJECT_LOCATIONCHANGE => {
            let front = helper.front.as_ref().filter(|front| {
                object == OBJID_WINDOW
                    && front.window == window
                    && front.full_screen != full_screen(window)
            });
            helper.look |= front.is_some();
        }
        EVENT_SYSTEM_DESKTOPSWITCH => {
            helper.filter = Filter::default();
            helper.look = true;
        }
        _ => {
            helper.unanswered = 0;
            (helper.look, helper.came) = (true, true);
        }
    });
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let event = &*(lparam as *const KBDLLHOOKSTRUCT);
            let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if event.dwExtraInfo != MARK
                && let Some(answer) = with(|helper| helper.key(event, down)).flatten()
            {
                if answer.mask {
                    press_nothing();
                }
                if answer.swallow {
                    return 1;
                }
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }
}

impl Helper {
    fn settle(&mut self) -> bool {
        if std::mem::take(&mut self.look) {
            if pid_of(self.widgets) != self.widgets_pid || !win::wants(self.widgets).any() {
                return false;
            }
            self.look();
        }
        if self.again.is_some_and(|time| Instant::now() >= time) {
            self.again = (!self.hook.is_null()).then(|| Instant::now() + GUARD);
            let input = last_input();
            if self.again.is_some() && std::mem::replace(&mut self.input, input) != input {
                self.arm();
            }
        }
        true
    }

    fn pause(&self) -> u32 {
        self.again.map_or(u32::MAX, |time| {
            let left = time.saturating_duration_since(Instant::now());
            left.as_millis() as u32 + 1
        })
    }

    fn look(&mut self) {
        let window = unsafe { GetForegroundWindow() };
        let needed = self.unanswered < GIVE_UP && self.is_above_widgets(window);
        self.watch(needed.then_some(window));
        let wants = win::wants(self.widgets);
        let on = self
            .front
            .as_ref()
            .is_some_and(|front| !front.full_screen || wants.in_full_screen().any());
        let came = std::mem::take(&mut self.came);
        if !on {
            self.again = None;
            self.unhook();
        } else if self.hook.is_null() || came {
            if self.hook.is_null() {
                self.filter = Filter::default();
            }
            self.arm();
            self.input = 0;
            self.again = Some(Instant::now() + SETTLED);
        }
    }

    fn arm(&mut self) {
        unsafe {
            let new = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), null_mut(), 0);
            if !new.is_null() {
                self.unhook();
                self.hook = new;
            }
        }
    }

    fn unhook(&mut self) {
        if !self.hook.is_null() {
            unsafe { UnhookWindowsHookEx(self.hook) };
            self.hook = null_mut();
        }
    }

    fn watch(&mut self, window: Option<HWND>) {
        if let (Some(front), Some(window)) = (&mut self.front, window)
            && front.window == window
        {
            front.full_screen = !front.moves.is_null() && full_screen(window);
            return;
        }
        if let Some(old) = self.front.take()
            && !old.moves.is_null()
        {
            unsafe { UnhookWinEvent(old.moves) };
        }
        self.front = window.map(|window| unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(window, &mut pid);
            let app = pid == self.app;
            let moves = if app {
                null_mut()
            } else {
                SetWinEventHook(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    null_mut(),
                    Some(on_event),
                    pid,
                    thread,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            Front {
                window,
                full_screen: !app && full_screen(window),
                moves,
            }
        });
    }

    fn is_above_widgets(&self, window: HWND) -> bool {
        integrity(pid_of(window)).is_some_and(|of_window| {
            of_window > self.widgets_integrity
                && of_window > SECURITY_MEDIUM
                && of_window <= self.integrity
        })
    }

    fn key(&mut self, event: &KBDLLHOOKSTRUCT, down: bool) -> Option<Answer> {
        let since = Instant::now();
        let front = self.front.as_ref()?;
        if unsafe { GetForegroundWindow() } != front.window {
            return None;
        }
        let key = u8::try_from(event.vkCode).ok()?;
        let held = Held {
            win: is_down(VK_LWIN) || is_down(VK_RWIN),
            alt: is_down(VK_MENU),
            shift: is_down(VK_SHIFT),
            ctrl: is_down(VK_CONTROL),
        };
        let mut wants = win::wants(self.widgets);
        if !wants.any() {
            self.look = true;
        }
        if front.full_screen {
            wants = wants.in_full_screen();
        }
        let found = self.filter.look(key, down, held, wants, event.time)?;
        self.last = self.last.wrapping_add(1);
        let injected = event.flags & LLKHF_INJECTED != 0;
        let answer = self.ask(Passed {
            key,
            down,
            again: found.again,
            injected,
            held,
            time: event.time,
            number: self.last,
        });
        let waited = if injected {
            0
        } else {
            unsafe { GetTickCount() }.wrapping_sub(event.time)
        };
        let in_time = !self
            .limits
            .is_late(waited.max(since.elapsed().as_millis() as u32));
        if let Some(answer) = answer.filter(|_| in_time)
            && self.confirm()
        {
            self.handed = Some(Instant::now());
            return Some(answer);
        }
        self.missed(key, down, wants)
    }

    fn ask(&mut self, passed: Passed) -> Option<Answer> {
        let (wparam, lparam) = passed.pack();
        let mut bits = 0;
        let sent = unsafe {
            SendMessageTimeoutW(
                self.widgets,
                self.key_message,
                wparam,
                lparam,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                self.limits.patience,
                &mut bits,
            )
        };
        let answer = Answer::from_bits(bits).filter(|_| sent != 0);
        if answer.is_some() {
            self.unanswered = 0;
        } else {
            self.unanswered += 1;
            self.look |= self.unanswered >= GIVE_UP;
        }
        answer
    }

    fn confirm(&self) -> bool {
        unsafe { SendNotifyMessageW(self.widgets, self.taken_message, self.last as WPARAM, 0) != 0 }
    }

    fn missed(&mut self, key: u8, down: bool, wants: Wants) -> Option<Answer> {
        if is_alt(key) {
            self.confirm();
            return None;
        }
        if self.filter.belongs_to_switcher(key, wants) {
            return Some(Answer {
                swallow: true,
                mask: false,
            });
        }
        self.filter.lost(key, down);
        None
    }

    fn may_bring_forward(&self, target: HWND) -> bool {
        let recent = self
            .handed
            .is_some_and(|time| time.elapsed() < REQUEST_TIME);
        let front = self.front.as_ref().map(|front| front.window);
        unsafe {
            recent
                && front == Some(GetForegroundWindow())
                && IsWindowVisible(target) != 0
                && GetAncestor(target, GA_ROOT) == target
        }
    }
}

fn bring_forward(target: HWND) -> bool {
    unsafe {
        let nothing = INPUT {
            r#type: INPUT_MOUSE,
            ..Default::default()
        };
        SendInput(1, &nothing, size_of::<INPUT>() as i32);
        let above = integrity(pid_of(target)).is_none_or(|level| level > SECURITY_MEDIUM);
        if above && IsIconic(target) != 0 {
            ShowWindowAsync(target, SW_RESTORE);
        }
        SetForegroundWindow(target) != 0
    }
}

fn full_screen(window: HWND) -> bool {
    unsafe {
        let (mut place, mut info) = (
            RECT::default(),
            MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            },
        );
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        if GetWindowRect(window, &mut place) == 0 || GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        let framed = style & WS_THICKFRAME != 0 || style & WS_CAPTION == WS_CAPTION;
        let edges = |r: RECT| [r.left, r.top, r.right, r.bottom];
        is_full_screen(
            edges(place),
            edges(info.rcMonitor),
            framed,
            style & WS_POPUP != 0,
            IsZoomed(window) != 0,
        )
    }
}

fn is_down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key.into()) < 0 }
}

fn last_input() -> u32 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe { GetLastInputInfo(&mut info) };
    info.dwTime
}

fn press_nothing() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: NOTHING,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MARK,
            },
        },
    };
    let keys = [key(0), key(KEYEVENTF_KEYUP)];
    unsafe { SendInput(2, keys.as_ptr(), size_of::<INPUT>() as i32) };
}
