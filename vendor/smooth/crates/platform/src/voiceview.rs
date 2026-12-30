use crate::util::{hwnd, id};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn ask() -> u32 {
    unsafe { RegisterWindowMessageW(w!("UtilityVoiceAsk")) }
}
pub fn viewer() -> Option<isize> {
    unsafe { FindWindowExW(Some(HWND_MESSAGE), None, w!("UtilityVoiceView"), None) }.ok().map(id)
}
pub fn say(to: isize, state: u8) -> bool {
    unsafe { PostMessageW(Some(hwnd(to)), RegisterWindowMessageW(w!("UtilityVoiceState")), WPARAM(state as usize), LPARAM(0)).is_ok() }
}
