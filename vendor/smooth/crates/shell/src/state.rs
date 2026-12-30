use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island, Theme};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::notch::Activity;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    Clips,
    Shot,
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    Windows(String),
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Note,
    Notch(crate::notch::Face),
    Card(Box<crate::views::desk::Card>),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    Uninstall(String),
    File(String),
    Bar,
    Shelf,
    Power,
    Language,
    Stash(u64),
    Note(u32),
    Task(crate::views::taskman::Key),
    Priority(crate::views::taskman::Which),
    Affinity(crate::views::taskman::Which),
    Card(usize),
    Tray(Option<u32>, String),
    Maker(smooth_platform::makers::Maker, String),
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Notch,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 12] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Notch, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    Limits,
    Name,
    Font,
    Filter,
    Clips,
    Setting,
    Tasks,
    Device,
    Desk,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    ShelfTint,
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    Shelf,
    Shadow,
    IconSize,
    Voice,
    Notch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

pub type Change = Rc<dyn Fn(&mut Config)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Private(String),
    Web,
    WebWindow,
    WebClose,
    WebAsk,
    Browser(&'static str),
    VoiceMute(bool),
    VoiceOpen,
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Desk(crate::desk::Do),
    Notch(crate::notch::Do),
    Task(crate::views::taskman::Do),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    TestNote,
    NameDevice(String),
    DownloadShow(Option<String>),
    DownloadPause(String, bool),
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Setting(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    Sender,
    Thread(String),
    Update,
    Open(String),
}

#[derive(Clone, Debug, Default)]
pub struct Update {
    pub release: Option<Release>,
    pub stage: Stage,
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    Ready,
    Failed(String),
}
impl Update {
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    pub away: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    pub accent: Color,
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub badges: HashMap<isize, Rc<Bitmap>>,
    pub progress: HashMap<isize, os::tray::Progress>,
    pub numbers: os::badges::Numbers,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub devices: Vec<os::batteries::Device>,
    pub downloads: Vec<os::downloads::Download>,
    pub download_open: Option<String>,
    pub web_full: Vec<(&'static str, Instant)>,
    pub naming: Option<String>,
    pub voice: Option<os::voice::Call>,
    pub voice_mark: Option<os::voice::Mark>,
    pub browsers: Vec<os::browsers::Browser>,
    pub web_ask: Option<Option<String>>,
    pub web_small: bool,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub mood: u8,
    pub strain: (u8, u8),
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,
    pub tm: crate::views::taskman::Tasks,
    pub desk: crate::desk::DeskState,
    pub lock_source: os::lockscreen::Source,
    pub notch: crate::notch::NotchState,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub steam: Option<os::steam::Steam>,
    pub games: Option<Vec<os::steam::Game>>,
    pub toast: Option<Toast>,
    pub line: crate::notes::Line,
    pub note_step: crate::notes::Step,
    pub note_time: Duration,
    pub note_held: bool,
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    pub tasks_of_windows: Vec<smooth_platform::tasks::Task>,
    pub clips: Vec<u64>,
    pub sort: Sort,
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub heading: isize,
    pub monitor: isize,
    pub main: isize,
    pub claude_ready: bool,
    pub connected: Vec<(String, String)>,
    pub autostart: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mic {
    Deaf,
    Muted,
    Open,
    Talking,
}

impl Mic {
    pub fn number(self) -> u8 {
        match self {
            Mic::Open => 1,
            Mic::Talking => 2,
            Mic::Muted => 3,
            Mic::Deaf => 4,
        }
    }
    pub fn off(self) -> Option<&'static str> {
        match self {
            Mic::Deaf => Some(smooth_core::i18n::tr("Sound and microphone muted")),
            Mic::Muted => Some(smooth_core::i18n::tr("Microphone muted")),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WebLoad {
    Part(Option<f32>),
    All,
}
fn web_load(all: &[os::downloads::Download], full: &[(&'static str, Instant)], browser: &str) -> Option<WebLoad> {
    use smooth_core::config::DownloadSource;
    let own: Vec<_> = all.iter().filter(|d| d.source == DownloadSource::Browsers && (d.from == browser || d.from == "Browser")).collect();
    if own.is_empty() {
        return full.iter().any(|f| f.0 == browser || f.0 == "Browser").then_some(WebLoad::All);
    }
    let known: Vec<_> = own.iter().filter_map(|d| Some((d.done, d.total?))).collect();
    let (done, total) = known.iter().fold((0, 0), |s, d| (s.0 + d.0, s.1 + d.1));
    Some(WebLoad::Part((total > 0).then(|| (done as f64 / total as f64).min(0.99) as f32)))
}

impl State {
    pub fn voice_state(&self) -> Mic {
        use os::voice::Mark;
        let Some(c) = &self.voice else { return Mic::Open };
        match self.voice_mark {
            Some(Mark::Deaf) => Mic::Deaf,
            _ if c.muted => Mic::Muted,
            Some(Mark::Muted) => Mic::Muted,
            Some(Mark::Talking) => Mic::Talking,
            Some(_) => Mic::Open,
            None if c.talking => Mic::Talking,
            None => Mic::Open,
        }
    }
    pub fn windows_accent(&self) -> Option<Color> {
        let dark = match self.cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => self.look.dark,
        };
        self.look.accent.map(|(on_dark, on_light)| if dark { smooth_core::color::readable(smooth_core::color::rgb(on_dark)) } else { smooth_core::color::rgb(on_light) })
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            badges: Default::default(),
            progress: Default::default(),
            numbers: Default::default(),
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            devices: vec![],
            downloads: vec![],
            download_open: None,
            web_full: vec![],
            naming: None,
            voice: None,
            voice_mark: None,
            browsers: vec![],
            web_ask: None,
            web_small: false,
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            mood: 0,
            strain: (0, 0),
            traffic: Default::default(),
            top: vec![],
            tm: Default::default(),
            desk: Default::default(),
            lock_source: Default::default(),
            notch: Default::default(),
            notes: vec![],
            notes_denied: false,
            steam: None,
            games: None,
            toast: None,
            line: Default::default(),
            note_step: Default::default(),
            note_time: Duration::from_secs(6),
            note_held: false,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            tasks_of_windows: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            heading: 1,
            monitor: 0,
            main: 0,
            claude_ready: false,
            connected: vec![],
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn badge(&self, t: &Task) -> Option<crate::ui::Badge> {
        if !self.cfg.bar.badges {
            return None;
        }
        let number = |id: &str| self.numbers.get(&id.to_lowercase()).cloned();
        let of_window = || self.wins.iter().filter(|w| t.windows.contains(&w.hwnd)).find_map(|w| number(&w.aumid));
        let picture = t.windows.iter().find_map(|w| self.badges.get(w)).cloned();
        use crate::ui::Badge;
        picture.map(Badge::Picture).or_else(|| number(&t.id).or_else(of_window).map(Badge::Number))
    }
    pub fn progress(&self, t: &Task) -> Option<os::tray::Progress> {
        t.windows.iter().filter_map(|w| self.progress.get(w)).filter(|_| self.cfg.bar.badges).min_by_key(|p| p.percent).copied()
    }
    pub fn first_day(&self) -> usize {
        if self.cfg.general.week_starts_monday {
            0
        } else {
            6
        }
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    pub fn sender(&self, n: &os::notify::Note) -> String {
        self.sender_of(&n.aumid, &n.app)
    }
    pub fn sender_of(&self, id: &str, name: &str) -> String {
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).to_string()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    pub fn web_load(&self, t: &Task) -> Option<WebLoad> {
        if !self.cfg.downloads.ring {
            return None;
        }
        let browser = t.windows.iter().find_map(|h| os::downloads::browser(&self.wins.iter().find(|w| w.hwnd == *h)?.exe))?;
        web_load(&self.downloads, &self.web_full, browser)
    }
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now && !self.cfg.alerts.island && !self.notch_says());
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        let gone = |a| self.cfg.notch.takes(a);
        if self.volume_until.is_some_and(|t| t > now) && !gone(Activity::Volume) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) && !gone(Activity::Messages) {
            Pill::Code
        } else if self.timer.is_some() && !gone(Activity::Timer) {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) && !gone(Activity::Music) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event().filter(|_| !gone(Activity::Events)) {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() && !gone(Activity::Agents) {
            Pill::Agents
        } else if self.track.is_some() && !gone(Activity::Music) {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    pub fn notch_says(&self) -> bool {
        self.toast.as_ref().is_some_and(|t| self.cfg.notch.takes(crate::views::notch::kind_of(t)))
    }
    pub fn download_shown(&self) -> Option<&os::downloads::Download> {
        match self.downloads.as_slice() {
            [one] => Some(one),
            all => all.iter().find(|d| Some(&d.key) == self.download_open.as_ref()),
        }
    }
    pub fn device_name<'a>(&'a self, d: &'a os::batteries::Device) -> &'a str {
        self.cfg.bar.device_names.get(&d.key).map_or(d.name.as_str(), |n| n.as_str())
    }
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn what_the_top_shows_leaves_the_pill_and_comes_back() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let soon = Instant::now() + Duration::from_secs(60);
        let note = os::notify::Note { id: 1, app: "Mail".into(), aumid: "mail".into(), title: "Hello".into(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        let track = os::media::Track { app: String::new(), title: "Song".into(), artist: String::new(), cover: None, playing: true, position: 0.0, duration: 9.0, at: Instant::now(), can_next: false, can_prev: false, can_seek: false, source: Some(0), sources: 1 };
        (st.volume_until, st.timer, st.track) = (Some(soon), Some(Timer { total: 60, ends: soon, paused: None, focus: false }), Some(track));
        st.toast = Some(Toast { note, until: soon, to: To::Sender });
        let all = |st: &mut State| {
            let mut v = vec![st.pill()];
            let (volume, toast, timer) = (st.volume_until.take(), st.toast.take(), st.timer.take());
            v.push(st.pill());
            (st.volume_until, st.toast, st.timer) = (volume, toast, timer);
            v
        };
        assert_eq!(all(&mut st), [Pill::Volume, Pill::Media]);
        st.cfg.notch.on = true;
        assert_eq!(all(&mut st), [Pill::Idle, Pill::Idle], "all of it is at the top");
        st.cfg.notch.toggle(Activity::Messages);
        st.cfg.notch.toggle(Activity::Music);
        assert_eq!(all(&mut st), [Pill::Toast, Pill::Media], "what is switched off there stays here");
        st.cfg.notch = smooth_core::notch::Notch { on: true, bar_too: true, ..Default::default() };
        assert_eq!(all(&mut st), [Pill::Volume, Pill::Media], "on both");
        st.cfg.notch = Default::default();
        assert_eq!(all(&mut st), [Pill::Volume, Pill::Media], "and back");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true, link: None }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false, link: None }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }

    #[test]
    fn the_ring_around_a_browser() {
        use smooth_core::config::DownloadSource;
        use WebLoad::*;
        let one = |from: &'static str, done, total| os::downloads::Download { done, total, ..os::downloads::Download::sample("web:a", DownloadSource::Browsers, from) };
        assert_eq!(web_load(&[], &[], "Edge"), None);
        assert_eq!(web_load(&[one("Edge", 25, Some(100))], &[], "Edge"), Some(Part(Some(0.25))));
        assert_eq!(web_load(&[one("Edge", 25, Some(100))], &[], "Firefox"), None);
        assert_eq!(web_load(&[one("Edge", 25, None)], &[], "Edge"), Some(Part(None)), "a server that does not say it");
        assert_eq!(web_load(&[one("Edge", 100, Some(100)), one("Edge", 100, Some(100))], &[], "Edge"), Some(Part(Some(0.99))), "the browser says when it is done");
        assert_eq!(web_load(&[], &[("Edge", Instant::now())], "Edge"), Some(All));
        assert_eq!(web_load(&[one("Edge", 1, Some(4))], &[("Edge", Instant::now())], "Edge"), Some(Part(Some(0.25))), "the next one has begun");
    }
}
