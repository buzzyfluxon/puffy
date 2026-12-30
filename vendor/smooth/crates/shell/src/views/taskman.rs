use super::bar::{percent, speed};
use super::widgets::share;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::i18n::{decimal_comma, span, tr};
use smooth_core::{rect, Rect};
use smooth_platform::machine::Machine;
use smooth_platform::procs::{needed, Proc, User};
use smooth_platform::services::{Order, Service, Status};
use smooth_platform::startup::Entry;
use std::collections::{HashMap, HashSet, VecDeque};

pub const SIZE: (f32, f32) = (1000.0, 612.0);
pub const PAST: usize = 60;
const PAD: f32 = 16.0;
const NAV: f32 = 188.0;
const LIST: f32 = 212.0;
const ROW: f32 = 32.0;
const GROUP: f32 = 38.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sheet {
    Processes,
    #[default]
    Performance,
    History,
    Startup,
    Users,
    Details,
    Services,
}
impl Sheet {
    const ALL: [Sheet; 7] = [Sheet::Processes, Sheet::Performance, Sheet::History, Sheet::Startup, Sheet::Users, Sheet::Details, Sheet::Services];
    fn name(self) -> &'static str {
        match self {
            Sheet::Processes => tr("Processes"),
            Sheet::Performance => tr("Hardware"),
            Sheet::History => tr("App history"),
            Sheet::Startup => tr("Startup apps"),
            Sheet::Users => tr("Users"),
            Sheet::Details => tr("Details"),
            Sheet::Services => tr("Services"),
        }
    }
    fn glyph(self) -> char {
        match self {
            Sheet::Processes => g::APPS,
            Sheet::Performance => g::TASKS,
            Sheet::History => g::HISTORY,
            Sheet::Startup => g::SPEED,
            Sheet::Users => g::PERSON,
            Sheet::Details => g::LIST,
            Sheet::Services => g::SERVICE,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Meter {
    #[default]
    Processor,
    Memory,
    Drive(u32),
    Network,
    Graphics(usize),
}

pub type Which = (u32, i64);

#[derive(Clone, Debug, PartialEq)]
pub enum Key {
    Program(String),
    Process(Which),
    Startup(String, bool),
    Service(String),
    User(u32),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Col {
    #[default]
    Name,
    Status,
    Pid,
    User,
    Cpu,
    Memory,
    Disk,
    Arch,
    Text,
    Today,
    Week,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    End {
        row: Key,
        name: String,
        which: Vec<Which>,
        tree: bool,
    },
    Stop {
        name: String,
        title: String,
        order: Order,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Page(Sheet),
    Meter(Meter),
    Sort(Col),
    Choose(Key),
    Expand(String),
    Ask(Option<Ask>),
    Sure,
    Efficient(Vec<Which>, bool),
    Priority(Which, u32),
    Affinity(Which, usize),
    Dump(Which, String),
    Properties(String),
    Find(Sheet, String),
    Startup(String, bool, bool),
    Service(String, Order),
    Disconnect(u32),
    Run,
}

#[derive(Default)]
pub struct Tasks {
    pub sheet: Sheet,
    pub meter: Meter,
    pub sort: (Col, bool),
    pub chosen: Option<Key>,
    pub ask: Option<Ask>,
    pub open: HashSet<String>,
    pub machine: Machine,
    pub past: HashMap<Meter, VecDeque<(f32, f32)>>,
    pub procs: Vec<Proc>,
    pub labels: HashMap<String, String>,
    pub services: Vec<Service>,
    pub startup: Vec<Entry>,
    pub users: Vec<User>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
    pub procs: bool,
    pub services: bool,
    pub startup: bool,
}
impl Tasks {
    pub fn need(&self) -> Need {
        Need { procs: matches!(self.sheet, Sheet::Processes | Sheet::Details | Sheet::Users), services: self.sheet == Sheet::Services, startup: self.sheet == Sheet::Startup }
    }
    pub fn sort_by(&mut self, c: Col) {
        let down = matches!(c, Col::Cpu | Col::Memory | Col::Disk | Col::Today | Col::Week);
        self.sort = if self.sort.0 == c { (c, !self.sort.1) } else { (c, down) };
    }
    pub fn process(&self, w: Which) -> Option<&Proc> {
        self.procs.iter().find(|p| (p.pid, p.created) == w)
    }
    pub fn of(&self, program: &str) -> Vec<&Proc> {
        self.procs.iter().filter(|p| program_of(p) == program).collect()
    }
}
pub fn program_of(p: &Proc) -> String {
    if p.exe().is_empty() {
        p.file.to_lowercase()
    } else {
        p.exe().to_lowercase()
    }
}
fn which(p: &Proc) -> Which {
    (p.pid, p.created)
}
pub fn label(st: &State, p: &Proc) -> String {
    st.tm.labels.get(&program_of(p)).cloned().unwrap_or_else(|| find_label(st, p))
}
pub fn name_all(st: &mut State) {
    for p in &st.tm.procs {
        let key = program_of(p);
        if !st.tm.labels.contains_key(&key) {
            let label = find_label(st, p);
            st.tm.labels.insert(key, label);
        }
    }
}
fn find_label(st: &State, p: &Proc) -> String {
    let exe = p.exe();
    if let Some(a) = st.apps.iter().find(|a| !exe.is_empty() && a.target.eq_ignore_ascii_case(exe)) {
        return a.name.clone();
    }
    if p.fixed.description.is_empty() {
        smooth_platform::util::file_stem(&p.file)
    } else {
        p.fixed.description.clone()
    }
}


fn meters(st: &State) -> Vec<Meter> {
    let drives = st.tm.machine.drives.iter().map(|d| Meter::Drive(d.number));
    let graphics = (0..st.tm.machine.graphics.len()).map(Meter::Graphics);
    [Meter::Processor, Meter::Memory].into_iter().chain(drives).chain([Meter::Network]).chain(graphics).collect()
}
pub fn readings(st: &State) -> Vec<(Meter, (f32, f32))> {
    let (s, m) = (&st.stats, &st.tm.machine);
    let mut out = vec![(Meter::Processor, (s.cpu, 0.0)), (Meter::Memory, (memory(st), 0.0)), (Meter::Network, (s.down as f32, s.up as f32))];
    out.extend(m.drives.iter().map(|d| (Meter::Drive(d.number), (d.busy, 0.0))));
    out.extend(m.graphics.iter().enumerate().map(|(n, g)| (Meter::Graphics(n), (g.busy, 0.0))));
    out
}
fn memory(st: &State) -> f32 {
    st.stats.mem_used as f32 / st.stats.mem_total.max(1) as f32
}

fn number(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    if decimal_comma() {
        s.replace('.', ",")
    } else {
        s
    }
}
fn clock(mhz: u32) -> String {
    format!("{} GHz", number(mhz as f64 / 1000.0, 2))
}
fn heat(st: &State, celsius: f32) -> String {
    use smooth_core::config::Units;
    match st.cfg.weather.units {
        Units::Celsius => format!("{celsius:.0} °C"),
        Units::Fahrenheit => format!("{:.0} °F", celsius * 1.8 + 32.0),
    }
}
fn up(secs: u64) -> String {
    let (d, h, m, s) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    if d > 0 {
        format!("{d}:{h:02}:{m:02}:{s:02}")
    } else {
        format!("{h}:{m:02}:{s:02}")
    }
}
fn count(n: u32) -> String {
    let s = n.to_string();
    let first = (s.len() - 1) % 3 + 1;
    let mut out = s[..first].to_string();
    for k in (first..s.len()).step_by(3) {
        out.push('\u{202F}');
        out.push_str(&s[k..k + 3]);
    }
    out
}

fn name(st: &State, m: Meter) -> String {
    match m {
        Meter::Processor => tr("Processor").into(),
        Meter::Memory => tr("Memory").into(),
        Meter::Drive(n) => match st.tm.machine.drives.iter().find(|d| d.number == n) {
            Some(d) => format!("{} {n} ({})", tr("Disk"), d.letters),
            None => tr("Disk").into(),
        },
        Meter::Network => tr("Network").into(),
        Meter::Graphics(n) if st.tm.machine.graphics.len() > 1 => format!("{} {n}", tr("Graphics")),
        Meter::Graphics(_) => tr("Graphics").into(),
    }
}
fn line(st: &State, m: Meter) -> String {
    match m {
        Meter::Processor => format!("{}  {}", percent(st.stats.cpu), clock(st.tm.machine.processor.now)),
        Meter::Memory => format!("{} / {} ({})", bytes(st.stats.mem_used), bytes(st.stats.mem_total), percent(memory(st))),
        Meter::Drive(n) => st.tm.machine.drives.iter().find(|d| d.number == n).map_or(String::new(), |d| match d.solid {
            Some(solid) => format!("{}  {}", if solid { "SSD" } else { "HDD" }, percent(d.busy)),
            None => percent(d.busy),
        }),
        Meter::Network => format!("↓ {}  ↑ {}", speed(st.stats.down), speed(st.stats.up)),
        Meter::Graphics(n) => st.tm.machine.graphics.get(n).map_or(String::new(), |g| match g.heat {
            Some(t) => format!("{} ({})", percent(g.busy), heat(st, t)),
            None => percent(g.busy),
        }),
    }
}
fn model(st: &State, m: Meter) -> String {
    match m {
        Meter::Processor => st.tm.machine.processor.name.clone(),
        Meter::Memory => bytes(st.stats.mem_total),
        Meter::Drive(n) => st.tm.machine.drives.iter().find(|d| d.number == n).map_or(String::new(), |d| d.model.clone()),
        Meter::Network => {
            if st.net.name.is_empty() {
                tr("Not connected").into()
            } else {
                st.net.name.clone()
            }
        }
        Meter::Graphics(n) => st.tm.machine.graphics.get(n).map_or(String::new(), |g| g.name.clone()),
    }
}
type Fact = (&'static str, String);
fn facts(st: &State, m: Meter) -> Vec<Fact> {
    let (p, r) = (&st.tm.machine.processor, &st.tm.machine.memory);
    match m {
        Meter::Processor => vec![
            (tr("Utilization"), percent(st.stats.cpu)),
            (tr("Speed"), clock(p.now)),
            (tr("Base speed"), clock(p.base)),
            (tr("Up time"), up(p.up)),
            (tr("Processes"), count(p.processes)),
            (tr("Threads"), count(p.threads)),
            (tr("Handles"), count(p.handles)),
            (tr("Cores"), format!("{} / {}", p.cores, p.logical)),
            ("L1", bytes(p.cache[0])),
            ("L2", bytes(p.cache[1])),
            ("L3", bytes(p.cache[2])),
        ],
        Meter::Memory => vec![
            (tr("Utilization"), percent(memory(st))),
            (tr("Used"), bytes(st.stats.mem_used)),
            (tr("Available"), bytes(r.available)),
            (tr("Cached"), bytes(r.cached)),
            (tr("Committed"), format!("{} / {}", bytes(r.committed), bytes(r.limit))),
            (tr("Paged pool"), bytes(r.paged)),
            (tr("Non-paged pool"), bytes(r.fixed)),
        ],
        Meter::Drive(n) => st.tm.machine.drives.iter().find(|d| d.number == n).map_or(vec![], |d| {
            let mut out = vec![(tr("Utilization"), percent(d.busy)), (tr("Read speed"), speed(d.read)), (tr("Write speed"), speed(d.write)), (tr("Capacity"), bytes(d.size))];
            let free: u64 = st.stats.disks.iter().filter(|x| d.letters.contains(x.letter)).map(|x| x.free).sum();
            if free > 0 {
                out.push((tr("Free space"), bytes(free)));
            }
            out
        }),
        Meter::Network => vec![(tr("Download"), speed(st.stats.down)), (tr("Upload"), speed(st.stats.up))],
        Meter::Graphics(n) => st.tm.machine.graphics.get(n).map_or(vec![], |g| {
            let mut out = vec![(tr("Utilization"), percent(g.busy))];
            if g.total > 0 {
                out.push((tr("Graphics memory"), format!("{} / {}", bytes(g.used), bytes(g.total))));
            }
            if let Some(t) = g.heat {
                out.push((tr("Temperature"), heat(st, t)));
            }
            out
        }),
    }
}

fn past(st: &State, m: Meter) -> (Vec<Vec<f32>>, Option<f64>) {
    let empty = Default::default();
    let all = st.tm.past.get(&m).unwrap_or(&empty);
    let filled = |v: Vec<f32>| [vec![0.0; PAST.saturating_sub(v.len())], v].concat();
    if m == Meter::Network {
        let top = all.iter().flat_map(|v| [v.0, v.1]).fold(64.0 * 1024.0, f32::max);
        let one = |k: fn(&(f32, f32)) -> f32| filled(all.iter().map(|v| k(v) / top).collect());
        return (vec![one(|v| v.0), one(|v| v.1)], Some(top as f64));
    }
    (vec![filled(all.iter().map(|v| v.0).collect())], None)
}
fn chart(ui: &mut Ui, r: Rect, m: Meter, width: f32) {
    let colors = [ui.c.accent, ui.c.good];
    for (n, v) in past(ui.st, m).0.iter().enumerate() {
        ui.p.chart(r, v, width, colors[n], n == 0);
    }
}

fn hardware(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let all = meters(st);
    let chosen = if all.contains(&st.tm.meter) { st.tm.meter } else { Meter::Processor };
    let mut list = a.cut_left(LIST);
    a.cut_left(16.0);
    let each = (list.h / all.len() as f32).min(60.0);
    for m in all {
        let r = list.cut_top(each);
        let r = rect(r.x, r.y, r.w, r.h - 4.0);
        if m == chosen {
            ui.p.fill(r, 13.0, c.card);
        }
        let mut q = r.inset(8.0, 6.0);
        let small = q.cut_left(50.0);
        q.cut_left(10.0);
        ui.p.fill(small, 7.0, c.well);
        chart(ui, small.inset(1.0, 3.0), m, 1.4);
        let label = name(st, m);
        ui.text(&label, rect(q.x, q.cy() - 17.0, q.w, 18.0), 13.0, 600, c.text);
        ui.text(&line(st, m), rect(q.x, q.cy() + 1.0, q.w, 16.0), 11.5, 400, c.dim);
        let s = ui.spot(r, &label, 13.0, Act::Task(Do::Meter(m)));
        s.role = Role::Radio(m == chosen);
        s.detail = line(st, m);
    }

    let mut head = a.cut_top(30.0);
    let label = name(st, chosen);
    let w = ui.p.measure(&label, 20.0, 600) + 12.0;
    ui.text(&label, head.cut_left(w), 20.0, 600, c.text);
    ui.right(&model(st, chosen), rect(head.x, head.y + 4.0, head.w, 22.0), 13.0, 400, c.dim);
    a.cut_top(6.0);
    let facts = facts(st, chosen);
    let mut below = a.cut_bottom(facts.len().div_ceil(4) as f32 * 47.0);
    a.cut_bottom(10.0);
    ui.p.fill(a, 14.0, c.well);
    let inner = a.inset(2.0, 10.0);
    for n in 1..4 {
        ui.p.fill(rect(a.x + 12.0, inner.y + inner.h * n as f32 / 4.0, a.w - 24.0, 1.0), 0.5, c.track.alpha(c.track.a * 0.6));
    }
    chart(ui, inner, chosen, 2.0);
    let top = past(st, chosen).1.map_or_else(|| percent(1.0), speed);
    ui.right(&top, rect(a.x, a.y + 5.0, a.w - 12.0, 14.0), 10.5, 400, c.faint);
    for row in facts.chunks(4) {
        for ((label, value), r) in row.iter().zip(below.cut_top(47.0).columns(4, 8.0)) {
            ui.text(label, rect(r.x + 2.0, r.y + 3.0, r.w, 16.0), 11.5, 400, c.dim);
            let size = if ui.p.measure(value, 15.0, 600) > r.w { 12.0 } else { 15.0 };
            ui.text(value, rect(r.x + 2.0, r.y + 19.0, r.w + 6.0, 22.0), size, 600, c.text);
        }
    }
}


struct Row {
    key: Key,
    inset: bool,
    fold: Option<bool>,
    icon: IconRef,
    name: String,
    cells: Vec<(String, f32)>,
    dim: bool,
}
enum Item {
    Head(String),
    Row(Row),
}
impl Item {
    fn height(&self) -> f32 {
        match self {
            Item::Head(_) => GROUP,
            Item::Row(_) => ROW,
        }
    }
}
struct Column(Col, &'static str, f32, bool);
fn columns(s: Sheet) -> Vec<Column> {
    let c = |col, name, w, right| Column(col, name, w, right);
    match s {
        Sheet::Processes => vec![c(Col::Status, tr("Status"), 142.0, false), c(Col::Cpu, tr("Processor"), 86.0, true), c(Col::Memory, tr("Memory"), 98.0, true), c(Col::Disk, tr("Disk"), 92.0, true)],
        Sheet::Details => vec![
            c(Col::Pid, "PID", 60.0, true),
            c(Col::Status, tr("Status"), 104.0, false),
            c(Col::User, tr("User"), 96.0, false),
            c(Col::Cpu, tr("Processor"), 74.0, true),
            c(Col::Memory, tr("Memory"), 98.0, true),
            c(Col::Arch, tr("Type"), 52.0, false),
            c(Col::Text, tr("Description"), 130.0, false),
        ],
        Sheet::History => vec![c(Col::Today, tr("Today"), 130.0, true), c(Col::Week, tr("Last 7 days"), 150.0, true)],
        Sheet::Startup => vec![c(Col::Status, tr("Status"), 90.0, false), c(Col::User, tr("For"), 110.0, false), c(Col::Text, tr("Program"), 300.0, false)],
        Sheet::Users => vec![c(Col::Status, tr("Status"), 130.0, false), c(Col::Cpu, tr("Processor"), 86.0, true), c(Col::Memory, tr("Memory"), 98.0, true), c(Col::Disk, tr("Disk"), 92.0, true)],
        Sheet::Services => vec![c(Col::Pid, "PID", 64.0, true), c(Col::Status, tr("Status"), 100.0, false), c(Col::Text, tr("Description"), 290.0, false)],
        Sheet::Performance => vec![],
    }
}
fn warm(v: f64, much: f64) -> f32 {
    (v / much).clamp(0.0, 1.0).sqrt() as f32
}
fn numbers(cpu: f32, memory: u64, disk: f64) -> [(String, f32); 3] {
    let quiet = |v: f64, s: String| if v < 1024.0 { "0".into() } else { s };
    [(share(cpu), warm(cpu as f64, 0.5)), (bytes(memory), warm(memory as f64, 2e9)), (quiet(disk, speed(disk)), warm(disk, 5e7))]
}
fn matching(find: &str, words: &[&str]) -> bool {
    find.is_empty() || words.iter().any(|w| w.to_lowercase().contains(find))
}
fn in_windows(exe: &str) -> bool {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase();
    exe.is_empty() || exe.to_lowercase().starts_with(&format!("{windows}\\"))
}
fn condition(p: &Proc) -> &'static str {
    if p.suspended {
        tr("Suspended")
    } else if p.efficient {
        tr("Efficiency mode")
    } else {
        ""
    }
}

fn items(st: &State) -> Vec<Item> {
    let find = st.draft(Field::Tasks).trim().to_lowercase();
    let (col, down) = st.tm.sort;
    let turn = |o: std::cmp::Ordering| if down { o.reverse() } else { o };
    match st.tm.sheet {
        Sheet::Performance => vec![],
        Sheet::Processes => programs(st, &find),
        Sheet::Details => {
            let mut all: Vec<(&Proc, String)> = st.tm.procs.iter().map(|p| (p, label(st, p))).collect();
            all.retain(|(p, l)| matching(&find, &[&p.file, l, &p.pid.to_string(), &p.fixed.user]));
            all.sort_by(|(a, x), (b, y)| {
                let o = match col {
                    Col::Pid => a.pid.cmp(&b.pid),
                    Col::Cpu => a.cpu.total_cmp(&b.cpu),
                    Col::Memory => a.memory.cmp(&b.memory),
                    Col::User => a.fixed.user.cmp(&b.fixed.user),
                    Col::Arch => a.fixed.arch.cmp(b.fixed.arch),
                    Col::Text => x.to_lowercase().cmp(&y.to_lowercase()),
                    Col::Status => a.suspended.cmp(&b.suspended),
                    _ => a.file.to_lowercase().cmp(&b.file.to_lowercase()),
                };
                turn(o).then(a.pid.cmp(&b.pid))
            });
            all.into_iter()
                .map(|(p, l)| {
                    let [cpu, memory, _] = numbers(p.cpu, p.memory, 0.0);
                    let status = if p.suspended { tr("Suspended") } else { tr("Running") };
                    let user = if p.fixed.user.is_empty() { "–".into() } else { p.fixed.user.clone() };
                    Item::Row(Row {
                        key: Key::Process(which(p)),
                        inset: false,
                        fold: None,
                        icon: icon(p.exe()),
                        name: p.file.clone(),
                        cells: vec![(p.pid.to_string(), 0.0), (status.into(), 0.0), (user, 0.0), cpu, memory, (p.fixed.arch.into(), 0.0), (l, 0.0)],
                        dim: p.suspended,
                    })
                })
                .collect()
        }
        Sheet::History => {
            let today = st.today();
            let mut all: HashMap<String, (i64, i64)> = HashMap::new();
            for n in 0..7 {
                for (id, s) in st.screen.top(today.add(-n), usize::MAX) {
                    let e = all.entry(id).or_default();
                    e.1 += s;
                    if n == 0 {
                        e.0 = s;
                    }
                }
            }
            let mut all: Vec<_> = all.into_iter().map(|(id, t)| (st.app_name(&id), id, t)).filter(|x| matching(&find, &[&x.0])).collect();
            all.sort_by(|a, b| {
                let o = match col {
                    Col::Today => a.2 .0.cmp(&b.2 .0),
                    Col::Week => a.2 .1.cmp(&b.2 .1),
                    _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
                };
                turn(o).then(b.2 .1.cmp(&a.2 .1))
            });
            let time = |s: i64| if s > 0 { span(s) } else { "–".into() };
            all.into_iter()
                .map(|(name, id, (day, week))| {
                    Item::Row(Row {
                        key: Key::Program(id.clone()),
                        inset: false,
                        fold: None,
                        icon: IconRef::App(id),
                        name,
                        cells: vec![(time(day), warm(day as f64, 28_800.0)), (time(week), warm(week as f64, 144_000.0))],
                        dim: false,
                    })
                })
                .collect()
        }
        Sheet::Startup => {
            let mut all: Vec<&Entry> = st.tm.startup.iter().filter(|e| matching(&find, &[&e.name, &e.command])).collect();
            all.sort_by(|a, b| {
                let o = match col {
                    Col::Status => b.on.cmp(&a.on),
                    Col::User => a.everybody.cmp(&b.everybody),
                    Col::Text => a.command.to_lowercase().cmp(&b.command.to_lowercase()),
                    _ => std::cmp::Ordering::Equal,
                };
                turn(if o.is_eq() && col == Col::Name { a.name.to_lowercase().cmp(&b.name.to_lowercase()) } else { o })
            });
            all.into_iter()
                .map(|e| {
                    let who = if e.everybody { tr("Everybody") } else { tr("Only you") };
                    Item::Row(Row {
                        key: Key::Startup(e.name.clone(), e.everybody),
                        inset: false,
                        fold: None,
                        icon: icon(&e.exe),
                        name: e.name.clone(),
                        cells: vec![(if e.on { tr("On") } else { tr("Off") }.into(), 0.0), (who.into(), 0.0), (e.exe.clone(), 0.0)],
                        dim: !e.on,
                    })
                })
                .collect()
        }
        Sheet::Users => st
            .tm
            .users
            .iter()
            .filter(|u| matching(&find, &[&u.name]))
            .map(|u| {
                let own = st.tm.procs.iter().filter(|p| p.session == u.session);
                let (cpu, memory, disk) = own.fold((0.0, 0, 0.0), |s, p| (s.0 + p.cpu, s.1 + p.memory, s.2 + p.disk));
                let status = if u.active { tr("Signed in") } else { tr("Disconnected") };
                Item::Row(Row {
                    key: Key::User(u.session),
                    inset: false,
                    fold: None,
                    icon: IconRef::Glyph(g::PERSON),
                    name: u.name.clone(),
                    cells: [vec![(status.into(), 0.0)], numbers(cpu, memory, disk).to_vec()].concat(),
                    dim: !u.active,
                })
            })
            .collect(),
        Sheet::Services => {
            let mut all: Vec<&Service> = st.tm.services.iter().filter(|s| matching(&find, &[&s.name, &s.title]) || !find.is_empty() && s.pid.to_string() == find).collect();
            all.sort_by(|a, b| {
                let o = match col {
                    Col::Pid => a.pid.cmp(&b.pid),
                    Col::Status => (a.status != Status::Running).cmp(&(b.status != Status::Running)),
                    Col::Text => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                    _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                };
                turn(o)
            });
            all.into_iter()
                .map(|s| {
                    let status = match s.status {
                        Status::Running => tr("Running"),
                        Status::Stopped => tr("Stopped"),
                        Status::Changing => tr("One moment"),
                        Status::Paused => tr("Paused"),
                    };
                    let pid = if s.pid > 0 { s.pid.to_string() } else { String::new() };
                    Item::Row(Row {
                        key: Key::Service(s.name.clone()),
                        inset: false,
                        fold: None,
                        icon: IconRef::Glyph(g::SERVICE),
                        name: s.name.clone(),
                        cells: vec![(pid, 0.0), (status.into(), 0.0), (s.title.clone(), 0.0)],
                        dim: s.status == Status::Stopped,
                    })
                })
                .collect()
        }
    }
}
fn icon(exe: &str) -> IconRef {
    if exe.contains('\\') {
        IconRef::App(exe.into())
    } else {
        IconRef::Glyph(g::WINDOW)
    }
}

fn programs(st: &State, find: &str) -> Vec<Item> {
    struct Sum<'a> {
        key: String,
        name: String,
        all: Vec<&'a Proc>,
        cpu: f32,
        memory: u64,
        disk: f64,
    }
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut sums: Vec<Sum> = vec![];
    for p in &st.tm.procs {
        let key = program_of(p);
        let n = *index.entry(key.clone()).or_insert_with(|| {
            sums.push(Sum { key, name: label(st, p), all: vec![], cpu: 0.0, memory: 0, disk: 0.0 });
            sums.len() - 1
        });
        let s = &mut sums[n];
        (s.cpu, s.memory, s.disk) = (s.cpu + p.cpu, s.memory + p.memory, s.disk + p.disk);
        s.all.push(p);
    }
    sums.retain(|s| matching(find, &[&s.name, &s.all[0].file]) || s.all.iter().any(|p| !find.is_empty() && p.pid.to_string() == find));
    let (col, down) = st.tm.sort;
    sums.sort_by(|a, b| {
        let o = match col {
            Col::Cpu => a.cpu.total_cmp(&b.cpu),
            Col::Memory => a.memory.cmp(&b.memory),
            Col::Disk => a.disk.total_cmp(&b.disk),
            Col::Status => condition(a.all[0]).cmp(condition(b.all[0])),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        (if down { o.reverse() } else { o }).then_with(|| a.key.cmp(&b.key))
    });
    let windows: HashSet<String> = st.wins.iter().map(|w| w.exe.to_lowercase()).collect();
    let kind = |s: &Sum| {
        if windows.contains(&s.key) {
            0
        } else if in_windows(s.all[0].exe()) {
            2
        } else {
            1
        }
    };
    let mut out = vec![];
    for (k, title) in [tr("Apps"), tr("Background processes"), tr("Windows processes")].into_iter().enumerate() {
        let group: Vec<&Sum> = sums.iter().filter(|s| kind(s) == k).collect();
        if group.is_empty() {
            continue;
        }
        out.push(Item::Head(format!("{title} ({})", group.len())));
        for s in group {
            let open = st.tm.open.contains(&s.key);
            let first = s.all[0];
            let copies = s.all.iter().filter(|p| !is_helper(p)).count();
            let count = if copies > 1 { format!(" ({copies})") } else { String::new() };
            let all = |f: fn(&Proc) -> bool| s.all.iter().all(|p| f(p));
            let status = if all(|p| p.suspended) {
                tr("Suspended")
            } else if all(|p| p.efficient) {
                tr("Efficiency mode")
            } else {
                ""
            };
            out.push(Item::Row(Row {
                key: Key::Program(s.key.clone()),
                inset: false,
                fold: (s.all.len() > 1).then_some(open),
                icon: icon(first.exe()),
                name: format!("{}{count}", s.name),
                cells: [vec![(status.into(), 0.0)], numbers(s.cpu, s.memory, s.disk).to_vec()].concat(),
                dim: false,
            }));
            if open && s.all.len() > 1 {
                out.extend(s.all.iter().map(|p| {
                    let cells = [vec![(condition(p).to_string(), 0.0)], numbers(p.cpu, p.memory, p.disk).to_vec()].concat();
                    Item::Row(Row { key: Key::Process(which(p)), inset: true, fold: None, icon: icon(p.exe()), name: if is_helper(p) { tr("Helper: brings the Windows taskbar back").into() } else { format!("{}  {}", p.file, p.pid) }, cells, dim: p.suspended })
                }));
            }
        }
    }
    out
}

fn is_helper(p: &Proc) -> bool {
    use std::sync::LazyLock;
    static US: LazyLock<String> = LazyLock::new(|| std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase());
    p.pid != std::process::id() && !US.is_empty() && p.exe().to_lowercase() == *US
}
fn over(c: Color) -> Color {
    if c.contrast(Color::BLACK) >= c.contrast(Color::WHITE) {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

fn tools(st: &State) -> Vec<(char, &'static str, Act)> {
    let Some(key) = &st.tm.chosen else { return vec![] };
    match key {
        Key::Program(_) | Key::Process(_) if matches!(st.tm.sheet, Sheet::Processes | Sheet::Details) => end(st, key).map(|a| (g::STOP, tr("End task"), a)).into_iter().collect(),
        Key::Startup(name, everybody) => st
            .tm
            .startup
            .iter()
            .find(|e| e.name == *name && e.everybody == *everybody)
            .map(|e| (g::POWER, if e.on { tr("Switch off") } else { tr("Switch on") }, Act::Task(Do::Startup(name.clone(), *everybody, !e.on))))
            .into_iter()
            .collect(),
        Key::Service(name) => service_acts(st, name),
        _ => vec![],
    }
}
pub fn service_acts(st: &State, name: &str) -> Vec<(char, &'static str, Act)> {
    let Some(s) = st.tm.services.iter().find(|s| s.name == name) else { return vec![] };
    let ask = |order| Act::Task(Do::Ask(Some(Ask::Stop { name: name.into(), title: s.title.clone(), order })));
    match s.status {
        Status::Stopped => vec![(g::PLAY, tr("Start it"), Act::Task(Do::Service(name.into(), Order::Start)))],
        Status::Running => vec![(g::STOP, tr("Stop it"), ask(Order::Stop)), (g::RESTART, tr("Restart it"), ask(Order::Restart))],
        _ => vec![],
    }
}
fn spared(p: &Proc) -> bool {
    needed(&p.file) || p.pid == std::process::id() || is_helper(p) || smooth_platform::wins::is_shell(p.pid)
}
pub fn end_tree(st: &State, key: &Key) -> Option<Act> {
    let Some(Act::Task(Do::Ask(Some(Ask::End { row, name, which, .. })))) = end(st, key) else { return None };
    let pids: Vec<u32> = which.iter().map(|w| w.0).collect();
    let which = smooth_platform::procs::tree(&st.tm.procs, &pids, spared);
    Some(Act::Task(Do::Ask(Some(Ask::End { row, name, which, tree: true }))))
}
pub fn end(st: &State, key: &Key) -> Option<Act> {
    let (all, name): (Vec<&Proc>, String) = match key {
        Key::Program(k) => {
            let all = st.tm.of(k);
            let name = all.first().map(|p| label(st, p))?;
            (all, name)
        }
        Key::Process(w) => {
            let p = st.tm.process(*w)?;
            (vec![p], format!("{} ({})", p.file, p.pid))
        }
        _ => return None,
    };
    if all.is_empty() || all.iter().any(|p| spared(p)) {
        return None;
    }
    Some(Act::Task(Do::Ask(Some(Ask::End { row: key.clone(), name, which: all.into_iter().map(which).collect(), tree: false }))))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut nav = a.cut_left(NAV);
    a.cut_left(16.0);
    let title = super::settings::island_name(smooth_core::config::Island::TaskManager);
    ui.text(title, nav.cut_top(34.0).inset(10.0, 0.0), 15.0, 600, c.text);
    nav.cut_top(8.0);
    for s in Sheet::ALL {
        let r = nav.cut_top(38.0);
        let r = rect(r.x, r.y, r.w, r.h - 3.0);
        let on = s == st.tm.sheet;
        if on {
            ui.p.fill(r, 11.0, c.card);
            ui.p.fill(rect(r.x, r.cy() - 8.0, 3.0, 16.0), 1.5, c.accent);
        }
        let mut q = r.inset(12.0, 0.0);
        ui.p.icon(s.glyph(), q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(10.0);
        ui.text(s.name(), q, 13.0, if on { 600 } else { 400 }, c.text);
        ui.spot(r, s.name(), 11.0, Act::Task(Do::Page(s))).role = Role::Radio(on);
    }
    let r = nav.cut_bottom(35.0);
    let mut q = r.inset(12.0, 0.0);
    ui.p.icon(g::WINDOW, q.cut_left(18.0), 14.0, c.dim);
    q.cut_left(10.0);
    ui.text(tr("Open the original"), q, 12.5, 400, c.dim);
    ui.spot(r, tr("Open the original"), 11.0, Act::Url("taskmgr.exe".into()));

    let mut head = a.cut_top(34.0);
    a.cut_top(10.0);
    let mut right = |ui: &mut Ui, glyph: char, label: &str, act: Act| {
        let w = ui.p.measure(label, 12.5, 600) + 44.0;
        ui.button(head.cut_right(w), Some(glyph), label, Kind::Normal, act);
        head.cut_right(7.0);
    };
    right(ui, g::ADD, tr("Run new task"), Act::Task(Do::Run));
    for (glyph, label, act) in tools(st).into_iter().rev() {
        right(ui, glyph, label, act);
    }
    if st.tm.sheet == Sheet::Performance {
        ui.text(st.tm.sheet.name(), head, 16.0, 600, c.text);
        return hardware(ui, a);
    }
    head.cut_right(5.0);
    ui.field(head, Field::Tasks, tr("Search by name or PID"), Some(g::SEARCH), 13.5);

    let columns = columns(st.tm.sheet);
    let tall = matches!(st.tm.sheet, Sheet::Processes);
    let bar = a.cut_top(if tall { 42.0 } else { 26.0 });
    let mut h = rect(bar.x, bar.y, bar.w - LANE, bar.h).inset(10.0, 0.0);
    let totals = if tall { total(st) } else { vec![] };
    for (n, Column(col, name, w, right)) in columns.iter().enumerate().rev() {
        let r = h.cut_right(*w);
        heading(ui, r, *col, name, *right, totals.get(n).map(String::as_str));
    }
    heading(ui, h, Col::Name, tr("Name"), false, None);
    ui.p.fill(rect(a.x, a.y, a.w, 1.0), 0.0, c.line);
    a.cut_top(3.0);

    let items = items(st);
    let empty = match st.tm.sheet {
        _ if !items.is_empty() => None,
        _ if !st.draft(Field::Tasks).trim().is_empty() => Some((g::SEARCH, tr("Nothing found"), st.draft(Field::Tasks))),
        Sheet::History => Some((g::HISTORY, tr("Nothing recorded yet"), "")),
        Sheet::Startup => Some((g::SPEED, tr("Nothing here yet"), "")),
        _ => Some((g::TASKS, tr("One moment"), "")),
    };
    if let Some((glyph, title, sub)) = empty {
        return ui.empty(a, glyph, title, sub);
    }
    ui.out.body = Some((a, items.iter().map(Item::height).sum()));
    ui.out.bar = true;
}
fn total(st: &State) -> Vec<String> {
    let disk = st.tm.machine.drives.iter().map(|d| d.busy).fold(0.0, f32::max);
    vec![String::new(), percent(st.stats.cpu), percent(memory(st)), percent(disk)]
}
fn heading(ui: &mut Ui, r: Rect, col: Col, name: &str, right: bool, total: Option<&str>) {
    let c = ui.c;
    let (by, down) = ui.st.tm.sort;
    let on = by == col;
    let mut q = rect(r.x + 4.0, r.bottom() - 22.0, r.w - 8.0, 18.0);
    if let Some(t) = total.filter(|t| !t.is_empty()) {
        ui.right(t, rect(q.x, r.y, q.w, 20.0), 14.0, 600, c.text);
    }
    let color = if on { c.accent } else { c.dim };
    let mark = if down { g::DOWN } else { g::UP };
    if on && right {
        let w = ui.p.measure(name, 12.0, 600) + 14.0;
        ui.p.icon(mark, rect(q.right() - w, q.y, 10.0, q.h), 8.0, color);
    }
    if right {
        ui.right(name, q, 12.0, 600, color);
    } else {
        ui.text(name, q, 12.0, 600, color);
        if on {
            q.cut_left(ui.p.measure(name, 12.0, 600) + 5.0);
            ui.p.icon(mark, q.cut_left(10.0), 8.0, color);
        }
    }
    ui.spot(rect(r.x, r.y, r.w, r.h - 2.0), name, 8.0, Act::Task(Do::Sort(col))).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let columns = columns(st.tm.sheet);
    let mut a = ui.p.area();
    a.cut_right(LANE);
    for item in items(st) {
        let r = a.cut_top(item.height());
        let row = match item {
            Item::Head(t) => {
                ui.text(&t, r.inset(10.0, 0.0), 14.0, 600, c.text);
                continue;
            }
            Item::Row(row) => row,
        };
        if asks(st, &row.key) {
            question(ui, r);
            continue;
        }
        let chosen = st.tm.chosen.as_ref() == Some(&row.key);
        let seen = ui.p.sees(r);
        let mut q = r.inset(10.0, 0.0);
        let numbers: f32 = columns.iter().map(|c| c.2).sum();
        let whole = ui.spot(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), &row.name, 9.0, Act::Task(Do::Choose(row.key.clone())));
        whole.role = Role::Radio(chosen);
        whole.alt = Act::Open(What::Menu(Menu::Task(row.key.clone())));
        whole.detail = row.cells.iter().map(|c| c.0.as_str()).filter(|c| !c.is_empty()).collect::<Vec<_>>().join(", ");
        if let Some(open) = row.fold {
            let Key::Program(key) = &row.key else { continue };
            let b = rect(q.x - 6.0, r.y, 22.0, r.h);
            if seen {
                ui.p.icon(if open { g::DOWN } else { g::RIGHT }, b, 9.0, c.dim);
            }
            ui.spot(b, if open { tr("Fold") } else { tr("Unfold") }, 6.0, Act::Task(Do::Expand(key.clone())));
        }
        if !seen {
            continue;
        }
        if chosen {
            ui.p.fill(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), 9.0, c.accent.alpha(0.16));
        }
        for (Column(_, _, w, right), (text, warmth)) in columns.iter().zip(&row.cells).rev() {
            let cell = q.cut_right(*w);
            if *warmth > 0.02 {
                ui.p.fill(rect(cell.x + 2.0, r.y + 2.0, cell.w - 2.0, r.h - 4.0), 6.0, c.accent.alpha(0.05 + 0.3 * warmth));
            }
            let t = rect(cell.x + 4.0, cell.y, cell.w - 8.0, cell.h);
            if *right {
                ui.right(text, t, 12.5, 400, if *warmth > 0.0 { c.text } else { c.dim });
            } else {
                ui.text(text, t, 12.5, 400, c.dim);
            }
        }
        debug_assert!(numbers < r.w);
        if matches!(st.tm.sheet, Sheet::Processes) {
            q.cut_left(if row.inset { 38.0 } else { 18.0 });
        }
        ui.picture(&row.icon, q.cut_left(20.0).center(18.0, 18.0));
        q.cut_left(9.0);
        ui.text(&row.name, q, 13.0, 400, if row.dim { c.dim } else { c.text });
    }
}
fn asks(st: &State, key: &Key) -> bool {
    match &st.tm.ask {
        Some(Ask::End { row, .. }) => row == key,
        Some(Ask::Stop { name, .. }) => *key == Key::Service(name.clone()),
        None => false,
    }
}
fn question(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let (text, yes) = match &ui.st.tm.ask {
        Some(Ask::End { name, tree: false, .. }) => (tr("End {}? What is not saved is lost.").replace("{}", name), tr("End task")),
        Some(Ask::End { name, .. }) => (tr("End {} and all it has started? What is not saved is lost.").replace("{}", name), tr("End task")),
        Some(Ask::Stop { title, order: Order::Restart, .. }) => (tr("Restart {}? What needs it stops for a moment.").replace("{}", title), tr("Restart it")),
        Some(Ask::Stop { title, .. }) => (tr("Stop {}? What needs it stops working.").replace("{}", title), tr("Stop it")),
        None => return,
    };
    ui.p.fill(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), 9.0, c.bad.alpha(0.14));
    let mut q = r.inset(10.0, 0.0);
    let w = ui.p.measure(yes, 12.5, 600) + 26.0;
    let b = q.cut_right(w).center(w, 25.0);
    ui.p.fill(b, 12.5, c.bad);
    ui.center(yes, b, 12.5, 600, over(c.bad));
    ui.spot(b, yes, 12.5, Act::Task(Do::Sure));
    q.cut_right(7.0);
    let w = ui.p.measure(tr("Cancel"), 12.5, 600) + 26.0;
    ui.button(q.cut_right(w).center(w, 25.0), None, tr("Cancel"), Kind::Normal, Act::Task(Do::Ask(None)));
    q.cut_right(8.0);
    ui.text(&text, q, 12.5, 600, c.text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::edit::TextBox;
    use smooth_platform::machine::*;
    use smooth_platform::procs::Fixed;

    fn process(pid: u32, parent: u32, exe: &str, cpu: f32, memory: u64) -> Proc {
        let file = exe.rsplit('\\').next().unwrap().to_string();
        Proc {
            pid,
            parent,
            created: pid as i64,
            file,
            cpu,
            memory,
            session: 1,
            threads: 1,
            fixed: Fixed { exe: if exe.contains('\\') { exe.into() } else { String::new() }, ..Default::default() }.into(),
            ..Default::default()
        }
    }
    fn example() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.tm.machine.drives = vec![Drive { number: 0, letters: "D:".into(), ..Default::default() }, Drive { number: 1, letters: "C: E:".into(), solid: Some(true), busy: 0.5, ..Default::default() }];
        st.tm.machine.graphics = vec![Graphics { name: "Card".into(), busy: 0.37, heat: Some(48.2), ..Default::default() }];
        st.tm.procs =
            vec![process(10, 1, r"C:\Apps\Chat.exe", 0.1, 100), process(11, 10, r"C:\Apps\chat.exe", 0.2, 300), process(20, 1, r"C:\Tools\sync.exe", 0.0, 900), process(30, 1, "csrss.exe", 0.0, 5)];
        st.wins.push(smooth_platform::wins::Win { hwnd: 1, title: "Chat".into(), aumid: String::new(), exe: r"C:\Apps\Chat.exe".into(), pid: 10, minimized: false, monitor: 1 });
        st
    }
    fn shown(st: &State) -> Vec<String> {
        items(st)
            .iter()
            .map(|i| match i {
                Item::Head(t) => t.clone(),
                Item::Row(r) => r.name.clone(),
            })
            .collect()
    }

    #[test]
    fn programs_stand_in_three_groups_and_unfold() {
        let mut st = example();
        st.tm.sheet = Sheet::Processes;
        assert_eq!(shown(&st), ["Apps (1)", "Chat (2)", "Background processes (1)", "sync", "Windows processes (1)", "csrss"]);
        st.tm.open.insert(r"c:\apps\chat.exe".into());
        assert_eq!(shown(&st)[1..4], ["Chat (2)", "Chat.exe  10", "chat.exe  11"]);
        st.drafts.insert(Field::Tasks, TextBox::new("20"));
        assert_eq!(shown(&st), ["Background processes (1)", "sync"], "by its number");
    }
    #[test]
    fn every_process_is_under_details_in_the_chosen_order() {
        let mut st = example();
        st.tm.sheet = Sheet::Details;
        st.tm.sort_by(Col::Memory);
        assert_eq!(shown(&st), ["sync.exe", "chat.exe", "Chat.exe", "csrss.exe"]);
        st.tm.sort_by(Col::Memory);
        assert_eq!(shown(&st)[0], "csrss.exe");
        st.tm.sort_by(Col::Name);
        assert_eq!(st.tm.sort, (Col::Name, false));
    }
    #[test]
    fn what_windows_needs_and_this_program_cannot_be_ended() {
        let mut st = example();
        assert!(end(&st, &Key::Process((30, 30))).is_none());
        st.tm.procs.push(process(std::process::id(), 1, r"C:\x\own.exe", 0.0, 1));
        assert!(end(&st, &Key::Program(r"c:\x\own.exe".into())).is_none());
        assert!(end(&st, &Key::Process((99, 99))).is_none(), "gone");
        let Some(Act::Task(Do::Ask(Some(Ask::End { which, name, .. })))) = end(&st, &Key::Program(r"c:\apps\chat.exe".into())) else { panic!() };
        assert_eq!((which, name.as_str()), (vec![(10, 10), (11, 11)], "Chat"));
    }
    #[test]
    fn a_tree_is_offered_for_all_that_can_be_ended() {
        let mut st = example();
        let tree = |st: &State, key: Key| match end_tree(st, &key) {
            Some(Act::Task(Do::Ask(Some(Ask::End { mut which, tree: true, .. })))) => {
                which.sort();
                which
            }
            _ => vec![],
        };
        st.tm.procs.push(process(500, 11, r"C:\x\helper.exe", 0.0, 1));
        st.tm.procs.push(process(501, 500, r"C:\x\deep.exe", 0.0, 1));
        st.tm.procs.push(process(std::process::id(), 11, r"C:\x\own.exe", 0.0, 1));
        assert_eq!(tree(&st, Key::Program(r"c:\apps\chat.exe".into())), [(10, 10), (11, 11), (500, 500), (501, 501)]);
        assert_eq!(tree(&st, Key::Process((501, 501))), [(501, 501)], "also with nothing below it");
        assert!(tree(&st, Key::Process((30, 30))).is_empty());
    }
    #[test]
    fn a_page_only_asks_for_what_it_shows() {
        let mut t = Tasks::default();
        assert_eq!(t.need(), Need { procs: false, services: false, startup: false });
        t.sheet = Sheet::Users;
        assert!(t.need().procs && !t.need().services);
        for s in Sheet::ALL {
            assert!(columns(s).iter().map(|c| c.2).sum::<f32>() < SIZE.0 - NAV - 190.0, "{s:?} leaves room for the name");
        }
    }
    #[test]
    fn everything_in_the_computer_is_listed() {
        let mut st = example();
        assert_eq!(meters(&st), [Meter::Processor, Meter::Memory, Meter::Drive(0), Meter::Drive(1), Meter::Network, Meter::Graphics(0)]);
        assert_eq!(readings(&st).len(), 6);
        assert_eq!(name(&st, Meter::Drive(1)), "Disk 1 (C: E:)");
        assert_eq!(line(&st, Meter::Drive(1)), "SSD  50%");
        assert_eq!(line(&st, Meter::Graphics(0)), "37% (48 °C)");
        st.cfg.weather.units = smooth_core::config::Units::Fahrenheit;
        assert_eq!(line(&st, Meter::Graphics(0)), "37% (119 °F)");
        assert_eq!(name(&st, Meter::Graphics(0)), "Graphics", "a number only when there are several");
        assert!(facts(&st, Meter::Drive(7)).is_empty() && line(&st, Meter::Drive(7)).is_empty());
    }
    #[test]
    fn numbers_can_be_read() {
        assert_eq!(up(31_510), "8:45:10");
        assert_eq!(up(86_400 + 61), "1:00:01:01");
        assert_eq!(count(131_692), "131\u{202F}692");
        assert_eq!((count(7), count(1000)), ("7".into(), "1\u{202F}000".into()));
        assert_eq!(clock(3593), "3.59 GHz");
    }
    #[test]
    fn a_chart_always_covers_a_minute() {
        let mut st = example();
        st.tm.past.insert(Meter::Network, [(1e6, 5e5)].into());
        let (lines, top) = past(&st, Meter::Network);
        assert_eq!((lines.len(), lines[0].len(), lines[0][PAST - 1], lines[1][PAST - 1]), (2, PAST, 1.0, 0.5));
        assert_eq!(top, Some(1e6));
        assert_eq!(past(&st, Meter::Memory).0[0], vec![0.0; PAST]);
    }
}
