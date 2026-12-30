// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetProcessTimes, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, FindWindowExW, GWLP_USERDATA, GetWindowLongPtrW,
    GetWindowThreadProcessId, HWND_MESSAGE, MSGFLT_ALLOW, RegisterClassW, RegisterWindowMessageW,
    WNDCLASSW, WNDPROC,
};

use super::filter::Wants;

pub struct Owned(pub HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn ask_message() -> u32 {
    unsafe { RegisterWindowMessageW(wide("UtilityWidgetKeysAsk").as_ptr()) }
}

pub fn message_window(class: &str, procedure: WNDPROC) -> Option<HWND> {
    let class = wide(class);
    unsafe {
        let wanted = WNDCLASSW {
            lpfnWndProc: procedure,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wanted);
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        if window.is_null() {
            return None;
        }
        ChangeWindowMessageFilterEx(window, ask_message(), MSGFLT_ALLOW, null_mut());
        Some(window)
    }
}

pub fn widgets(program: &Path, data: &Path) -> Option<(HWND, u32)> {
    let class = wide("SmoothShellKeys");
    let title: Vec<u16> = data.as_os_str().encode_wide().chain([0]).collect();
    let window = unsafe { FindWindowExW(HWND_MESSAGE, null_mut(), class.as_ptr(), title.as_ptr()) };
    let pid = pid_of(window);
    let ours =
        crate::desktop::program_of(pid).is_some_and(|path| crate::desktop::same(&path, program));
    ours.then_some((window, pid))
}

pub fn wants(window: HWND) -> Wants {
    Wants::from_bits(unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) })
}

pub fn open_to_wait(pid: u32) -> Option<Owned> {
    let process = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    (!process.is_null()).then_some(Owned(process))
}

pub fn app_that_started_us() -> Option<(u32, Owned)> {
    let pid = parent()?;
    let app = open_to_wait(pid)?;
    let own = std::env::current_exe().ok()?;
    let own_level = integrity(unsafe { GetCurrentProcessId() })?;
    let same = crate::desktop::program_of(pid).is_some_and(|it| crate::desktop::same(&it, &own))
        && integrity(pid)? >= own_level
        && started(app.0)? <= started(unsafe { GetCurrentProcess() })?;
    same.then_some((pid, app))
}

fn parent() -> Option<u32> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let snapshot = Owned(snapshot);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let own = GetCurrentProcessId();
        let mut more = Process32FirstW(snapshot.0, &mut entry) != 0;
        while more && entry.th32ProcessID != own {
            more = Process32NextW(snapshot.0, &mut entry) != 0;
        }
        more.then_some(entry.th32ParentProcessID)
    }
}

fn started(process: HANDLE) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [created, ended, kernel, user] = &mut times;
    let ok = unsafe { GetProcessTimes(process, created, ended, kernel, user) };
    (ok != 0).then(|| u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
}

pub const SECURITY_MEDIUM: u32 = 0x2000;

pub fn pid_of(window: HWND) -> u32 {
    let mut pid = 0;
    if !window.is_null() {
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
    }
    pid
}

pub fn integrity(pid: u32) -> Option<u32> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let process = Owned(process);
        let mut token = null_mut();
        if OpenProcessToken(process.0, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let token = Owned(token);
        let (mut buffer, mut size) = ([0u64; 16], 0);
        let ok = GetTokenInformation(
            token.0,
            TokenIntegrityLevel,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut size,
        );
        if ok == 0 {
            return None;
        }
        let label = &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
        let count = *GetSidSubAuthorityCount(label.Label.Sid);
        let last = u32::from(count).checked_sub(1)?;
        Some(*GetSidSubAuthority(label.Label.Sid, last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_how_much_a_program_may_do() {
        let own = integrity(unsafe { GetCurrentProcessId() }).unwrap();
        assert!([0x2000, 0x2100, 0x3000, 0x4000].contains(&own), "{own:#x}");
        assert_eq!(integrity(0), None);
    }

    #[test]
    fn only_the_app_itself_may_start_it() {
        assert!(parent().is_some_and(|pid| pid != 0));
        assert!(app_that_started_us().is_none());
    }
}
