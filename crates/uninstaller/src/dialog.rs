// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::Path;
use std::ptr::null;
use std::sync::mpsc::{Receiver, TryRecvError};

use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{HICON, IDCANCEL, IDOK, SendMessageW};
use windows_sys::core::HRESULT;

use crate::system::wide;

const TITLE: &str = "Uninstall Puffy";
const REMOVE: i32 = 100;
const OPEN: i32 = 101;

pub struct Icon(HICON);
impl Icon {
    pub fn of(program: &Path) -> Icon {
        let mut large: HICON = std::ptr::null_mut();
        let path = wide(program);
        unsafe { ExtractIconExW(path.as_ptr(), 0, &mut large, std::ptr::null_mut(), 1) };
        Icon(large)
    }
}

struct Page {
    title: Vec<u16>,
    head: Vec<u16>,
    text: Vec<u16>,
}
impl Page {
    fn new(head: &str, text: &str) -> Page {
        Page {
            title: wide(TITLE),
            head: wide(head),
            text: wide(text),
        }
    }
    fn config(&self, icon: &Icon) -> TASKDIALOGCONFIG {
        let mut config = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT,
            pszWindowTitle: self.title.as_ptr(),
            pszMainInstruction: self.head.as_ptr(),
            pszContent: self.text.as_ptr(),
            ..Default::default()
        };
        if !icon.0.is_null() {
            config.dwFlags |= TDF_USE_HICON_MAIN;
            config.Anonymous1.hMainIcon = icon.0;
        }
        config
    }
}

fn show(config: &TASKDIALOGCONFIG) -> (i32, bool) {
    let (mut button, mut ticked) = (IDCANCEL, 0);
    unsafe { TaskDialogIndirect(config, &mut button, std::ptr::null_mut(), &mut ticked) };
    (button, ticked != 0)
}

pub enum Answer {
    Remove { with_data: bool },
    Open,
    Cancel,
}

pub fn ask(icon: &Icon, folder: &Path, portable: bool) -> Answer {
    let text = "The app, its widgets and its updater are removed. The Windows taskbar, your lock screen picture and your monitor colours come back.\n\nWhat you changed in Windows with the app stays as it is, such as removed apps, startup programs and services. To undo some of it, open the app first and look under Activity.";
    let page = Page::new("Remove Puffy from this PC?", text);
    let tick = wide(if portable {
        "Also remove its data folder: settings, history and quarantined files"
    } else {
        "Also remove my settings, widget layout, notes and quarantined files"
    });
    let foot = wide(format!(
        "With that box ticked, they go to the Recycle Bin. Only files of the app are deleted from {}",
        folder.display()
    ));
    let names = [wide("Uninstall"), wide("Open the app")];
    let buttons = [(REMOVE, &names[0]), (OPEN, &names[1])].map(|(id, name)| TASKDIALOG_BUTTON {
        nButtonID: id,
        pszButtonText: name.as_ptr(),
    });
    let mut config = page.config(icon);
    config.dwCommonButtons = TDCBF_CANCEL_BUTTON;
    config.cButtons = buttons.len() as u32;
    config.pButtons = buttons.as_ptr();
    config.nDefaultButton = IDCANCEL;
    config.pszVerificationText = tick.as_ptr();
    config.pszFooter = foot.as_ptr();
    match show(&config) {
        (REMOVE, with_data) => Answer::Remove { with_data },
        (OPEN, _) => Answer::Open,
        _ => Answer::Cancel,
    }
}

pub fn progress(icon: &Icon, steps: &Receiver<String>) {
    let page = Page::new("Uninstalling\u{2026}", "This takes a few seconds.");
    let mut config = page.config(icon);
    config.dwFlags &= !TDF_ALLOW_DIALOG_CANCELLATION;
    config.dwFlags |= TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER;
    config.dwCommonButtons = TDCBF_CANCEL_BUTTON;
    config.pfCallback = Some(on_progress);
    config.lpCallbackData = std::ptr::from_ref(steps) as isize;
    show(&config);
}

unsafe extern "system" fn on_progress(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    _lparam: LPARAM,
    data: isize,
) -> HRESULT {
    const DONE: HRESULT = 0;
    const STAY: HRESULT = 1;
    let send = |message: i32, wparam: usize, lparam: isize| unsafe {
        SendMessageW(window, message as u32, wparam, lparam)
    };
    let steps = unsafe { &*(data as *const Receiver<String>) };
    match message as TASKDIALOG_NOTIFICATIONS {
        TDN_CREATED => {
            send(TDM_SET_PROGRESS_BAR_MARQUEE, 1, 30);
            send(TDM_ENABLE_BUTTON, IDCANCEL as usize, 0);
        }
        TDN_TIMER => loop {
            match steps.try_recv() {
                Ok(step) => {
                    let text = wide(step);
                    send(
                        TDM_SET_ELEMENT_TEXT,
                        TDE_CONTENT as usize,
                        text.as_ptr() as isize,
                    );
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    send(TDM_ENABLE_BUTTON, IDCANCEL as usize, 1);
                    send(TDM_CLICK_BUTTON, IDOK as usize, 0);
                    send(TDM_CLICK_BUTTON, IDCANCEL as usize, 0);
                    break;
                }
            }
        },
        TDN_BUTTON_CLICKED if wparam as i32 == IDCANCEL => {
            return match steps.try_recv() {
                Err(TryRecvError::Disconnected) => DONE,
                _ => STAY,
            };
        }
        _ => {}
    }
    DONE
}

pub fn tell(icon: &Icon, head: &str, text: &str) {
    let page = Page::new(head, text);
    let mut config = page.config(icon);
    config.dwCommonButtons = TDCBF_CLOSE_BUTTON;
    config.pButtons = null();
    show(&config);
}
