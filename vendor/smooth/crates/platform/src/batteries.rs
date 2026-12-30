use crate::battery_ids::MICE;
use crate::mouse_names::MODELS;
use crate::Post;
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;
use windows::Win32::UI::Input::XboxController::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mouse,
    Keyboard,
    Headset,
    Controller,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub percent: Option<u8>,
    pub charging: bool,
    pub away: bool,
    pub rough: bool,
}

pub enum Cmd {
    On(bool),
    Look,
}

const EVERY: Duration = Duration::from_secs(90);
const SOON: Duration = Duration::from_secs(10);

pub fn start(post: Post<Vec<Device>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("batteries", move || {
        let mut memory = Memory::default();
        let mut on = false;
        let mut due = Instant::now();
        loop {
            match rx.recv_timeout(if on { due.saturating_duration_since(Instant::now()) } else { Duration::from_secs(86_400) }) {
                Ok(Cmd::On(now)) if now == on => continue,
                Ok(Cmd::On(now)) => on = now,
                Ok(Cmd::Look) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if on {
                let all = memory.look();
                due = Instant::now() + if all.iter().any(|d| d.percent.is_none()) { SOON } else { EVERY };
                post(all);
            }
        }
    });
    tx
}

#[derive(Default)]
struct Memory {
    last: HashMap<String, u8>,
    paired: HashMap<String, (Vec<u8>, u32)>,
    silent: HashMap<String, Instant>,
    models: HashMap<String, &'static str>,
}

impl Memory {
    fn look(&mut self) -> Vec<Device> {
        let mut all: Vec<Device> = vec![];
        for c in collections() {
            let found = match c.vid {
                LOGITECH => self.logitech(&c),
                RAZER | STEELSERIES | SONY | HYPERX => {
                    if self.silent.get(&c.path).is_some_and(|t| t.elapsed() < Duration::from_secs(900)) {
                        continue;
                    }
                    let found = match c.vid {
                        RAZER => razer(&c),
                        STEELSERIES => steelseries(&c),
                        SONY => sony(&c),
                        _ => hyperx(&c),
                    };
                    if found.is_none() {
                        self.silent.insert(c.path.clone(), Instant::now());
                    }
                    found.into_iter().collect()
                }
                _ => compx(&c, &mut self.models).into_iter().collect(),
            };
            for d in found {
                match all.iter_mut().find(|o| o.key == d.key) {
                    Some(o) if o.percent.is_none() || o.away => *o = Device { charging: o.charging || d.charging, ..d },
                    Some(o) => o.charging |= d.charging,
                    None => all.push(d),
                }
            }
        }
        all.extend(xbox());
        all.extend(bluetooth());
        for d in &mut all {
            match d.percent {
                Some(p) => {
                    self.last.insert(d.key.clone(), p);
                }
                None => d.percent = self.last.get(&d.key).copied(),
            }
        }
        all.sort_by_key(|d| (d.away, d.kind as u8, d.name.to_lowercase()));
        all
    }

    fn logitech(&mut self, c: &Collection) -> Vec<Device> {
        if (c.page, c.usage) != (0xFF00, 0x0002) || c.output != LONG || c.input != LONG {
            return vec![];
        }
        let Some(h) = Hid::open(&c.path) else { return vec![] };
        let (known, asked) = self.paired.entry(c.path.clone()).or_default();
        let all = asked.is_multiple_of(20) || known.is_empty();
        *asked += 1;
        let places: Vec<u8> = if all { (1..=6).chain([0xFF]).collect() } else { known.clone() };
        let mut out = vec![];
        for place in places {
            let one = Logitech { h: &h, place };
            if let Some(d) = one.read(&c.path) {
                if !known.contains(&place) {
                    known.push(place);
                }
                out.push(d);
            } else if known.contains(&place) {
                let key = format!("{}#{place}", c.path);
                out.push(Device { key, name: "Logitech".into(), kind: Kind::Mouse, percent: None, charging: false, away: true, rough: false });
            }
        }
        out
    }
}


struct Collection {
    path: String,
    vid: u16,
    pid: u16,
    page: u16,
    usage: u16,
    input: u16,
    output: u16,
    feature: u16,
}

fn collections() -> Vec<Collection> {
    let mut out = vec![];
    unsafe {
        let guid = HidD_GetHidGuid();
        let Ok(set) = SetupDiGetClassDevsW(Some(&guid), None, None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else { return out };
        let mut n = 0;
        loop {
            let mut i = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(set, None, &guid, n, &mut i).is_err() {
                break;
            }
            n += 1;
            let mut need = 0;
            let _ = SetupDiGetDeviceInterfaceDetailW(set, &i, None, 0, Some(&mut need), None);
            let mut b = vec![0u64; need as usize / 8 + 2];
            let d = b.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*d).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &i, Some(d), need, None, None).is_err() {
                continue;
            }
            let path = PCWSTR(&raw const (*d).DevicePath as *const u16).to_string().unwrap_or_default();
            out.extend(describe(path));
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}
fn describe(path: String) -> Option<Collection> {
    let after = |s: &str| u16::from_str_radix(path.to_lowercase().split_once(s)?.1.get(..4)?, 16).ok();
    let (vid, pid) = (after("vid_")?, after("pid_")?);
    if !matches!(vid, LOGITECH | RAZER | STEELSERIES | SONY | HYPERX) && !MICE.iter().any(|m| (m.0, m.1) == (vid, pid)) {
        return None;
    }
    unsafe {
        let h = CreateFileW(&HSTRING::from(&path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        let mut data = PHIDP_PREPARSED_DATA::default();
        let mut caps = HIDP_CAPS::default();
        let ok = HidD_GetPreparsedData(h, &mut data) && HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS;
        if data.0 != 0 {
            let _ = HidD_FreePreparsedData(data);
        }
        let _ = CloseHandle(h);
        ok.then_some(Collection { path, vid, pid, page: caps.UsagePage, usage: caps.Usage, input: caps.InputReportByteLength, output: caps.OutputReportByteLength, feature: caps.FeatureReportByteLength })
    }
}

struct Hid {
    h: HANDLE,
    done: HANDLE,
}
impl Hid {
    fn open(path: &str) -> Option<Hid> {
        unsafe {
            let access = (GENERIC_READ | GENERIC_WRITE).0;
            let h = CreateFileW(&HSTRING::from(path), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
            match CreateEventW(None, true, false, None) {
                Ok(done) => Some(Hid { h, done }),
                Err(_) => {
                    let _ = CloseHandle(h);
                    None
                }
            }
        }
    }
    fn wait(&self, wait: Duration, begin: impl FnOnce(*mut OVERLAPPED) -> Result<()>) -> Option<usize> {
        unsafe {
            let _ = ResetEvent(self.done);
            let mut o = OVERLAPPED { hEvent: self.done, ..Default::default() };
            if let Err(e) = begin(&mut o) {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return None;
                }
            }
            let in_time = WaitForSingleObject(self.done, wait.as_millis() as u32) == WAIT_OBJECT_0;
            if !in_time {
                let _ = CancelIoEx(self.h, Some(&o));
            }
            let mut n = 0;
            let ok = GetOverlappedResult(self.h, &o, &mut n, true).is_ok();
            (in_time && ok).then_some(n as usize)
        }
    }
    fn listen<T>(&self, patience: Duration, is: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
        let end = Instant::now() + patience;
        loop {
            let left = end.checked_duration_since(Instant::now())?;
            let mut b = [0u8; 128];
            let n = self.wait(left, |o| unsafe { ReadFile(self.h, Some(&mut b), None, Some(o)) })?;
            if let Some(v) = is(&b[..n]) {
                return Some(v);
            }
        }
    }
    fn ask<T>(&self, question: &[u8], patience: Duration, is: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
        unsafe {
            let _ = HidD_FlushQueue(self.h);
        }
        self.wait(patience, |o| unsafe { WriteFile(self.h, Some(question), None, Some(o)) })?;
        self.listen(patience, |a| if a == question { None } else { is(a) })
    }
}
impl Drop for Hid {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.h);
            let _ = CloseHandle(self.done);
        }
    }
}


const LINKED: u8 = 3;
const POWER: u8 = 4;
const MODEL: u8 = 0x10;

fn sum(b: &[u8]) -> u8 {
    b[..16].iter().fold(0x55, |a, x| a.wrapping_sub(*x))
}
fn question(cmd: u8) -> [u8; 17] {
    let mut q = [0; 17];
    (q[0], q[1]) = (8, cmd);
    q[16] = sum(&q);
    q
}
fn is_answer(a: &[u8], cmd: u8) -> bool {
    a.len() >= 17 && a[0] == 8 && a[1] == cmd && a[16] == sum(a)
}
fn linked(a: &[u8]) -> Option<bool> {
    (is_answer(a, LINKED) && a[6] <= 1).then(|| a[6] == 1)
}
fn power(a: &[u8]) -> Option<(u8, bool)> {
    (is_answer(a, POWER) && a[6] <= 100 && a[7] <= 1).then(|| (a[6], a[7] == 1))
}

fn model(vendor: u16, receiver: &str, a: &[u8]) -> Option<&'static str> {
    let theirs = vendor == 0x373B || ["ATK", "VXE", "VGN"].iter().any(|m| receiver.contains(m));
    (theirs && is_answer(a, MODEL) && a[2] == 0).then(|| MODELS.iter().find(|m| (m.0, m.1, m.2) == (vendor, a[6], a[7])).map(|m| m.3))?
}
fn compx(c: &Collection, models: &mut HashMap<String, &'static str>) -> Option<Device> {
    let (.., name, cable, group) = MICE.iter().find(|m| (m.0, m.1) == (c.vid, c.pid))?;
    if (c.page, c.usage) != (0xFF02, 0x0002) || (c.input, c.output) != (17, 17) {
        return None;
    }
    let h = Hid::open(&c.path)?;
    const PATIENCE: Duration = Duration::from_millis(300);
    let there = h.ask(&question(LINKED), PATIENCE, linked);
    let level = if there == Some(false) { None } else { h.ask(&question(POWER), PATIENCE, power) };
    there.or(level.map(|_| true))?;
    if let Some(m) = level.and_then(|_| h.ask(&question(MODEL), PATIENCE, |a| is_answer(a, MODEL).then(|| model(c.vid, name, a)))).flatten() {
        models.insert(c.path.clone(), m);
    }
    Some(Device {
        key: format!("mouse:{}", group.trim_start_matches("compx:")),
        name: models.get(&c.path).unwrap_or(name).to_string(),
        kind: Kind::Mouse,
        percent: level.map(|l| l.0),
        charging: level.is_some_and(|l| l.1) || *cable,
        away: level.is_none(),
        rough: false,
    })
}


const LOGITECH: u16 = 0x046D;
const LONG: u16 = 20;
const OWN: u8 = 0x0B;

struct Logitech<'a> {
    h: &'a Hid,
    place: u8,
}
impl Logitech<'_> {
    fn ask(&self, feature: u8, function: u8, with: &[u8]) -> Option<[u8; 16]> {
        let mut q = [0u8; LONG as usize];
        q[..4].copy_from_slice(&[0x11, self.place, feature, function << 4 | OWN]);
        q[4..4 + with.len()].copy_from_slice(with);
        let head = [q[0], q[1], q[2], q[3]];
        self.h
            .ask(&q, Duration::from_millis(250), |a| match a {
                _ if a.len() < 20 => None,
                _ if a[..4] == head => Some(a[4..20].try_into().ok()),
                _ if a[1] == head[1] && matches!(a[2], 0xFF | 0x8F) && a[3] == head[2] => Some(None),
                _ => None,
            })
            .flatten()
    }
    fn feature(&self, id: u16) -> Option<u8> {
        self.ask(0, 0, &id.to_be_bytes()).map(|a| a[0]).filter(|i| *i != 0)
    }
    fn read(&self, path: &str) -> Option<Device> {
        let (percent, charging, rough) = if let Some(f) = self.feature(0x1004) {
            unified(&self.ask(f, 1, &[])?)?
        } else if let Some(f) = self.feature(0x1000) {
            let a = self.ask(f, 0, &[])?;
            (a[0].min(100), matches!(a[2], 1..=4), false)
        } else {
            let a = self.ask(self.feature(0x1001)?, 0, &[])?;
            (from_volts(u16::from_be_bytes([a[0], a[1]])), a[2] & 0x80 != 0, false)
        };
        let (name, kind) = self.name().unwrap_or(("Logitech".into(), Kind::Mouse));
        Some(Device { key: format!("{path}#{}", self.place), name, kind, percent: Some(percent), charging, away: false, rough })
    }
    fn name(&self) -> Option<(String, Kind)> {
        let f = self.feature(0x0005)?;
        let all = self.ask(f, 0, &[])?[0].min(48) as usize;
        let mut name = vec![];
        while name.len() < all {
            name.extend(self.ask(f, 1, &[name.len() as u8])?);
        }
        name.truncate(all);
        let kind = match self.ask(f, 2, &[]).map(|a| a[0]) {
            Some(0 | 2) => Kind::Keyboard,
            Some(3..=5) => Kind::Mouse,
            Some(8) => Kind::Headset,
            _ => Kind::Other,
        };
        Some((String::from_utf8_lossy(&name).trim_matches(['\0', ' ']).to_string(), kind)).filter(|n| !n.0.is_empty())
    }
}
fn unified(a: &[u8; 16]) -> Option<(u8, bool, bool)> {
    let charging = matches!(a[2], 1..=3);
    match (a[0], a[1]) {
        (1..=100, _) => Some((a[0], charging, false)),
        (_, l) if l & 8 != 0 => Some((90, charging, true)),
        (_, l) if l & 4 != 0 => Some((50, charging, true)),
        (_, l) if l & 2 != 0 => Some((20, charging, true)),
        (_, l) if l & 1 != 0 => Some((5, charging, true)),
        _ => None,
    }
}
fn from_volts(v: u16) -> u8 {
    const STEPS: [(u16, u8); 12] = [(4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50), (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3646, 5), (3500, 0)];
    let i = STEPS.iter().position(|s| v >= s.0);
    match i {
        Some(0) => 100,
        Some(i) => {
            let ((lv, lp), (hv, hp)) = (STEPS[i], STEPS[i - 1]);
            lp + ((v - lv) as u32 * (hp - lp) as u32 / (hv - lv) as u32) as u8
        }
        None => 0,
    }
}


const RAZER: u16 = 0x1532;

fn razer_question(kind: u8, id: u8) -> [u8; 91] {
    let mut q = [0u8; 91];
    (q[2], q[6], q[7], q[8]) = (kind, 2, 7, id);
    q[89] = q[3..89].iter().fold(0, |a, x| a ^ x);
    q
}
fn razer_answer(q: &[u8; 91], a: &[u8; 91]) -> Option<std::result::Result<u8, bool>> {
    let same = a[2] == q[2] && a[6..9] == q[6..9] && a[89] == a[3..89].iter().fold(0, |s, x| s ^ x);
    match a[1] {
        2 if same => Some(Ok(a[10])),
        4 if same => Some(Err(true)),
        3 | 5 if same => Some(Err(false)),
        _ => None,
    }
}
fn razer(c: &Collection) -> Option<Device> {
    if c.feature != 91 {
        return None;
    }
    unsafe {
        let h = Hid { h: CreateFileW(&HSTRING::from(&c.path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?, done: CreateEventW(None, true, false, None).ok()? };
        let ask = |kind: u8, id: u8| {
            let q = razer_question(kind, id);
            for wait in [15, 40, 40] {
                if !HidD_SetFeature(h.h, q.as_ptr() as _, 91) {
                    return Err(false);
                }
                std::thread::sleep(Duration::from_millis(wait));
                let mut a = [0u8; 91];
                if HidD_GetFeature(h.h, a.as_mut_ptr() as _, 91) {
                    if let Some(v) = razer_answer(&q, &a) {
                        return v;
                    }
                }
            }
            Err(false)
        };
        let mut away = false;
        let mut found = None;
        for kind in [0x1F, 0x3F, 0xFF, 0x9F, 0x08] {
            match ask(kind, 0x80) {
                Ok(level) => {
                    found = Some((level, ask(kind, 0x84) == Ok(1)));
                    break;
                }
                Err(gone) => away |= gone,
            }
        }
        if found.is_none() && !away {
            return None;
        }
        let mut b = [0u16; 126];
        let name = HidD_GetProductString(h.h, b.as_mut_ptr() as _, size_of_val(&b) as u32).then(|| crate::util::text(&b)).filter(|n| !n.trim().is_empty());
        let name = name.map_or("Razer".to_string(), |n| if n.starts_with("Razer") { n } else { format!("Razer {n}") });
        let kind = match by_name(&name) {
            Kind::Other if (0x0200..0x0300).contains(&c.pid) => Kind::Keyboard,
            Kind::Other => Kind::Mouse,
            k => k,
        };
        let percent = found.map(|f| (f.0 as u32 * 100).div_ceil(255) as u8);
        Some(Device { key: format!("razer:{:04x}", c.pid), name, kind, percent, charging: found.is_some_and(|f| f.1), away: found.is_none(), rough: false })
    }
}


const STEELSERIES: u16 = 0x1038;
const HYPERX: u16 = 0x03F0;

fn steelseries(c: &Collection) -> Option<Device> {
    let nova = [
        0x220E, 0x2212, 0x2216, 0x2236, 0x2269, 0x226D, 0x2232, 0x2253, 0x2264, 0x2298, 0x2202, 0x22A1, 0x227E, 0x2206, 0x2258, 0x229E, 0x22AD, 0x223A, 0x22A9, 0x227A, 0x22A4, 0x22A5, 0x220A, 0x22A7, 0x22AB,
    ];
    let (page, question): (u16, [u8; 2]) = match c.pid {
        0x12B3 | 0x12B6 | 0x12D7 => (0xFF43, [0x06, 0x12]),
        0x1260 | 0x12AD | 0x1252 => (0xFF43, [0x06, 0x18]),
        p if nova.contains(&p) => (0xFFC0, [0x00, 0xB0]),
        _ => return None,
    };
    if c.page != page || c.output < 2 {
        return None;
    }
    let mut q = vec![0u8; c.output as usize];
    q[..2].copy_from_slice(&question);
    let h = Hid::open(&c.path)?;
    let (name, level) = h.ask(&q, Duration::from_millis(700), |a| arctis(c.pid, a))?;
    let device = |percent, charging| Device { key: format!("steelseries:{:04x}", c.pid), name: name.into(), kind: Kind::Headset, percent, charging, away: percent.is_none(), rough: false };
    Some(level.map_or(device(None, false), |(p, charging)| device(Some(p), charging)))
}
type Arctis = (&'static str, Option<(u8, bool)>);
fn arctis(pid: u16, a: &[u8]) -> Option<Arctis> {
    let steps = |v: u8| v.min(4) * 25;
    Some(match pid {
        0x12B3 | 0x12B6 | 0x12D7 if a.len() >= 4 && a[..2] == [0x06, 0x12] => ("SteelSeries Arctis 1", (a[2] != 1).then(|| (a[3].min(100), false))),
        0x1260 | 0x12AD | 0x1252 if a.len() >= 3 && a[..2] == [0x06, 0x18] => ("SteelSeries Arctis 7", (a[2] != 0).then(|| (a[2].min(100), false))),
        _ => {
            let a = if a.first() == Some(&0) { &a[1..] } else { a };
            if a.len() < 7 || a[0] != 0xB0 {
                return None;
            }
            match pid {
                0x220E | 0x2212 | 0x2216 | 0x2236 => ("SteelSeries Arctis 7+", (a[1] != 1).then(|| (steps(a[2]), a[3] == 1))),
                0x2269 | 0x226D | 0x2232 | 0x2253 | 0x2264 => ("SteelSeries Arctis Nova", (a[1] != 2).then(|| (a[3].min(100), a[4] == 1))),
                _ => {
                    let few = matches!(pid, 0x2202 | 0x2206 | 0x220A | 0x223A | 0x227A | 0x22A4);
                    ("SteelSeries Arctis Nova 7", (a[3] != 0).then(|| (if few { steps(a[2]) } else { a[2].min(100) }, matches!(a[3], 1 | 2))))
                }
            }
        }
    })
}

fn hyperx(c: &Collection) -> Option<Device> {
    let name = match c.pid {
        0x06BE | 0x02CC => "HyperX Cloud III S",
        0x03C6 => "HyperX Cloud Stinger 3",
        _ => return None,
    };
    if (c.page, c.usage) != (0x01C0, 0x0001) || c.output != 64 {
        return None;
    }
    let mut q = [0u8; 64];
    q[..6].copy_from_slice(&[0x0C, 2, 3, 1, 0, 6]);
    let level = Hid::open(&c.path)?.ask(&q, Duration::from_millis(900), |a| (a.len() >= 7 && a[..6] == q[..6]).then(|| a[6])).filter(|l| *l <= 100);
    Some(Device { key: format!("hyperx:{:04x}", c.pid), name: name.into(), kind: Kind::Headset, percent: level, charging: false, away: level.is_none(), rough: false })
}


const SONY: u16 = 0x054C;

fn sony(c: &Collection) -> Option<Device> {
    let name = match c.pid {
        0x05C4 | 0x09CC | 0x0BA0 => "DualShock 4",
        0x0CE6 => "DualSense",
        0x0DF2 => "DualSense Edge",
        _ => return None,
    };
    if (c.page, c.usage) != (1, 5) {
        return None;
    }
    let bluetooth = c.input > 64;
    let (percent, charging) = Hid::open(&c.path)?.listen(Duration::from_millis(500), |a| pad(c.pid, bluetooth, a))??;
    Some(Device { key: format!("sony:{}", c.path), name: name.into(), kind: Kind::Controller, percent: Some(percent), charging, away: false, rough: false })
}
fn pad(pid: u16, bluetooth: bool, a: &[u8]) -> Option<Option<(u8, bool)>> {
    let old = matches!(pid, 0x05C4 | 0x09CC | 0x0BA0);
    let b = match (a.first()?, bluetooth) {
        (1, false) => *a.get(if old { 30 } else { 53 })?,
        (1, true) => return Some(None),
        (0x11, true) if old => *a.get(32)?,
        (0x31, true) if !old => *a.get(54)?,
        _ => return None,
    };
    let level = (b & 15) as u32;
    let percent = |v: u32| v.min(100) as u8;
    Some(match b >> 4 {
        _ if old && b == 0 => None,
        s if old && s & 1 != 0 => Some((percent(level * 10), level < 11)),
        2 if !old => Some((100, true)),
        s => Some((percent(level * 10 + 5), !old && s == 1)),
    })
}


fn xbox() -> Vec<Device> {
    let one = |i: u32| {
        let mut b = XINPUT_BATTERY_INFORMATION::default();
        if unsafe { XInputGetBatteryInformation(i, BATTERY_DEVTYPE_GAMEPAD, &mut b) } != 0 || !matches!(b.BatteryType, BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH) {
            return None;
        }
        let percent = Some(match b.BatteryLevel {
            BATTERY_LEVEL_FULL => 100,
            BATTERY_LEVEL_MEDIUM => 60,
            BATTERY_LEVEL_LOW => 20,
            _ => 5,
        });
        Some(Device { key: format!("xbox:{i}"), name: "Xbox Wireless Controller".into(), kind: Kind::Controller, percent, charging: false, away: false, rough: true })
    };
    (0..XUSER_MAX_COUNT).filter_map(one).collect()
}
fn bluetooth() -> Vec<Device> {
    let known = crate::net::paired().into_iter().filter(|d| d.connected);
    known.filter_map(|d| Some(Device { key: format!("bt:{}", d.name), kind: by_name(&d.name), percent: Some(d.battery?), name: d.name, charging: false, away: false, rough: false })).collect()
}
fn by_name(name: &str) -> Kind {
    let name = name.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| name.contains(w));
    if has(&["mouse", "maus", "trackball", "mx master", "mx anywhere"]) {
        Kind::Mouse
    } else if has(&["keyboard", "tastatur", "keychron", "mx keys"]) {
        Kind::Keyboard
    } else if has(&["controller", "gamepad", "xbox", "dualsense", "dualshock", "gamesir", "8bitdo"]) {
        Kind::Controller
    } else if has(&["pods", "buds", "head", "earphone", "wh-", "wf-", "jbl", "bose", "beats", "soundcore"]) {
        Kind::Headset
    } else {
        Kind::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(cmd: u8, level: u8, charging: u8) -> [u8; 17] {
        let mut a = question(cmd);
        (a[6], a[7]) = (level, charging);
        a[16] = sum(&a);
        a
    }
    #[test]
    fn asks_a_mouse_and_understands_its_answer() {
        assert_eq!(question(POWER), [8, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x49]);
        assert_eq!(power(&answer(POWER, 73, 0)), Some((73, false)));
        assert_eq!(power(&answer(POWER, 100, 1)), Some((100, true)));
        assert_eq!((linked(&answer(LINKED, 1, 0)), linked(&answer(LINKED, 0, 0))), (Some(true), Some(false)));
        let mut wrong = answer(POWER, 73, 0);
        wrong[6] = 74;
        assert!(power(&answer(LINKED, 1, 0)).is_none() && power(&wrong).is_none() && power(&wrong[..9]).is_none());
    }
    #[test]
    fn logitech_tells_a_number_or_a_step() {
        let a = |x: [u8; 3]| {
            let mut a = [0u8; 16];
            a[..3].copy_from_slice(&x);
            unified(&a)
        };
        assert_eq!(a([29, 4, 0]), Some((29, false, false)));
        assert_eq!(a([0, 2, 1]), Some((20, true, true)));
        assert_eq!(a([0, 0, 0]), None);
        assert_eq!((from_volts(4300), from_volts(3811), from_volts(3300)), (100, 50, 0));
        assert!((3500..4200).step_by(7).is_sorted_by_key(from_volts), "never more with less");
    }
    #[test]
    fn razer_questions_and_answers() {
        let q = razer_question(0x1F, 0x80);
        assert_eq!((q[2], q[6], q[7], q[8], q[89]), (0x1F, 2, 7, 0x80, 2 ^ 7 ^ 0x80));
        let answer = |state: u8, level: u8| {
            let mut a = q;
            (a[1], a[10]) = (state, level);
            a[89] ^= level;
            razer_answer(&q, &a)
        };
        assert_eq!((answer(2, 128), answer(4, 0), answer(5, 0), answer(1, 0)), (Some(Ok(128)), Some(Err(true)), Some(Err(false)), None));
        let mut other = q;
        (other[1], other[8]) = (2, 0x84);
        assert_eq!(razer_answer(&q, &other), None, "the answer to something else");
    }
    #[test]
    fn headsets_and_controllers() {
        assert_eq!(arctis(0x2269, &[0xB0, 3, 0, 27, 0, 0, 0, 0]).unwrap().1, Some((27, false)));
        assert_eq!(arctis(0x2269, &[0xB0, 3, 0, 64, 1, 0, 0]).unwrap().1, Some((64, true)));
        assert_eq!(arctis(0x2269, &[0xB0, 2, 0, 64, 0, 0, 0]).unwrap().1, None, "switched off");
        assert_eq!(arctis(0x2202, &[0, 0xB0, 0, 3, 3, 0, 0, 0]).unwrap().1, Some((75, false)));
        assert!(arctis(0x2202, &[0x10, 1, 2, 3, 4, 5, 6, 7]).is_none());
        let report = |id: u8, at: usize, v: u8| {
            let mut a = [0u8; 78];
            (a[0], a[at]) = (id, v);
            a
        };
        assert_eq!(pad(0x0CE6, false, &report(1, 53, 0x06)), Some(Some((65, false))));
        assert_eq!(pad(0x0CE6, true, &report(0x31, 54, 0x18)), Some(Some((85, true))));
        assert_eq!(pad(0x0CE6, true, &report(1, 53, 0x06)), Some(None), "over Bluetooth it says nothing until it is used");
        assert_eq!(pad(0x09CC, false, &report(1, 30, 0x1B)), Some(Some((100, false))));
        assert_eq!(pad(0x09CC, true, &report(0x11, 32, 0x04)), Some(Some((45, false))));
    }
    #[test]
    #[ignore = "asks the mice of this computer"]
    fn models_of_this_computer() {
        for c in collections() {
            let Some(m) = MICE.iter().find(|m| (m.0, m.1) == (c.vid, c.pid)) else { continue };
            if (c.page, c.input) != (0xFF02, 17) {
                continue;
            }
            let Some(h) = Hid::open(&c.path) else { continue };
            for cmd in [LINKED, POWER, MODEL] {
                println!("{} {cmd:#x}: {:02x?}", m.2, h.ask(&question(cmd), Duration::from_millis(400), |a| is_answer(a, cmd).then(|| a.to_vec())));
            }
        }
    }
    #[test]
    fn a_mouse_says_which_model_it_is() {
        let answer = |cid: u8, mid: u8| {
            let mut a = question(MODEL);
            (a[5], a[6], a[7]) = (2, cid, mid);
            a[16] = sum(&a);
            a
        };
        assert_eq!(model(0x373B, "ATK 8K mouse", &answer(1, 16)), Some("ATK U2 Ultimate 2.0"));
        assert_eq!(model(0x3554, "VXE mouse", &answer(2, 12)), Some("VXE R1"));
        assert_eq!(model(0x3554, "LAMZU mouse", &answer(2, 12)), None, "the numbers of another maker");
        assert_eq!(model(0x373B, "ATK 8K mouse", &answer(1, 255)), None);
    }
    #[test]
    fn devices_are_listed_once() {
        let mut ids: Vec<_> = MICE.iter().map(|m| (m.0, m.1)).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), MICE.len());
        assert_eq!(by_name("AirPods Pro - Find My"), Kind::Headset);
        assert_eq!(by_name("Xbox Wireless Controller"), Kind::Controller);
    }
    #[test]
    #[ignore = "needs a wireless device"]
    fn those_of_this_computer() {
        let start = Instant::now();
        let mut m = Memory::default();
        for d in m.look() {
            println!("{}: {:?}, charging {}, away {} after {:?}", d.name, d.percent, d.charging, d.away, start.elapsed());
        }
        let start = Instant::now();
        println!("again: {} in {:?}", m.look().len(), start.elapsed());
    }
}
