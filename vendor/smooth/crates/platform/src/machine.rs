use crate::stats::{ask, busy, drive, fixed};
use crate::util::text;
use std::collections::HashMap;
use std::time::Instant;
use windows::core::*;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Machine {
    pub processor: Processor,
    pub memory: Memory,
    pub drives: Vec<Drive>,
    pub graphics: Vec<Graphics>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Processor {
    pub name: String,
    pub base: u32,
    pub now: u32,
    pub cores: u32,
    pub logical: u32,
    pub cache: [u64; 3],
    pub processes: u32,
    pub threads: u32,
    pub handles: u32,
    pub up: u64,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Memory {
    pub available: u64,
    pub cached: u64,
    pub committed: u64,
    pub limit: u64,
    pub paged: u64,
    pub fixed: u64,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Drive {
    pub number: u32,
    pub letters: String,
    pub model: String,
    pub solid: Option<bool>,
    pub size: u64,
    pub busy: f32,
    pub read: f64,
    pub write: f64,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Graphics {
    pub name: String,
    pub busy: f32,
    pub used: u64,
    pub total: u64,
    pub heat: Option<f32>,
}

struct Card {
    handle: u32,
    luid: LUID,
    name: String,
    nodes: Vec<i64>,
    parts: u32,
    segments: u32,
    at: Instant,
}
impl Drop for Card {
    fn drop(&mut self) {
        unsafe {
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.handle });
        }
    }
}
struct Clock(PDH_HQUERY, PDH_HCOUNTER);
impl Clock {
    fn new() -> Option<Clock> {
        unsafe {
            let mut q = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut q) != 0 {
                return None;
            }
            let mut c = Clock(q, PDH_HCOUNTER::default());
            let good = PdhAddEnglishCounterW(q, w!(r"\Processor Information(_Total)\% Processor Performance"), 0, &mut c.1) == 0;
            PdhCollectQueryData(q);
            good.then_some(c)
        }
    }
    fn percent(&self) -> Option<f64> {
        unsafe {
            let mut v = PDH_FMT_COUNTERVALUE::default();
            let good = PdhCollectQueryData(self.0) == 0 && PdhGetFormattedCounterValue(self.1, PDH_FMT_DOUBLE, None, &mut v) == 0;
            good.then_some(v.Anonymous.doubleValue).filter(|p| p.is_finite() && *p > 0.0)
        }
    }
}
impl Drop for Clock {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}

struct Before {
    idle: i64,
    clock: i64,
    read: i64,
    written: i64,
    at: Instant,
}

pub struct Watch {
    processor: Processor,
    clock: Option<Clock>,
    cards: Vec<Card>,
    drives: Vec<Drive>,
    before: HashMap<u32, Before>,
}
impl Default for Watch {
    fn default() -> Self {
        Self::new()
    }
}
impl Watch {
    pub fn new() -> Watch {
        Watch { processor: processor(), clock: Clock::new(), cards: cards(), drives: drives(), before: HashMap::new() }
    }
    pub fn look(&mut self) -> Machine {
        let mut out = Machine { processor: self.processor.clone(), ..Default::default() };
        let mut p = PERFORMANCE_INFORMATION::default();
        unsafe {
            if GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32).is_ok() {
                let b = |pages: usize| pages as u64 * p.PageSize as u64;
                (out.processor.processes, out.processor.threads, out.processor.handles) = (p.ProcessCount, p.ThreadCount, p.HandleCount);
                out.memory =
                    Memory { available: b(p.PhysicalAvailable), cached: b(p.SystemCache), committed: b(p.CommitTotal), limit: b(p.CommitLimit), paged: b(p.KernelPaged), fixed: b(p.KernelNonpaged) };
            }
            out.processor.up = GetTickCount64() / 1000;
        }
        let percent = self.clock.as_ref().and_then(Clock::percent).unwrap_or(100.0);
        out.processor.now = (out.processor.base as f64 * percent / 100.0).round() as u32;
        for d in &mut self.drives {
            let Some(p) = ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{}", d.number), IOCTL_DISK_PERFORMANCE) else { continue };
            let now = Before { idle: p.IdleTime, clock: p.QueryTime, read: p.BytesRead, written: p.BytesWritten, at: Instant::now() };
            if let Some(was) = self.before.get(&d.number) {
                let secs = (now.at - was.at).as_secs_f64().max(0.001);
                d.busy = busy((was.idle, was.clock), (now.idle, now.clock));
                (d.read, d.write) = ((now.read - was.read).max(0) as f64 / secs, (now.written - was.written).max(0) as f64 / secs);
            }
            self.before.insert(d.number, now);
        }
        out.drives = self.drives.clone();
        out.graphics = self.cards.iter_mut().map(Card::look).collect();
        out
    }
}

fn processor() -> Processor {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    const KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let mut p = Processor {
        name: crate::util::reg_text(HKEY_LOCAL_MACHINE, KEY, "ProcessorNameString").unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "),
        base: crate::util::reg_u32(HKEY_LOCAL_MACHINE, KEY, "~MHz").unwrap_or(0),
        ..Default::default()
    };
    unsafe {
        let mut bytes = 0;
        let _ = GetLogicalProcessorInformation(None, &mut bytes);
        let mut all = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); bytes as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>()];
        if !all.is_empty() && GetLogicalProcessorInformation(Some(all.as_mut_ptr()), &mut bytes).is_ok() {
            for i in &all {
                if i.Relationship == RelationProcessorCore {
                    p.cores += 1;
                    p.logical += i.ProcessorMask.count_ones();
                } else if i.Relationship == RelationCache {
                    let c = i.Anonymous.Cache;
                    if let Some(sum) = (c.Level as usize).checked_sub(1).and_then(|l| p.cache.get_mut(l)) {
                        *sum += c.Size as u64;
                    }
                }
            }
        }
    }
    p
}

fn drives() -> Vec<Drive> {
    let mut out: Vec<Drive> = vec![];
    for letter in fixed() {
        let Some(number) = drive(letter) else { continue };
        match out.iter_mut().find(|d| d.number == number) {
            Some(d) => d.letters += &format!(" {letter}:"),
            None => {
                let path = format!(r"\\.\PhysicalDrive{number}");
                let size = ask::<DISK_GEOMETRY_EX>(&path, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX).map_or(0, |g| g.DiskSize.max(0) as u64);
                let (model, solid) = (model(&path), solid(&path));
                out.push(Drive { number, letters: format!("{letter}:"), model, solid, size, ..Default::default() });
            }
        }
    }
    out.sort_by_key(|d| d.number);
    out
}
fn property(path: &str, id: STORAGE_PROPERTY_ID, out: &mut [u8]) -> Option<usize> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let q = STORAGE_PROPERTY_QUERY { PropertyId: id, QueryType: PropertyStandardQuery, ..Default::default() };
        let mut n = 0;
        let done = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(out.as_mut_ptr() as _), out.len() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| n as usize)
    }
}
fn model(path: &str) -> String {
    let mut b = [0u8; 1024];
    let n = property(path, StorageDeviceProperty, &mut b).unwrap_or(0);
    let at = std::mem::offset_of!(STORAGE_DEVICE_DESCRIPTOR, ProductIdOffset);
    if n < at + 4 {
        return String::new();
    }
    let from = u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
    if from == 0 || from >= n {
        return String::new();
    }
    let end = b[from..n].iter().position(|c| *c == 0).map_or(n, |l| from + l);
    String::from_utf8_lossy(&b[from..end]).trim().to_string()
}
fn solid(path: &str) -> Option<bool> {
    let mut b = [0u8; 16];
    (property(path, StorageDeviceSeekPenaltyProperty, &mut b)? >= 9).then(|| b[8] == 0)
}

fn cards() -> Vec<Card> {
    unsafe {
        let mut e = D3DKMT_ENUMADAPTERS2::default();
        if D3DKMTEnumAdapters2(&mut e).is_err() || e.NumAdapters == 0 {
            return vec![];
        }
        let mut all = vec![D3DKMT_ADAPTERINFO::default(); e.NumAdapters as usize];
        e.pAdapters = all.as_mut_ptr();
        if D3DKMTEnumAdapters2(&mut e).is_err() {
            return vec![];
        }
        all.truncate(e.NumAdapters as usize);
        let cards = all.into_iter().map(|a| Card { handle: a.hAdapter, luid: a.AdapterLuid, name: String::new(), nodes: vec![], parts: 0, segments: 0, at: Instant::now() });
        let mut out: Vec<Card> = vec![];
        for mut c in cards {
            const SOFTWARE: u32 = 1 << 2;
            const DISPLAY: u32 = 1 << 1;
            let kind = c.info::<D3DKMT_ADAPTERTYPE>(KMTQAITYPE_ADAPTERTYPE).map_or(0, |t| t.Anonymous.Value);
            let (parts, segments) = c.counts();
            if kind & SOFTWARE != 0 || kind & (DISPLAY | 1) == 0 || parts == 0 {
                continue;
            }
            c.name = c.info::<D3DKMT_ADAPTERREGISTRYINFO>(KMTQAITYPE_ADAPTERREGISTRYINFO).map_or(String::new(), |i| text(&i.AdapterString));
            (c.parts, c.segments) = (parts, segments);
            out.push(c);
        }
        out
    }
}
impl Card {
    fn info<T: Default>(&self, what: KMTQUERYADAPTERINFOTYPE) -> Option<T> {
        let mut out = T::default();
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: self.handle, Type: what, pPrivateDriverData: &mut out as *mut T as _, PrivateDriverDataSize: size_of::<T>() as u32 };
        unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok().then_some(out)
    }
    fn statistics(&self, kind: D3DKMT_QUERYSTATISTICS_TYPE, which: u32) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
        let mut q = D3DKMT_QUERYSTATISTICS { Type: kind, AdapterLuid: self.luid, ..Default::default() };
        q.Anonymous.QueryNode = D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: which };
        unsafe { D3DKMTQueryStatistics(&raw mut q) }.is_ok().then_some(q.QueryResult)
    }
    fn counts(&self) -> (u32, u32) {
        self.statistics(D3DKMT_QUERYSTATISTICS_ADAPTER, 0).map_or((0, 0), |r| {
            let a = unsafe { r.AdapterInformation };
            (a.NodeCount.min(64), a.NbSegments.min(32))
        })
    }
    fn look(&mut self) -> Graphics {
        let now = Instant::now();
        let nodes: Vec<i64> = (0..self.parts).map(|n| self.statistics(D3DKMT_QUERYSTATISTICS_NODE, n).map_or(0, |r| unsafe { r.NodeInformation }.GlobalInformation.RunningTime)).collect();
        let time = (now - self.at).as_nanos() as f64 / 100.0;
        let busy = if self.nodes.len() == nodes.len() && time > 0.0 { nodes.iter().zip(&self.nodes).map(|(n, w)| (n - w).max(0) as f64 / time).fold(0.0, f64::max) } else { 0.0 };
        (self.nodes, self.at) = (nodes, now);
        let (mut used, mut total) = (0, 0);
        for n in 0..self.segments {
            let Some(r) = self.statistics(D3DKMT_QUERYSTATISTICS_SEGMENT, n) else { continue };
            let s = unsafe { r.SegmentInformation };
            if s.Aperture == 0 {
                used += s.BytesResident;
                total += s.CommitLimit;
            }
        }
        let heat = self.info::<D3DKMT_ADAPTER_PERFDATA>(KMTQAITYPE_ADAPTERPERFDATA).map(|p| p.Temperature as f32 / 10.0).filter(|t| (1.0..150.0).contains(t));
        Graphics { name: self.name.clone(), busy: busy.clamp(0.0, 1.0) as f32, used, total, heat }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_numbers_of_this_computer_make_sense() {
        let mut w = Watch::new();
        w.look();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let m = w.look();
        println!("{m:#?}");
        let p = &m.processor;
        assert!(!p.name.is_empty() && p.cores > 0 && p.logical >= p.cores);
        assert!(p.processes > 5 && p.threads > p.processes && p.handles > p.threads);
        assert!((100..12_000).contains(&p.now), "{} MHz", p.now);
        assert!(m.memory.available > 0 && m.memory.limit >= m.memory.committed);
        for d in &m.drives {
            assert!(d.letters.ends_with(':') && (0.0..=1.0).contains(&d.busy) && d.read >= 0.0);
        }
        for g in &m.graphics {
            assert!((0.0..=1.0).contains(&g.busy));
        }
    }
}
