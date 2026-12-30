use std::collections::HashMap;
use std::mem::offset_of;
use std::sync::Arc;
use std::time::Instant;
use windows::core::*;
use windows::Wdk::System::SystemInformation::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Fixed {
    pub exe: String,
    pub user: String,
    pub description: String,
    pub arch: &'static str,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    pub created: i64,
    pub file: String,
    pub session: u32,
    pub threads: u32,
    pub cpu: f32,
    pub memory: u64,
    pub disk: f64,
    pub suspended: bool,
    pub efficient: bool,
    pub fixed: Arc<Fixed>,
}
impl Proc {
    pub fn exe(&self) -> &str {
        &self.fixed.exe
    }
}

#[repr(C)]
struct Raw {
    next: u32,
    threads: u32,
    private: i64,
    _a: [u32; 2],
    _cycles: u64,
    created: i64,
    user: i64,
    kernel: i64,
    name: UNICODE_STRING,
    _priority: i32,
    pid: usize,
    parent: usize,
    _handles: u32,
    session: u32,
    _key: usize,
    _memory: [usize; 12],
    _counts: [i64; 3],
    read: i64,
    written: i64,
    _other: i64,
}
#[repr(C)]
struct RawThread {
    _times: [i64; 3],
    _wait: u32,
    _start: usize,
    _id: [usize; 2],
    _priority: [i32; 2],
    _switches: u32,
    state: u32,
    reason: u32,
}
#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Raw>() == 256 && offset_of!(Raw, pid) == 80 && offset_of!(Raw, read) == 232 && size_of::<RawThread>() == 80 && offset_of!(RawThread, state) == 68);

const WAITING: u32 = 5;
const SUSPENDED: u32 = 5;

#[derive(Default)]
pub struct List {
    known: HashMap<(u32, i64), (i64, i64, Arc<Fixed>)>,
    users: HashMap<Vec<u8>, String>,
    descriptions: HashMap<String, String>,
    at: Option<Instant>,
}
impl List {
    pub fn look(&mut self) -> Vec<Proc> {
        let raw = snapshot();
        let now = Instant::now();
        let secs = self.at.map_or(0.0, |t| (now - t).as_secs_f64());
        self.at = Some(now);
        let whole = secs * 1e7 * std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let mut known = HashMap::with_capacity(self.known.len());
        let mut out = vec![];
        for r in raw {
            if r.pid == 0 {
                continue;
            }
            let was = self.known.remove(&(r.pid, r.created));
            let (time, bytes) = (r.cpu as i64, r.disk as i64);
            let (cpu, disk) = match &was {
                Some(w) if secs > 0.0 => (((time - w.0).max(0) as f64 / whole) as f32, (bytes - w.1).max(0) as f64 / secs),
                _ => (0.0, 0.0),
            };
            let (fixed, efficient) = self.details(r.pid, was.map(|w| w.2));
            known.insert((r.pid, r.created), (time, bytes, fixed.clone()));
            out.push(Proc { cpu, disk, efficient, fixed, ..r.rest });
        }
        self.known = known;
        out
    }
    fn details(&mut self, pid: u32, was: Option<Arc<Fixed>>) -> (Arc<Fixed>, bool) {
        unsafe {
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (was.unwrap_or_default(), false) };
            let efficient = is_efficient(p);
            let fixed = was.unwrap_or_else(|| {
                let exe = crate::util::process_path(pid).unwrap_or_default();
                let description = if exe.is_empty() { String::new() } else { self.descriptions.entry(exe.clone()).or_insert_with(|| crate::wins::describe(&exe)).clone() };
                Arc::new(Fixed { user: self.user(p), arch: arch(p), description, exe })
            });
            let _ = CloseHandle(p);
            (fixed, efficient)
        }
    }
    unsafe fn user(&mut self, p: HANDLE) -> String {
        unsafe {
            let mut t = HANDLE::default();
            if OpenProcessToken(p, TOKEN_QUERY, &mut t).is_err() {
                return String::new();
            }
            let (mut b, mut n) = ([0u64; 32], 0);
            let good = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n).is_ok();
            let _ = CloseHandle(t);
            if !good {
                return String::new();
            }
            let sid = (*(b.as_ptr() as *const TOKEN_USER)).User.Sid;
            let key = std::slice::from_raw_parts(sid.0 as *const u8, GetLengthSid(sid) as usize).to_vec();
            self.users.entry(key).or_insert_with(|| account(sid)).clone()
        }
    }
}
fn account(sid: PSID) -> String {
    unsafe {
        let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
        let (mut n, mut d, mut kind) = (256, 256, SID_NAME_USE::default());
        let _ = LookupAccountSidW(None, sid, Some(PWSTR(name.as_mut_ptr())), &mut n, Some(PWSTR(domain.as_mut_ptr())), &mut d, &mut kind);
        crate::util::text(&name)
    }
}
fn arch(p: HANDLE) -> &'static str {
    let (mut own, mut system) = (IMAGE_FILE_MACHINE_UNKNOWN, IMAGE_FILE_MACHINE_UNKNOWN);
    unsafe {
        let _ = IsWow64Process2(p, &mut own, Some(&mut system));
    }
    match if own == IMAGE_FILE_MACHINE_UNKNOWN { system } else { own } {
        IMAGE_FILE_MACHINE_AMD64 => "x64",
        IMAGE_FILE_MACHINE_I386 => "x86",
        IMAGE_FILE_MACHINE_ARM64 => "ARM64",
        _ => "",
    }
}
fn is_efficient(p: HANDLE) -> bool {
    let mut s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
    let good = unsafe { GetProcessInformation(p, ProcessPowerThrottling, &mut s as *mut _ as _, size_of_val(&s) as u32) }.is_ok();
    good && s.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0
}

struct One {
    pid: u32,
    created: i64,
    cpu: u64,
    disk: u64,
    written: u64,
    rest: Proc,
}
pub(crate) fn writes() -> Vec<(u32, String, u64)> {
    snapshot().into_iter().map(|p| (p.pid, p.rest.file, p.written)).collect()
}
fn snapshot() -> Vec<One> {
    let mut b: Vec<u64> = vec![0; 128 * 1024];
    for _ in 0..6 {
        let mut n = 0;
        let r = unsafe { NtQuerySystemInformation(SystemProcessInformation, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut n) };
        if r.is_ok() {
            return unsafe { read(&b, n as usize) };
        }
        if r != STATUS_INFO_LENGTH_MISMATCH {
            return vec![];
        }
        b = vec![0; n as usize / 8 + 16 * 1024];
    }
    vec![]
}
unsafe fn read(b: &[u64], len: usize) -> Vec<One> {
    let (mut out, mut at) = (vec![], 0usize);
    let start = b.as_ptr() as *const u8;
    while at + size_of::<Raw>() <= len {
        unsafe {
            let r = &*(start.add(at) as *const Raw);
            let room = (len - at - size_of::<Raw>()) / size_of::<RawThread>();
            let threads = std::slice::from_raw_parts(start.add(at + size_of::<Raw>()) as *const RawThread, (r.threads as usize).min(room));
            let file = if r.name.Buffer.is_null() { "System".into() } else { String::from_utf16_lossy(std::slice::from_raw_parts(r.name.Buffer.0, r.name.Length as usize / 2)) };
            let rest = Proc {
                pid: r.pid as u32,
                parent: r.parent as u32,
                created: r.created,
                file,
                session: r.session,
                threads: r.threads,
                memory: r.private.max(0) as u64,
                suspended: !threads.is_empty() && threads.iter().all(|t| t.state == WAITING && t.reason == SUSPENDED),
                ..Default::default()
            };
            if r.threads > 0 || r.name.Buffer.is_null() || rest.file.eq_ignore_ascii_case("Secure System") {
                out.push(One { pid: r.pid as u32, created: r.created, cpu: (r.user + r.kernel).max(0) as u64, disk: (r.read + r.written).max(0) as u64, written: r.written.max(0) as u64, rest });
            }
            if r.next == 0 {
                break;
            }
            at += r.next as usize;
        }
    }
    out
}

pub fn tree(all: &[Proc], pids: &[u32], spared: impl Fn(&Proc) -> bool) -> Vec<(u32, i64)> {
    let mut out: Vec<&Proc> = all.iter().filter(|p| pids.contains(&p.pid) && !spared(p)).collect();
    let mut k = 0;
    while let Some(p) = out.get(k).copied() {
        let more: Vec<&Proc> = all.iter().filter(|c| c.parent == p.pid && c.created >= p.created && !out.iter().any(|o| o.pid == c.pid) && !spared(c)).collect();
        out.extend(more);
        k += 1;
        if k > 5000 {
            break;
        }
    }
    out.into_iter().rev().map(|p| (p.pid, p.created)).collect()
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn open((pid, created): (u32, i64), rights: PROCESS_ACCESS_RIGHTS) -> Option<Handle> {
    unsafe {
        let p = Handle(OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let (mut a, mut b, mut c, mut d) = Default::default();
        GetProcessTimes(p.0, &mut a, &mut b, &mut c, &mut d).ok()?;
        (((a.dwHighDateTime as i64) << 32 | a.dwLowDateTime as i64) == created).then_some(p)
    }
}
const NEEDED: [&str; 9] = ["system", "registry", "secure system", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe"];
pub fn needed(file: &str) -> bool {
    NEEDED.iter().any(|n| file.eq_ignore_ascii_case(n))
}
pub fn end(which: (u32, i64)) -> bool {
    match open(which, PROCESS_TERMINATE) {
        Some(p) => unsafe { TerminateProcess(p.0, 1) }.is_ok() || !exists(which),
        None => !exists(which),
    }
}
fn exists(which: (u32, i64)) -> bool {
    snapshot().iter().any(|p| (p.pid, p.created) == which)
}
pub fn set_efficient(which: (u32, i64), on: bool) -> bool {
    let Some(p) = open(which, PROCESS_SET_INFORMATION) else { return false };
    let mask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
    let s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: if on { mask } else { 0 }, StateMask: if on { mask } else { 0 } };
    unsafe {
        SetProcessInformation(p.0, ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32).is_ok()
            && SetPriorityClass(p.0, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }).is_ok()
    }
}
pub const PRIORITIES: [u32; 6] = [REALTIME_PRIORITY_CLASS.0, HIGH_PRIORITY_CLASS.0, ABOVE_NORMAL_PRIORITY_CLASS.0, NORMAL_PRIORITY_CLASS.0, BELOW_NORMAL_PRIORITY_CLASS.0, IDLE_PRIORITY_CLASS.0];
pub fn priority(which: (u32, i64)) -> Option<u32> {
    open(which, PROCESS_QUERY_LIMITED_INFORMATION).map(|p| unsafe { GetPriorityClass(p.0) }).filter(|p| *p != 0)
}
pub fn set_priority(which: (u32, i64), class: u32) -> bool {
    PRIORITIES.contains(&class) && open(which, PROCESS_SET_INFORMATION).is_some_and(|p| unsafe { SetPriorityClass(p.0, PROCESS_CREATION_FLAGS(class)) }.is_ok())
}
pub fn affinity(which: (u32, i64)) -> Option<(usize, usize)> {
    let p = open(which, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let (mut own, mut all) = (0, 0);
    unsafe { GetProcessAffinityMask(p.0, &mut own, &mut all) }.ok()?;
    (own != 0).then_some((own, all))
}
pub fn set_affinity(which: (u32, i64), mask: usize) -> bool {
    mask != 0 && open(which, PROCESS_SET_INFORMATION).is_some_and(|p| unsafe { SetProcessAffinityMask(p.0, mask) }.is_ok())
}
pub fn dump(which: (u32, i64), file: &str) -> Option<String> {
    let p = open(which, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_DUP_HANDLE)?;
    let stem: String = crate::util::file_stem(file).chars().filter(|c| c.is_alphanumeric() || " ._-".contains(*c)).collect();
    let path = std::env::temp_dir().join(format!("{stem}-{}.dmp", which.0));
    let out = std::fs::File::create(&path).ok()?;
    let kind = MiniDumpWithFullMemory | MiniDumpWithHandleData | MiniDumpWithThreadInfo | MiniDumpWithUnloadedModules | MiniDumpWithFullMemoryInfo;
    let done = unsafe { MiniDumpWriteDump(p.0, which.0, HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&out)), kind, None, None, None) }.is_ok();
    drop(out);
    if !done {
        let _ = std::fs::remove_file(&path);
    }
    done.then(|| path.to_string_lossy().into_owned())
}
pub fn properties(path: &str) -> bool {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn seen(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                *(l.0 as *mut bool) = true;
            }
        }
        true.into()
    }
    let path = HSTRING::from(path);
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shown = SHObjectProperties(None, SHOP_FILEPATH, &path, None).as_bool();
        let start = Instant::now();
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let mut open = false;
            let _ = EnumThreadWindows(GetCurrentThreadId(), Some(seen), LPARAM(&raw mut open as isize));
            if !shown || !open && start.elapsed().as_secs() > 3 {
                break;
            }
            MsgWaitForMultipleObjects(None, false, 100, QS_ALLINPUT);
        }
        if com.is_ok() {
            CoUninitialize();
        }
        shown
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct User {
    pub session: u32,
    pub name: String,
    pub active: bool,
    pub own: bool,
}
pub fn users() -> Vec<User> {
    use windows::Win32::System::RemoteDesktop::*;
    let own = unsafe {
        let mut s = 0;
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut s);
        s
    };
    let mut out = vec![];
    unsafe {
        let (mut list, mut n) = (std::ptr::null_mut(), 0);
        if WTSEnumerateSessionsW(None, 0, 1, &mut list, &mut n).is_err() {
            return out;
        }
        for s in std::slice::from_raw_parts(list, n as usize) {
            let (mut name, mut bytes) = (PWSTR::null(), 0);
            let mut who = String::new();
            if WTSQuerySessionInformationW(None, s.SessionId, WTSUserName, &mut name, &mut bytes).is_ok() {
                who = name.to_string().unwrap_or_default();
                WTSFreeMemory(name.0 as _);
            }
            if !who.is_empty() {
                out.push(User { session: s.SessionId, name: who, active: s.State == WTSActive, own: s.SessionId == own });
            }
        }
        WTSFreeMemory(list as _);
    }
    out
}
pub fn disconnect(session: u32) -> bool {
    unsafe { windows::Win32::System::RemoteDesktop::WTSDisconnectSession(None, session, false) }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one(pid: u32, parent: u32, created: i64) -> Proc {
        Proc { pid, parent, created, ..Default::default() }
    }

    #[test]
    fn this_program_is_in_the_list() {
        let mut l = List::default();
        l.look();
        let until = Instant::now() + std::time::Duration::from_millis(300);
        let mut n = 0u64;
        while Instant::now() < until {
            n = n.wrapping_add(1);
        }
        let start = Instant::now();
        let all = l.look();
        println!("{} processes in {:?}", all.len(), start.elapsed());
        assert!(all.len() > 10 && n > 0);
        let me = all.iter().find(|p| p.pid == std::process::id()).unwrap();
        println!("{me:?}");
        assert!(me.cpu > 0.01 && me.cpu <= 1.0, "{}", me.cpu);
        assert!(me.memory > 100_000 && me.threads > 0 && !me.suspended && !me.fixed.user.is_empty());
        assert_eq!(me.exe().to_lowercase(), std::env::current_exe().unwrap().to_string_lossy().to_lowercase());
        assert!(all.iter().any(|p| p.file.eq_ignore_ascii_case("csrss.exe")), "also those it may not open");
        assert!(all.iter().map(|p| p.cpu).sum::<f32>() <= 1.2);
        let which = (me.pid, me.created);
        assert!(priority(which).is_some() && affinity(which).is_some_and(|(own, all)| own & all == own));
        assert_eq!(priority((me.pid, me.created + 1)), None, "another one with that number");
        assert!(!end((me.pid, me.created - 1)) || exists(which));
    }
    #[test]
    fn a_tree_is_ended_from_its_leaves() {
        let all = [one(1, 0, 10), one(2, 1, 20), one(3, 2, 30), one(4, 1, 5), one(5, 9, 40)];
        assert_eq!(tree(&all, &[1], |_| false), [(3, 30), (2, 20), (1, 10)]);
        assert_eq!(tree(&all, &[5], |_| false), [(5, 40)]);
        assert!(tree(&all, &[77], |_| false).is_empty());
        assert_eq!(tree(&all, &[1, 2], |_| false).len(), 3);
        assert_eq!(tree(&all, &[1], |p| p.pid == 2), [(1, 10)]);
        assert!(tree(&all, &[1], |p| p.pid == 1).is_empty());
    }
    #[test]
    fn windows_keeps_what_it_cannot_do_without() {
        assert!(needed("csrss.exe") && needed("System") && needed("WinLogon.exe"));
        assert!(!needed("explorer.exe") && !needed("notepad.exe"));
    }
    #[test]
    fn a_changed_priority_and_efficiency_are_seen_on_a_process_of_ours() {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("ping.exe").args(["-n", "30", "127.0.0.1"]).creation_flags(CREATE_NO_WINDOW.0).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut l = List::default();
        let find = |l: &mut List| l.look().into_iter().find(|p| p.pid == c.id()).unwrap();
        let p = find(&mut l);
        let which = (p.pid, p.created);
        assert!(set_priority(which, BELOW_NORMAL_PRIORITY_CLASS.0));
        assert_eq!(priority(which), Some(BELOW_NORMAL_PRIORITY_CLASS.0));
        assert!(set_affinity(which, 1));
        assert_eq!(affinity(which).unwrap().0, 1);
        assert!(set_efficient(which, true) && find(&mut l).efficient);
        assert!(set_efficient(which, false) && !find(&mut l).efficient);
        assert!(end(which));
        c.wait().unwrap();
        assert!(!exists(which) && end(which), "it is gone, as wanted");
    }
}
