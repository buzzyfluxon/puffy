use smooth_platform::util::{self, hwnd};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[link(name = "user32")]
extern "system" {
    fn CreateDesktopW(name: PCWSTR, device: *const u16, mode: *const u8, flags: u32, access: u32, security: *const u8) -> isize;
    fn SetThreadDesktop(d: isize) -> BOOL;
    fn CloseDesktop(d: isize) -> BOOL;
    fn PrintWindow(h: HWND, dc: HDC, flags: u32) -> BOOL;
}

pub fn there(name: PCWSTR, f: fn()) {
    let name = unsafe { name.to_hstring() };
    std::thread::spawn(move || unsafe {
        let desk = CreateDesktopW(PCWSTR(name.as_ptr()), std::ptr::null(), std::ptr::null(), 0, 0x1000_0000, std::ptr::null());
        assert!(desk != 0 && SetThreadDesktop(desk).as_bool(), "never on the desktop of the user");
        crate::render::com_stays();
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = CreateDispatcherQueueController(options).unwrap();
        let _ = crate::win::register();
        f();
        desk
    })
    .join()
    .map(|desk| unsafe { CloseDesktop(desk) })
    .unwrap()
    .unwrap();
}
pub fn rest(time: Duration, mut tick: impl FnMut(Instant) -> Option<Instant>) {
    let end = Instant::now() + time;
    while Instant::now() < end {
        let next = tick(Instant::now()).unwrap_or(end).min(end);
        unsafe {
            MsgWaitForMultipleObjects(None, false, next.saturating_duration_since(Instant::now()).as_millis() as u32 + 1, QS_ALLINPUT);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }
}
pub fn picture(window: isize, part: (i32, i32, i32, i32), name: &str) {
    let Some(folder) = std::env::var_os("SMOOTH_PICTURES") else { return };
    let (x, y, w, h) = part;
    unsafe {
        let mut all = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(hwnd(window), &mut all);
        let (aw, ah) = (all.right - all.left, all.bottom - all.top);
        let screen = GetDC(Some(hwnd(window)));
        let dc = CreateCompatibleDC(Some(screen));
        let b = CreateCompatibleBitmap(screen, aw, ah);
        let old = SelectObject(dc, b.into());
        let _ = PrintWindow(hwnd(window), dc, 2);
        let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: aw, biHeight: -ah, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut all = vec![0u8; (aw * ah * 4) as usize];
        GetDIBits(dc, b, 0, ah as u32, Some(all.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        SelectObject(dc, old);
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        ReleaseDC(Some(hwnd(window)), screen);
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        for row in y..y + h {
            let at = ((row * aw + x) * 4) as usize;
            bgra.extend_from_slice(&all[at..at + (w * 4) as usize]);
        }
        bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        let _ = smooth_platform::image::save_png(&std::path::Path::new(&folder).join(format!("{name}.png")), &smooth_platform::image::Pixels { w: w as u32, h: h as u32, bgra });
    }
}
pub fn screen() -> util::Monitor {
    util::monitors().remove(0)
}
