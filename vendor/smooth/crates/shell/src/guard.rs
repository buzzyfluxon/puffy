use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

pub const PANIC: u32 = 101;

fn spawn(how: &str, pid: u32, trial: bool) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).args([how, &pid.to_string()]).args(trial.then_some(TRIAL)).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
pub const TRIAL: &str = "--try";
pub fn start(trial: bool) {
    spawn("--guard", std::process::id(), trial);
}
pub fn detach(pid: u32, trial: bool) {
    spawn("--watch", pid, trial);
}

pub fn watch(pid: u32, trial: bool) {
    let code = unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            smooth_platform::deskicons::restore();
            return taskbar::restore();
        };
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let started = util::now();
        WaitForSingleObject(p, INFINITE);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, util::now() - started)
    };
    if !running() {
        taskbar::restore();
        smooth_platform::glassed::restore();
        smooth_platform::deskicons::restore();
    }
    if trial {
        return;
    }
    let second = Duration::from_secs(1);
    std::thread::sleep(second * 2);
    taskbar::settle();
    let (code, lived) = code;
    if (code == PANIC || code >= 0xC000_0000) && lived > 60 {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
        return;
    }
    for _ in 0..600 {
        if !taskbar::hidden() || running() {
            break;
        }
        std::thread::sleep(second);
        taskbar::restore();
        if !taskbar::hidden() {
            std::thread::sleep(second * 2);
            taskbar::settle();
        }
    }
}

fn name() -> HSTRING {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    HSTRING::from(format!("Local\\SmoothShell-{id:016x}"))
}
fn running() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name()).map(|m| CloseHandle(m)).is_ok() }
}
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name()) else { return false };
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}
