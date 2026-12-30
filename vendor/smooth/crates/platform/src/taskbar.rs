use crate::util::data_dir;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn note() -> PathBuf {
    data_dir().join("taskbar.txt")
}

pub fn explorer_bars() -> Vec<HWND> {
    let mut out = vec![];
    unsafe {
        for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            let mut after = None;
            while let Ok(h) = FindWindowExW(None, after, class, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid != GetCurrentProcessId() && crate::util::process_path(pid).is_some_and(|p| p.to_lowercase().ends_with("\\explorer.exe")) {
                    out.push(h);
                }
                after = Some(h);
            }
        }
    }
    out
}

const RUN: usize = 401;
const SHOW_DESKTOP: usize = 407;

fn command(bar: HWND, id: usize) -> bool {
    unsafe { PostMessageW(Some(bar), WM_COMMAND, WPARAM(id), LPARAM(0)).is_ok() }
}
pub fn toggle_desktop() -> bool {
    explorer_bars().first().is_some_and(|b| command(*b, SHOW_DESKTOP))
}
pub fn run_dialog() -> bool {
    let Some(bar) = explorer_bars().first().copied() else { return false };
    let mut explorer = 0;
    unsafe { GetWindowThreadProcessId(bar, Some(&mut explorer)) };
    let dialogs = || {
        let (mut out, mut after) = (vec![], None);
        while let Ok(h) = unsafe { FindWindowExW(None, after, w!("#32770"), None) } {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid == explorer && unsafe { IsWindowVisible(h) }.as_bool() {
                out.push(h);
            }
            after = Some(h);
        }
        out
    };
    let before = dialogs();
    if !command(bar, RUN) {
        return false;
    }
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(20));
        if let Some(h) = dialogs().into_iter().find(|h| !before.contains(h)) {
            crate::util::foreground(h);
            return true;
        }
    }
    false
}

fn data(h: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() }
}
fn set_state(state: u32) {
    if let Some(h) = explorer_bars().first() {
        let mut d = data(*h);
        d.lParam = LPARAM(state as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    }
}

fn ask(what: impl FnOnce() + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    static ASKER: OnceLock<Sender<Job>> = OnceLock::new();
    let asker = ASKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        crate::util::thread("taskbar", move || rx.into_iter().for_each(|job| job()));
        tx
    });
    let _ = asker.send(Box::new(what));
}
pub fn finish(time: Duration) -> bool {
    let (tx, rx) = channel();
    ask(move || {
        let _ = tx.send(());
    });
    let since = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(()) => return true,
            Err(RecvTimeoutError::Timeout) if since.elapsed() < time => unsafe {
                let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
            },
            Err(_) => return false,
        }
    }
}

static LEFT_ALONE: Mutex<Vec<isize>> = Mutex::new(vec![]);

fn screen_of(h: HWND) -> isize {
    let mut r = RECT::default();
    if unsafe { GetWindowRect(h, &mut r) }.is_ok() {
        if let Some(id) = own_screen(r, &crate::util::monitors()) {
            return id;
        }
    }
    unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }.0 as isize
}
fn own_screen(r: RECT, all: &[crate::util::Monitor]) -> Option<isize> {
    let part = |m: &crate::util::Monitor| {
        let (w, h) = (r.right.min(m.x + m.w) - r.left.max(m.x), r.bottom.min(m.y + m.h) - r.top.max(m.y));
        (w > 0 && h > 0).then(|| (w as i64 * h as i64, m.id))
    };
    all.iter().filter_map(part).min().map(|p| p.1)
}
fn left_alone(h: HWND) -> bool {
    let monitor = screen_of(h);
    LEFT_ALONE.lock().unwrap_or_else(|e| e.into_inner()).contains(&monitor)
}
pub fn shared() -> bool {
    !LEFT_ALONE.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
}
pub fn leave(monitors: Vec<isize>) {
    let mut now = LEFT_ALONE.lock().unwrap_or_else(|e| e.into_inner());
    if *now == monitors {
        return;
    }
    *now = monitors;
    drop(now);
    if !hidden() || RETURNED.load(SeqCst) {
        return;
    }
    for h in explorer_bars().into_iter().filter(|h| left_alone(*h)) {
        unsafe {
            let _ = ShowWindowAsync(h, SW_SHOWNA);
        }
    }
    cover_again();
}
static NEEDS_PLACE: AtomicBool = AtomicBool::new(false);
static TOLD: Mutex<Option<(u32, u32)>> = Mutex::new(None);

fn told() -> std::sync::MutexGuard<'static, Option<(u32, u32)>> {
    TOLD.lock().unwrap_or_else(|e| e.into_inner())
}
fn explorer() -> u32 {
    let mut pid = 0;
    if let Some(h) = explorer_bars().first() {
        unsafe { GetWindowThreadProcessId(*h, Some(&mut pid)) };
    }
    pid
}
fn stays() -> PathBuf {
    data_dir().join("taskbar-stays.txt")
}
fn hides_itself(state: u32) -> bool {
    state & ABS_AUTOHIDE != 0
}
fn state() -> Option<u32> {
    let there = || !explorer_bars().is_empty() && unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut data(HWND::default())) } != 0;
    if !there() {
        return None;
    }
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(HWND::default())) } as u32;
    there().then_some(state)
}
fn before() -> Option<u32> {
    std::fs::read_to_string(note()).ok()?.trim().parse().ok()
}
fn wanted() -> u32 {
    state_for(shared() || !NEEDS_PLACE.load(SeqCst) || stays().exists(), before())
}
fn state_for(as_it_was: bool, before: Option<u32>) -> u32 {
    if as_it_was {
        before.unwrap_or(ABS_ALWAYSONTOP)
    } else {
        ABS_AUTOHIDE
    }
}
fn listen() {
    let (Some((told, who)), Some(now)) = (*told(), state()) else { return };
    if hides_itself(told) == hides_itself(now) || who != explorer() {
        return;
    }
    let _ = smooth_core::store::write_atomic(&note(), now.to_string().as_bytes());
    let _ = if hides_itself(now) { std::fs::remove_file(stays()) } else { std::fs::write(stays(), "") };
    *self::told() = Some((now, who));
}
fn tell(want: u32) -> bool {
    if state().is_none_or(|now| hides_itself(now) != hides_itself(want)) {
        set_state(want);
    }
    let done = state().is_some_and(|now| hides_itself(now) == hides_itself(want));
    *told() = done.then(|| (want, explorer()));
    done
}
pub fn needs_place(yes: bool) -> bool {
    NEEDS_PLACE.swap(yes, SeqCst) != yes
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub side: Side,
    pub thick: i32,
    pub on_it: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}
fn place_in(r: RECT, m: &crate::util::Monitor) -> Option<Place> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    let inside = |from: i32, to: i32, a: i32, b: i32| (to.min(b) - from.max(a)).max(0);
    let (across, down) = (inside(r.left, r.right, m.x, m.x + m.w), inside(r.top, r.bottom, m.y, m.y + m.h));
    let (side, thick, seen) = if w >= h {
        (if r.top + h / 2 < m.y + m.h / 2 { Side::Top } else { Side::Bottom }, h, down)
    } else {
        (if r.left + w / 2 < m.x + m.w / 2 { Side::Left } else { Side::Right }, w, across)
    };
    Some(Place { side, thick, on_it: seen * 2 > thick })
}
pub fn place(m: &crate::util::Monitor) -> Option<Place> {
    explorer_bars().into_iter().find_map(|h| {
        let mut r = RECT::default();
        let here = screen_of(h) == m.id && unsafe { GetWindowRect(h, &mut r) }.is_ok();
        here.then(|| place_in(r, m)).flatten()
    })
}
pub fn covers(place: Option<Place>, top: bool, height: i32) -> bool {
    place.is_none_or(|p| p.side == if top { Side::Top } else { Side::Bottom } && height + 2 >= p.thick)
}
pub fn kept(place: Option<Place>, top: bool) -> i32 {
    place.filter(|p| p.on_it && p.side == if top { Side::Top } else { Side::Bottom }).map_or(0, |p| p.thick)
}

static RETURNED: AtomicBool = AtomicBool::new(false);

pub fn hidden() -> bool {
    note().exists()
}
pub fn hide() {
    ask(|| {
        if !hidden() {
            let ask = |n: u32| {
                std::thread::sleep(Duration::from_millis(if n == 0 { 0 } else { 200 }));
                state()
            };
            let now = (0..8).find_map(ask).unwrap_or(ABS_ALWAYSONTOP);
            if smooth_core::store::write_atomic(&note(), now.to_string().as_bytes()).is_err() {
                return;
            }
        }
        RETURNED.store(false, SeqCst);
        cover();
        listen();
        tell(wanted());
        cover();
    });
}
pub fn cover() {
    static OURS: Mutex<Vec<isize>> = Mutex::new(vec![]);
    if RETURNED.load(SeqCst) || !hidden() {
        return;
    }
    let mut ours = OURS.lock().unwrap_or_else(|e| e.into_inner());
    for h in explorer_bars() {
        let known = ours.iter().position(|o| *o == h.0 as isize);
        if left_alone(h) {
            if let Some(i) = known {
                ours.swap_remove(i);
                unsafe {
                    let _ = ShowWindowAsync(h, SW_SHOWNA);
                }
            }
            continue;
        }
        unsafe {
            if IsWindowVisible(h).as_bool() {
                if known.is_none() {
                    ours.push(h.0 as isize);
                }
                let _ = ShowWindowAsync(h, SW_HIDE);
            }
        }
    }
}
pub fn forget_told() {
    ask(|| *told() = None);
}
pub fn cover_again() {
    cover();
    ask(|| {
        if !RETURNED.load(SeqCst) && hidden() {
            listen();
            tell(wanted());
            cover();
        }
    });
}
pub fn give_back(time: Duration) {
    ask(restore);
    if !time.is_zero() {
        finish(time);
    }
}
pub fn restore() {
    let Ok(t) = std::fs::read_to_string(note()) else { return };
    let bars = explorer_bars();
    if bars.is_empty() {
        return;
    }
    RETURNED.store(true, SeqCst);
    let show = || {
        for h in &bars {
            unsafe {
                let _ = ShowWindowAsync(*h, SW_SHOWNA);
            }
        }
    };
    show();
    listen();
    let want = before().or_else(|| t.trim().parse().ok()).unwrap_or(ABS_ALWAYSONTOP);
    let done = (0..5).any(|n| {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(100));
        }
        tell(want)
    });
    *told() = None;
    if !done && !hides_itself(want) {
        return show();
    }
    let _ = std::fs::remove_file(note());
    show();
}

pub fn settle() {
    let stuck = || unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        explorer_bars().into_iter().any(|h| {
            let mut r = RECT::default();
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let ok = IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool();
            let s = m.rcMonitor;
            let inside = (r.right.min(s.right) - r.left.max(s.left)).max(0) * (r.bottom.min(s.bottom) - r.top.max(s.top)).max(0);
            ok && inside * 2 > (r.right - r.left) * (r.bottom - r.top) && !PtInRect(&r, p).as_bool()
        })
    };
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(HWND::default())) } as u32;
    if state & ABS_AUTOHIDE != 0 && !hidden() && stuck() {
        set_state(ABS_ALWAYSONTOP);
        set_state(state);
    }
}

pub fn strip_rect(m: &crate::util::Monitor, top: bool, height: i32) -> RECT {
    let h = height.max(0);
    let (from, to) = if top { (m.y, m.y + h) } else { (m.y + m.h - h, m.y + m.h) };
    RECT { left: m.x, top: from, right: m.x + m.w, bottom: to }
}

pub fn taken(work: (i32, i32, i32, i32), m: &crate::util::Monitor, top: bool) -> i32 {
    if top {
        work.1 - m.y
    } else {
        m.y + m.h - work.3
    }
}
pub fn strip_height(asked: i32, wanted: i32, taken: i32, kept: i32) -> i32 {
    if taken < wanted {
        return wanted.max(1);
    }
    let less = (wanted - kept).max(1);
    if asked > less && taken >= wanted + kept - 2 {
        less
    } else {
        asked
    }
}

pub fn strip_uncovered(work: (i32, i32, i32, i32), m: &crate::util::Monitor, top: bool, height: i32) -> bool {
    if height <= 0 {
        return false;
    }
    if top {
        work.1 < m.y + height
    } else {
        work.3 > m.y + m.h - height
    }
}

pub fn work_area(monitor: isize) -> Option<(i32, i32, i32, i32)> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(monitor as _), &mut info).as_bool() }.then(|| {
        let r = info.rcWork;
        (r.left, r.top, r.right, r.bottom)
    })
}

pub struct Strip {
    hwnd: isize,
}
impl Strip {
    pub fn new(hwnd: isize, message: u32) -> Strip {
        ask(move || {
            let mut d = data(crate::util::hwnd(hwnd));
            d.uCallbackMessage = message;
            unsafe { SHAppBarMessage(ABM_NEW, &mut d) };
        });
        Strip { hwnd }
    }
    pub fn set(&self, m: &crate::util::Monitor, top: bool, height: i32) {
        let rc = strip_rect(m, top, height);
        let edge = if top { ABE_TOP } else { ABE_BOTTOM };
        let hwnd = self.hwnd;
        ask(move || {
            let mut d = data(crate::util::hwnd(hwnd));
            d.uEdge = edge;
            d.rc = rc;
            unsafe { SHAppBarMessage(ABM_SETPOS, &mut d) };
        });
    }
}
impl Drop for Strip {
    fn drop(&mut self) {
        let h = self.hwnd;
        ask(move || {
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data(crate::util::hwnd(h))) };
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "shows the real desktop twice, run with Smooth replacing the taskbar"]
    fn show_desktop_minimizes_and_restores_a_window() {
        unsafe {
            let h = CreateWindowExW(WS_EX_APPWINDOW, w!("STATIC"), w!("Smooth test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 80, 80, 240, 100, None, None, None, None).unwrap();
            let settle = || {
                let until = Instant::now() + Duration::from_millis(800);
                while Instant::now() < until {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&msg);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            };
            settle();
            for minimized in [true, false] {
                assert!(toggle_desktop());
                settle();
                assert_eq!(IsIconic(h).as_bool(), minimized);
            }
            DestroyWindow(h).unwrap();
        }
    }

    #[test]
    fn strip_rect_and_work_area_check_top_and_bottom() {
        let m = crate::util::Monitor { id: 1, name: String::new(), x: -1920, y: 120, w: 1920, h: 1200, scale: 1.0, primary: false };
        let bottom = strip_rect(&m, false, 60);
        assert_eq!((bottom.left, bottom.top, bottom.right, bottom.bottom), (-1920, 1260, 0, 1320));
        let top = strip_rect(&m, true, 60);
        assert_eq!((top.left, top.top, top.right, top.bottom), (-1920, 120, 0, 180));

        assert!(strip_uncovered((-1920, 120, 0, 1320), &m, false, 60));
        assert!(strip_uncovered((-1920, 120, 0, 1320), &m, true, 60));
        assert!(!strip_uncovered((-1920, 120, 0, 1260), &m, false, 60));
        assert!(!strip_uncovered((-1920, 120, 0, 1200), &m, false, 60));
        assert!(!strip_uncovered((-1920, 180, 0, 1320), &m, true, 60));
        assert!(!strip_uncovered((-1920, 220, 0, 1320), &m, true, 60));
        assert!(!strip_uncovered((-1920, 120, 0, 1320), &m, false, 0));
    }
    #[test]
    fn a_screen_without_our_bar_keeps_the_taskbar_as_it_was() {
        assert_eq!(state_for(false, Some(ABS_ALWAYSONTOP)), ABS_AUTOHIDE);
        assert_eq!(state_for(true, Some(ABS_ALWAYSONTOP)), ABS_ALWAYSONTOP);
        assert_eq!(state_for(true, Some(ABS_AUTOHIDE)), ABS_AUTOHIDE, "the user had it that way");
        assert_eq!(state_for(true, None), ABS_ALWAYSONTOP);
    }
    #[test]
    fn a_strip_makes_up_for_the_taskbar_behind_it() {
        let m = crate::util::Monitor { id: 1, name: String::new(), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: true };
        assert_eq!(taken((0, 0, 1920, 1022), &m, false), 58);
        assert_eq!(taken((0, 40, 1920, 1080), &m, true), 40);
        assert_eq!(strip_height(58, 58, 58, 0), 58);
        assert_eq!(strip_height(58, 58, 106, 48), 10);
        assert_eq!(strip_height(10, 58, 58, 48), 10, "and that is it");
        assert_eq!(strip_height(10, 58, 10, 48), 58);
        assert_eq!(strip_height(58, 58, 58, 48), 58, "it does not keep the place it seems to have");
        assert_eq!(strip_height(58, 40, 96, 48), 1, "never nothing");
        assert_eq!(strip_height(10, 58, 158, 48), 10);
        assert_eq!(strip_height(58, 58, 158, 0), 58);
    }
    #[test]
    fn a_taskbar_out_of_sight_belongs_to_the_screen_with_its_edge() {
        let screen = |id, y| crate::util::Monitor { id, name: String::new(), x: 0, y, w: 1920, h: 1080, scale: 1.0, primary: id == 1 };
        let all = [screen(1, 0), screen(2, 1080)];
        let at = |top, bottom| own_screen(RECT { left: 0, top, right: 1920, bottom }, &all);
        assert_eq!(at(1032, 1080), Some(1));
        assert_eq!(at(1078, 1126), Some(1), "hidden below the upper screen");
        assert_eq!(at(1034, 1082), Some(2), "hidden above the lower screen");
        assert_eq!(at(2158, 2206), Some(2));
        assert_eq!(at(5000, 5048), None);
    }
    #[test]
    fn knows_where_the_taskbar_is() {
        let m = crate::util::Monitor { id: 1, name: String::new(), x: 1920, y: 0, w: 1920, h: 1080, scale: 1.0, primary: false };
        let at = |left, top, right, bottom| place_in(RECT { left, top, right, bottom }, &m);
        let below = at(1920, 1032, 3840, 1080);
        assert_eq!(below, Some(Place { side: Side::Bottom, thick: 48, on_it: true }));
        let away = at(1920, 1078, 3840, 1126);
        assert_eq!(away, Some(Place { side: Side::Bottom, thick: 48, on_it: false }));
        assert_eq!(at(1920, 0, 3840, 48).unwrap().side, Side::Top);
        assert_eq!(at(1920, 0, 1984, 1080).unwrap().side, Side::Left);
        assert_eq!(at(3776, 0, 3840, 1080).unwrap().side, Side::Right);
        assert_eq!(at(0, 0, 0, 0), None);

        assert!(covers(below, false, 58) && covers(None, true, 58));
        assert!(!covers(below, true, 58), "the bar is at the other edge");
        assert!(!covers(below, false, 40), "the bar is lower");
        assert!(!covers(below, false, 0), "the bar does not keep its place");
        assert_eq!((kept(below, false), kept(below, true), kept(away, false), kept(None, false)), (48, 0, 0, 0));
    }
    #[test]
    #[ignore = "opens a window of Windows for a moment"]
    fn the_run_window_comes_to_the_front() {
        assert!(run_dialog());
        std::thread::sleep(Duration::from_millis(200));
        unsafe {
            let h = GetForegroundWindow();
            let mut name = [0; 20];
            let n = GetClassNameW(h, &mut name) as usize;
            assert_eq!(String::from_utf16_lossy(&name[..n]), "#32770");
            PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
        }
    }
    #[test]
    fn nobody_waits_for_an_explorer_that_does_not_answer() {
        let (tx, rx) = channel::<()>();
        let (done, order) = channel();
        let first = done.clone();
        ask(move || {
            let _ = rx.recv();
            let _ = first.send(1);
        });
        ask(move || {
            let _ = done.send(2);
        });
        assert!(!finish(Duration::from_millis(30)), "it is still busy, and we go on");
        drop(tx);
        assert!(finish(Duration::from_secs(5)));
        assert_eq!(order.iter().collect::<Vec<_>>(), [1, 2]);
    }
}
