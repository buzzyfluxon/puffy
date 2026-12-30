use crate::win;
use smooth_platform::util::{hwnd, id};
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("SmoothDesk");

thread_local! {
    static OURS: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_WINDOWPOSCHANGING && !OURS.get() && l.0 != 0 {
        unsafe { (*(l.0 as *mut WINDOWPOS)).flags |= SWP_NOZORDER };
        return LRESULT(0);
    }
    if m == WM_DPICHANGED {
        return LRESULT(0);
    }
    if for_all(m) {
        return unsafe { DefWindowProcW(h, m, w, l) };
    }
    unsafe { win::proc(h, m, w, l) }
}
fn for_all(m: u32) -> bool {
    const REGISTERED: u32 = 0xC000;
    let system = [WM_SETTINGCHANGE, WM_DISPLAYCHANGE, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_ENDSESSION, WM_WTSSESSION_CHANGE, WM_THEMECHANGED, WM_SYSCOLORCHANGE, WM_FONTCHANGE, WM_TIMECHANGE, WM_DEVICECHANGE];
    system.contains(&m) || (REGISTERED..=0xFFFF).contains(&m)
}

fn register() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let hi = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
    });
}

pub fn create(name: &str) -> Result<isize> {
    register();
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let h = CreateWindowExW(style, CLASS, &HSTRING::from(name), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None)?;
        let on = BOOL(1);
        for what in [DWMWA_EXCLUDED_FROM_PEEK, DWMWA_TRANSITIONS_FORCEDISABLED] {
            let _ = DwmSetWindowAttribute(h, what, &on as *const _ as _, 4);
        }
        Ok(id(h))
    }
}

pub fn show(h: isize, (x, y): (i32, i32), (w, high): (u32, u32), bgra: &[u8], alpha: u8) -> Result<()> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(high as i32), biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let made = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let done = made.and_then(|b| {
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len().min((w * high * 4) as usize));
            let old = SelectObject(dc, b.into());
            let blend = blend(alpha);
            let size = SIZE { cx: w as i32, cy: high as i32 };
            let r = UpdateLayeredWindow(hwnd(h), None, Some(&POINT { x, y }), Some(&size), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, old);
            let _ = DeleteObject(b.into());
            r
        });
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        done
    }
}

fn blend(alpha: u8) -> BLENDFUNCTION {
    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 }
}

static HERE: AtomicU8 = AtomicU8::new(255);
static TURN: AtomicU32 = AtomicU32::new(0);
pub fn here() -> u8 {
    HERE.load(Relaxed)
}
pub fn be(cards: &[(isize, i32, i32)], here: bool) {
    TURN.fetch_add(1, Relaxed);
    HERE.store(if here { 255 } else { 0 }, Relaxed);
    cards.iter().for_each(|c| drop(part(*c, if here { 1.0 } else { 0.0 })));
}
fn part((h, x, y): (isize, i32, i32), here: f32) -> Result<()> {
    let e = here * here * (3.0 - 2.0 * here);
    let at = POINT { x, y: y + ((1.0 - e) * 16.0).round() as i32 };
    unsafe { UpdateLayeredWindow(hwnd(h), None, Some(&at), None, None, None, COLORREF(0), Some(&blend((e * 255.0).round() as u8)), ULW_ALPHA) }
}
pub fn fade(cards: Vec<(isize, i32, i32)>, here: bool, done: impl FnOnce() + Send + 'static) {
    let me = TURN.fetch_add(1, Relaxed) + 1;
    smooth_platform::util::thread("cards", move || {
        let time = if here { 0.75 } else { 0.24 };
        let e = HERE.load(Relaxed) as f32 / 255.0;
        let mut at = 0.5 - ((1.0 - 2.0 * e).clamp(-1.0, 1.0).asin() / 3.0).sin();
        let mut last = Instant::now();
        loop {
            let _ = unsafe { DwmFlush() };
            if TURN.load(Relaxed) != me {
                return;
            }
            let now = Instant::now();
            let step = (now - last).as_secs_f32().min(0.05) / time;
            last = now;
            at = (at + if here { step } else { -step }).clamp(0.0, 1.0);
            HERE.store((at * at * (3.0 - 2.0 * at) * 255.0).round() as u8, Relaxed);
            cards.iter().for_each(|c| drop(part(*c, at)));
            if at == if here { 1.0 } else { 0.0 } {
                return done();
            }
        }
    });
}
pub fn hide(cards: &[isize]) {
    for h in cards {
        let _ = unsafe { ShowWindow(hwnd(*h), SW_HIDE) };
    }
}

fn set(h: isize, after: Option<HWND>, at: Option<(i32, i32)>, flags: SET_WINDOW_POS_FLAGS) {
    let (x, y) = at.unwrap_or_default();
    let mut flags = flags | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
    if at.is_none() {
        flags |= SWP_NOMOVE;
    }
    if after.is_none() {
        flags |= SWP_NOZORDER;
    }
    let was = OURS.replace(true);
    let _ = unsafe { SetWindowPos(hwnd(h), after, x, y, 0, 0, flags) };
    OURS.set(was);
}
pub fn move_to(h: isize, x: i32, y: i32) {
    set(h, None, Some((x, y)), Default::default());
}
pub fn lift(h: isize) {
    set(h, Some(HWND_TOPMOST), None, SWP_SHOWWINDOW);
}

fn icons() -> Option<HWND> {
    unsafe {
        let desktop = Some(GetShellWindow()).filter(|h| !h.is_invalid())?;
        let view = w!("SHELLDLL_DefView");
        if FindWindowExW(Some(desktop), None, view, None).is_ok() {
            return Some(desktop);
        }
        let mut at = None;
        while let Ok(h) = FindWindowExW(None, at, w!("WorkerW"), None) {
            if FindWindowExW(Some(h), None, view, None).is_ok() {
                return Some(h);
            }
            at = Some(h);
        }
        Some(desktop)
    }
}
fn above(h: HWND) -> Option<HWND> {
    let mut at = h;
    unsafe {
        while let Ok(up) = GetWindow(at, GW_HWNDPREV) {
            if IsWindowVisible(up).as_bool() && !smooth_platform::deskicons::veil(id(up)) {
                return Some(up);
            }
            at = up;
        }
    }
    None
}
fn topmost(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

pub fn before(card: isize) -> std::collections::HashSet<isize> {
    let mut all = std::collections::HashSet::new();
    let mut at = hwnd(card);
    while let Ok(up) = unsafe { GetWindow(at, GW_HWNDPREV) } {
        if !all.insert(id(up)) || all.len() > 10_000 {
            break;
        }
        at = up;
    }
    all
}

pub fn settle(cards: &[isize]) -> bool {
    if cards.is_empty() {
        return false;
    }
    let icons = icons();
    let mut others = icons;
    if let Some(desktop) = icons {
        let mut left = cards.len();
        let mut at = desktop;
        while let Some(up) = above(at).filter(|up| cards.contains(&id(*up))) {
            left -= 1;
            at = up;
        }
        if left == 0 {
            return false;
        }
        others = above(desktop);
        while let Some(up) = others.filter(|up| cards.contains(&id(*up))) {
            others = above(up);
        }
    }
    let after = match (icons, others) {
        (None, _) => HWND_BOTTOM,
        (_, Some(o)) if !topmost(o) => o,
        _ => HWND_TOP,
    };
    for h in cards {
        if topmost(hwnd(*h)) {
            set(*h, Some(HWND_NOTOPMOST), None, Default::default());
        }
        set(*h, Some(after), None, SWP_SHOWWINDOW);
    }
    icons.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_window_answers_for_all() {
        for m in [WM_SETTINGCHANGE, WM_DISPLAYCHANGE, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_ENDSESSION, 0xC000, 0xC123, 0xFFFF] {
            assert!(for_all(m), "{m:#x}");
        }
        for m in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_CHAR, WM_KEYDOWN, WM_ACTIVATE, WM_CAPTURECHANGED, WM_SETCURSOR, WM_APP + 1] {
            assert!(!for_all(m), "{m:#x}");
        }
    }

    #[test]
    #[ignore = "opens small windows on the desktop"]
    fn cards_stay_right_on_top_of_the_desktop() {
        win::register().unwrap();
        let cards: Vec<isize> = (0..3).map(|n| create(&format!("test {n}")).unwrap()).collect();
        for (n, h) in cards.iter().enumerate() {
            show(*h, (200 + 80 * n as i32, 200), (60, 60), &[40, 40, 40, 200].repeat(3600), 255).unwrap();
        }
        assert!(settle(&cards));
        assert!(!settle(&cards), "they are there already");
        unsafe { SetWindowPos(hwnd(cards[0]), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).unwrap() };
        assert!(!settle(&cards), "and nobody lifts them");
        cards.into_iter().for_each(win::destroy);
    }

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn cards_come_and_go() {
        crate::hidden::there(w!("SmoothCardsTest"), || {
            use std::sync::atomic::AtomicBool;
            use std::sync::Arc;
            use std::time::Duration;
            let h = create("test").unwrap();
            be(&[], false);
            show(h, (200, 150), (120, 80), &[90, 60, 30, 255].repeat(120 * 80), here()).unwrap();
            set(h, Some(HWND_TOP), None, SWP_SHOWWINDOW);
            let top = || {
                let mut r = RECT::default();
                unsafe { GetWindowRect(hwnd(h), &mut r).unwrap() };
                r.top
            };
            let place = vec![(h, 200, 150)];
            let go = |on: bool, ms: u64| {
                let done = Arc::new(AtomicBool::new(false));
                let told = done.clone();
                fade(place.clone(), on, move || told.store(true, Relaxed));
                crate::hidden::rest(Duration::from_millis(ms), |_| None);
                (here(), done.load(Relaxed))
            };
            let (half, done) = go(true, 380);
            assert!((20..235).contains(&half) && !done && top() > 150, "on its way: {half}, {}", top());
            assert_eq!(go(false, 600), (0, true));
            assert_eq!(go(true, 1300), (255, true));
            assert_eq!(top(), 150, "exactly in its place");
            for on in [false, true, false, true, false] {
                fade(place.clone(), on, || {});
            }
            crate::hidden::rest(Duration::from_millis(700), |_| None);
            assert_eq!(here(), 0);
            hide(&[h]);
            assert!(!unsafe { IsWindowVisible(hwnd(h)) }.as_bool());
            be(&place, true);
            assert_eq!((here(), top()), (255, 150));
            win::destroy(h);
        });
    }
}
