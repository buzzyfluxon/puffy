// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, INFINITE, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

use crate::rules::{APP_EXE, is_in};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const INSTALLED: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Puffy";

pub fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn open(pid: u32, rights: u32) -> Option<Owned> {
    let handle = unsafe { OpenProcess(rights, 0, pid) };
    (!handle.is_null()).then_some(Owned(handle))
}

fn path_of(pid: u32) -> Option<String> {
    let process = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut buffer = vec![0u16; 32_768];
    let mut size = buffer.len() as u32;
    let found = unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut size,
        )
    };
    (found != 0).then(|| String::from_utf16_lossy(&buffer[..size as usize]))
}

pub fn running_from(folder: &Path) -> Vec<(u32, PathBuf)> {
    let mut found = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return found;
        }
        let snapshot = Owned(snapshot);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot.0, &mut entry);
        while more != 0 {
            let pid = entry.th32ProcessID;
            if pid != std::process::id()
                && let Some(path) = path_of(pid).filter(|path| is_in(folder, path))
            {
                found.push((pid, PathBuf::from(path)));
            }
            more = Process32NextW(snapshot.0, &mut entry);
        }
    }
    found
}

pub fn end(pid: u32) -> bool {
    let Some(process) = open(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE) else {
        return path_of(pid).is_none();
    };
    unsafe {
        TerminateProcess(process.0, 0);
        WaitForSingleObject(process.0, 5_000) == WAIT_OBJECT_0
    }
}

pub fn wait_for(pid: u32) {
    if let Some(process) = open(pid, PROCESS_SYNCHRONIZE) {
        unsafe { WaitForSingleObject(process.0, 10_000) };
    }
}

pub fn run(program: &Path, arguments: &[&str], time: Duration) -> bool {
    let Ok(mut child) = core_system::os::hidden_command(program)
        .args(arguments)
        .spawn()
    else {
        return false;
    };
    let since = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if since.elapsed() < time => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                return false;
            }
        }
    }
}

pub fn run_elevated(program: &Path, arguments: &str) -> bool {
    let (verb, file, arguments) = (wide("runas"), wide(program), wide(arguments));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: arguments.as_ptr(),
        lpDirectory: null(),
        nShow: SW_HIDE,
        hwnd: null_mut(),
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            return false;
        }
        let process = Owned(info.hProcess);
        let mut code = 1;
        WaitForSingleObject(process.0, INFINITE);
        GetExitCodeProcess(process.0, &mut code) != 0 && code == 0
    }
}

pub fn forget_start(folder: &Path) {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let name = core_system::autostart::RUN_VALUE;
    let Ok(run) = user.open_subkey_with_flags(RUN, KEY_READ | KEY_SET_VALUE) else {
        return;
    };
    let ours = run
        .get_value::<String, _>(name)
        .is_ok_and(|command| is_in(folder, &command));
    if ours {
        let _ = run.delete_value(name);
        if let Ok(approved) = user.open_subkey_with_flags(APPROVED, KEY_SET_VALUE) {
            let _ = approved.delete_value(name);
        }
    }
}

pub fn installed_elsewhere(folder: &Path) -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(INSTALLED)
        .and_then(|key| key.get_value::<String, _>("InstallLocation"))
        .map(PathBuf::from)
        .is_ok_and(|other| {
            let program = other.join(APP_EXE);
            program.is_file() && !is_in(folder, &program.to_string_lossy())
        })
}
