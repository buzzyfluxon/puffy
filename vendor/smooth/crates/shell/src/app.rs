use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::pane::Wall;
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Behind, NoteOn, Config, DiskShows, Edge, Glass, Hide, Island, MotionSpeed, MotionStyle, Seat, Shelf, StartAt, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    Sheets,
    Web,
    Pill,
    Note,
    Windows,
    Look,
    Cover,
    Tip,
    Unhover,
    Passing,
    Paste,
    Land,
    Level,
    Reveal,
    Haul,
    Full,
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    Update,
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    TrayClick,
    TrayMenu,
    Desk,
    DeskOrder,
    Mist,
    DeskAsk,
    DeskKeep,
    Lock,
    Notch,
    Devices,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

fn connected() -> Vec<(String, String)> {
    let names = util::screen_names();
    let known = util::monitors().into_iter().filter_map(|m| names.iter().find(|n| n.device == m.name));
    known.map(|n| (n.key.clone(), screen_label(n))).collect()
}
fn screen_label(n: &util::ScreenName) -> String {
    let number = n.device.trim_start_matches(|c: char| !c.is_ascii_digit());
    let label = tr("Display {}").replace("{}", number);
    if n.model.is_empty() {
        label
    } else {
        format!("{label}: {}", n.model)
    }
}

fn with_bar(all: Vec<util::Monitor>, off: &[String], names: impl Fn() -> Vec<util::ScreenName>) -> Vec<util::Monitor> {
    if off.is_empty() {
        return all;
    }
    let names = names();
    let is_off = |m: &util::Monitor| names.iter().any(|n| n.device == m.name && off.contains(&n.key));
    if all.iter().all(is_off) {
        return all.into_iter().take(1).collect();
    }
    all.into_iter().filter(|m| !is_off(m)).collect()
}

const GIVE_BACK: u32 = 3;
const FULL: Duration = Duration::from_millis(2600);
const CODE: Duration = Duration::from_secs(45);
const LOOK: u64 = 6 * 60 * 60_000;

#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

struct Passing {
    holder: isize,
    before: isize,
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub batteries: Sender<os::batteries::Cmd>,
    pub voice: Sender<os::voice::Cmd>,
    pub downloads: Sender<os::downloads::Cmd>,
    pub notes: Option<Sender<notify::Cmd>>,
    pub badges: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Run {
    pub trial: bool,
    pub hands_off: bool,
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    pub walls: HashMap<isize, Rc<Bitmap>>,
    used_up: HashMap<(String, String, i64), f32>,
    agents_at: Option<(u64, std::time::SystemTime)>,
    pub hover: Option<(isize, Slot, Option<Place>)>,
    pub pointer: Option<(isize, f32, f32)>,
    pub last: (i32, i32),
    pub switch_cursor: Option<(i32, i32)>,
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    pub focus_name: String,
    pub key_used: bool,
    pub soft: bool,
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    pub revealed: Option<isize>,
    pub game: bool,
    visible: bool,
    listening: Option<String>,
    used: (String, i64),
    said: (String, Instant),
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    bubble: (isize, smooth_core::bubble::Bubble),
    pub sketch: Option<u64>,
    pub taking: Option<crate::clips::Taking>,
    pub reveal: bool,
    apps_at: Option<Instant>,
    apps_again: Vec<u64>,
    memory: Memory,
    pins_were: Vec<String>,
    steam: Option<os::steam::Watch>,
    loads_told: bool,
    pub mixes: bool,
    watched: Option<bool>,
    voice_told: (Vec<String>, (bool, bool)),
    voice_view: Option<(isize, Option<u8>)>,
    pub web_pending: Option<crate::web::Pending>,
    pub web_window: Option<(isize, &'static str)>,
    pub web_known: Option<std::collections::HashSet<isize>>,
    pub web_homes: crate::web::Homes,
    pub desk: crate::desk::Desk,
    pub lock: crate::lock::Lock,
    pub notch: crate::notch::Notch,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

fn shown(code: &'static str) -> &'static str {
    smooth_core::i18n::offered().find(|l| l.code == code).map_or("en", |l| l.code)
}
fn shared(apps: &[os::apps::App]) -> Vec<&str> {
    apps.iter().map(|a| if a.shared { a.name.as_str() } else { "" }).collect()
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host(run.trial)?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.steam = Some(Island::Steam).filter(|i| st.cfg.bar.order.contains(i)).and_then(|_| os::steam::now());
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net), std::sync::Arc::new(|()| ())),
            batteries: os::batteries::start(link.post(Msg::Batteries)),
            voice: os::voice::start(link.post(Msg::Voice)),
            downloads: os::downloads::start(link.post(Msg::Downloads)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            badges: st.cfg.bar.badges.then(|| os::badges::start(link.post(Msg::Numbers))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            game: false,
            visible: true,
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            steam: None,
            loads_told: false,
            mixes: false,
            watched: None,
            voice_told: Default::default(),
            voice_view: os::voiceview::viewer().filter(|_| !run.trial).map(|h| (h, None)),
            web_pending: None,
            web_window: None,
            web_known: None,
            web_homes: std::sync::Arc::new(std::sync::Mutex::new(store::load(&file("browser-windows.json")))),
            desk: Default::default(),
            lock: Default::default(),
            notch: Default::default(),
            quit: false,
        };
        a.tidy();
        if !a.run.trial && store::read(&file("config.toml")).is_some_and(|t| !Config::knows_the_new(&t)) {
            a.unsaved.config = true;
            a.after(Tick::Save, 1000);
        }
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        os::glassed::put_back_soon(os::glassed::marked_windows());
        a.windows();
        a.build()?;
        a.take_over();
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.desk_sync();
        a.icons_wish();
        a.notch_calls();
        a.after(Tick::Lock, 20_000);
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }


    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    fn settle(&mut self) -> Option<Instant> {
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        let notch = self.notch.tick(now);
        self.timers.iter().map(|t| t.1).chain(next).chain(notch).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        self.desk_refresh(dirty);
        self.notch_refresh();
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        use smooth_core::desk::Kind;
        use smooth_core::notch::Activity;
        let batteries = self.notch_needs(Activity::Devices) || self.desk.shows(Kind::Batteries) || widget == Some(Island::Batteries) || bar && self.st.cfg.bar.order.contains(&Island::Batteries);
        let _ = self.to.batteries.send(os::batteries::Cmd::On(batteries));
        self.demand_voice(bar, widget);
        self.mixer_watch();
        let downloads = self.notch_needs(Activity::Downloads) || matches!(widget, Some(Island::Downloads | Island::Steam)) || bar && self.st.cfg.bar.order.contains(&Island::Downloads);
        let steam = self.st.cfg.bar.order.contains(&Island::Steam);
        if steam != self.steam.is_some() {
            self.steam = steam.then(|| os::steam::Watch::new(self.link.post(Msg::Steam))).flatten();
            if !steam {
                (self.st.steam, self.st.games) = (None, None);
            }
        }
        let ring = bar && self.st.cfg.downloads.ring;
        self.loads_told = downloads;
        let mut sources = if downloads { self.st.cfg.downloads.sources.clone() } else { vec![] };
        if ring && !sources.contains(&smooth_core::config::DownloadSource::Browsers) {
            sources.push(smooth_core::config::DownloadSource::Browsers);
        }
        let _ = self.to.downloads.send(os::downloads::Cmd::Sources(sources));
        let _ = self.to.downloads.send(os::downloads::Cmd::On(downloads || ring));
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::TaskManager);
        let stats = self.desk.shows(Kind::System) || widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        let home = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing || widget == Some(Island::Voice) || self.notch_counts() {
            self.after(Tick::Second, 1000);
        }
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn voice_look(&mut self) {
        let Some(call) = &self.st.voice else { return };
        let file = |p: &str| p.rsplit('\\').next().unwrap_or_default().to_lowercase();
        let theirs = |i: &&tray::Icon| i.available() && util::process_path(tray::owner_pid(i)).is_some_and(|p| file(&p) == file(&call.exe));
        let now = self.st.tray.iter().find(theirs).and_then(|i| i.image.as_deref()).map(os::voice::mark);
        let now = now.filter(|m| *m != os::voice::Mark::Plain || self.st.voice_mark.is_some());
        if self.st.voice_mark != now {
            self.st.voice_mark = now;
            self.dirty |= topic::VOICE;
        }
    }

    fn demand_voice(&mut self, bar: bool, widget: Option<Island>) {
        let on_bar = self.st.cfg.bar.order.contains(&Island::Voice);
        let viewed = self.voice_view.is_some();
        let (above, opened) = self.notch_listens();
        let wanted = on_bar || viewed || widget == Some(Island::Voice) || self.st.cfg.notch.shows(smooth_core::notch::Activity::Voice);
        let mics = if wanted { self.st.in_use.microphone.clone() } else { vec![] };
        let panel = widget == Some(Island::Voice);
        let look = (panel || above || (bar && on_bar || viewed) && self.st.voice.is_some(), panel || opened);
        if mics != self.voice_told.0 {
            let _ = self.to.voice.send(os::voice::Cmd::Mics(mics.clone()));
        }
        if look != self.voice_told.1 {
            let _ = self.to.voice.send(os::voice::Cmd::Look { seen: look.0, panel: look.1 });
        }
        self.voice_told = (mics, look);
        let state = self.st.voice.as_ref().map_or(0, |_| self.st.voice_state().number());
        if let Some((h, _)) = self.voice_view.filter(|v| v.1 != Some(state)) {
            self.voice_view = os::voiceview::say(h, state).then_some((h, Some(state)));
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Web => self.web_pending = None,
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Widget(Island::Voice)) {
                    self.dirty |= topic::VOICE;
                }
                if self.notch_counts() {
                    self.dirty |= topic::MEDIA;
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
                let on_bar = |i| bar && self.st.cfg.bar.order.contains(&i);
                let (disk_bar, tasks_bar) = (on_bar(Island::Disk), on_bar(Island::TaskManager));
                let manager = widget == Some(Island::TaskManager);
                let ask = StatsAsk {
                    disks: self.desk.shows(smooth_core::desk::Kind::System) || widget == Some(Island::Disk) || disk_bar || manager || tasks_bar,
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity || manager || tasks_bar,
                    top: match widget {
                        Some(Island::Memory) => Some(true),
                        Some(Island::Cpu) => Some(false),
                        _ => None,
                    },
                    tasks: manager.then(|| self.st.tm.need()),
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Note => self.note_tick(),
            Tick::Full => {
                self.st.web_full.retain(|f| f.1 > Instant::now());
                self.dirty |= topic::DOWNLOADS;
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.note_over();
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => {
                taskbar::cover_again();
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.agents_wanted() != Agents::Off => {
                let root = smooth_platform::agents::root();
                let there = root.is_some();
                let now = root.and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, if there { 2000 } else { 60_000 });
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if crate::update::ON && self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => {
                self.restyle();
                self.icons_wish();
            }
            Tick::Sheets => self.sheets(false),
            Tick::Display => {
                self.rebuild();
                self.desk_sync();
                self.notch_moved_screens();
            }
            Tick::Notch => self.notch_tick(),
            Tick::Devices => {
                let _ = self.to.batteries.send(os::batteries::Cmd::Look);
            }
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Desk => self.desk_tick(),
            Tick::Mist => self.mist(),
            Tick::DeskOrder => {
                self.desk_order();
                self.desk_look();
            }
            Tick::DeskAsk => {
                self.st.desk.asked = None;
                self.dirty |= topic::VIEW;
            }
            Tick::DeskKeep => self.keep_note(false),
            Tick::Lock => self.lock_renew(),
        }
    }


    fn event(&mut self, e: Ev) {
        if self.desk_event(&e) || self.notch_event(&e) {
            return;
        }
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                if !on && self.tray_click.is_some() {
                    return;
                }
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) && self.st.desk.writing.is_none() {
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
                self.desk_look();
                self.icons_wish();
                if on {
                    self.lock_lit();
                }
            }
            Ev::Locked(on) => {
                self.locked(on);
                self.icons_wish();
            }
            Ev::VoiceView if !self.run.trial => {
                self.voice_view = os::voiceview::viewer().map(|h| (h, None));
                self.dirty |= topic::VOICE;
            }
            Ev::VoiceView => {}
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                self.icons_wish();
                if !self.run.trial {
                    taskbar::forget_told();
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
                self.after(Tick::DeskOrder, 600);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                self.after(Tick::Cover, 1200);
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
                self.lock_ends();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Call(Call::Reload) => {
                match Config::reload(&file("config.toml")) {
                    Some(now) => self.set(|c| *c = now),
                    None => {
                        self.unsaved.config = true;
                        self.save();
                    }
                }
            }
            Ev::Call(Call::Arrange) => self.desk_do(crate::desk::Do::Arrange),
            Ev::Call(Call::Notch) => self.notch_toggle(),
            Ev::Call(Call::Try(what)) => self.notch_try(what),
            Ev::Devices => {
                if self.notch_needs(smooth_core::notch::Activity::Devices) {
                    self.later(Tick::Devices, 1500);
                }
            }
            Ev::Escape(_) => {}
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
            self.notch.raise();
            if self.desk.mist {
                self.desk_order();
            }
        }
        self.after(Tick::Windows, 40);
    }
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 || self.notch.owns(h) {
            return;
        }
        if self.st.active != h {
            self.notch.other_window();
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let held = self.notch_slides();
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                st.track = t;
                self.dirty |= topic::MEDIA;
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..)) || held;
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Voice(mut v) => {
                if let (crate::input::Grab::Slide(Slide::Voice, ..), Some(new), Some(old)) = (&self.grab, &mut v, &st.voice) {
                    new.volume = old.volume;
                }
                let gone = v.is_none();
                if st.voice != v {
                    let new = v.as_ref().map(|c| c.since) != st.voice.as_ref().map(|c| c.since);
                    st.voice = v;
                    self.dirty |= topic::VOICE;
                    if new {
                        self.st.voice_mark = None;
                        self.voice_look();
                    }
                }
                if gone && self.panel() == Some(&What::Widget(Island::Voice)) {
                    self.close(true);
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => {
                self.after(Tick::Windows, 40);
                self.desk_wait();
            }
            Msg::Windows(wins::Change::Foreground) => {
                self.desk_order();
                self.desk_wait();
                self.tray_foreground(false);
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top, report) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                let mem = s.mem_used as f32 / s.mem_total.max(1) as f32;
                let next = if s.cpu > 0.8 { 1 } else if mem > 0.85 { 2 } else { 0 };
                st.strain = if st.strain.0 == next { (next, st.strain.1.saturating_add(1)) } else { (next, 1) };
                if st.strain.1 >= 3 {
                    st.mood = next;
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                if let Some(r) = report {
                    st.tm.machine = r.machine;
                    for (meter, v) in crate::views::taskman::readings(st) {
                        let past = st.tm.past.entry(meter).or_default();
                        past.push_back(v);
                        while past.len() > crate::views::taskman::PAST {
                            past.pop_front();
                        }
                    }
                    if st.tm.ask.is_none() {
                        r.procs.into_iter().for_each(|v| st.tm.procs = v);
                        crate::views::taskman::name_all(st);
                        r.users.into_iter().for_each(|v| st.tm.users = v);
                        r.services.into_iter().for_each(|v| st.tm.services = v);
                        r.startup.into_iter().for_each(|v| st.tm.startup = v);
                    }
                }
                self.dirty |= topic::STATS;
            }
            Msg::Dumped(file, Some(path)) => {
                self.say(tr("The memory of {} is in a file").replace("{}", &file).as_str(), &path);
                util::thread("open", move || util::reveal(&path));
            }
            Msg::Dumped(..) => self.say(tr("Windows did not allow it"), ""),
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Settings(v) => {
                st.tasks_of_windows = v;
                self.refresh_search();
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(|f| crate::search::file_hit(&q, f)));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Refused(what, why) => {
                let name = match what {
                    Session::Lock => tr("Lock"),
                    Session::Sleep => tr("Sleep"),
                    Session::SignOut => tr("Sign out"),
                    Session::Restart => tr("Restart"),
                    Session::ShutDown => tr("Shut down"),
                };
                self.say(&format!("{}: {name}", tr("That did not work")), &why);
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.desk.walls += 1;
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Batteries(v) => {
                self.notch_devices(&v);
                if v != self.st.devices {
                    self.st.devices = v;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Ringing(r) => self.ringing(r),
            Msg::Edge(id, colour) => {
                if let (Some(s), Some(c)) = (self.screens.iter_mut().find(|s| s.m.id == id), colour) {
                    let near = |a: f32, b: f32| (a - b).abs() < 0.03;
                    let same = s.beside.colour.is_some_and(|o| near(o.r, c.r) && near(o.g, c.g) && near(o.b, c.b));
                    if !same && s.beside.window != 0 {
                        s.beside.colour = Some(c);
                        let _ = s.colour_shelf(&self.st, self.motion);
                    }
                }
            }
            Msg::Downloads(r) => self.downloads(r),
            Msg::Steam(s) => {
                self.st.steam = s;
                self.dirty |= topic::DOWNLOADS | topic::VIEW;
            }
            Msg::Games(g) => {
                self.st.games = Some(g);
                self.dirty |= topic::DOWNLOADS;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
            Msg::DeskPicture(n, file) => self.desk_picture(n, file),
            Msg::Idle(on) => self.desk_idle(on),
            Msg::Numbers(all) => {
                self.st.numbers = all;
                self.dirty |= topic::APPS;
            }
            Msg::DeskGone => self.desk_gone(),
            Msg::Unheard(aumid, app) => {
                let id = self.st.sender_of(&aumid, &app);
                self.show(&id);
            }
            Msg::LockBase(b) => self.lock_base(b),
            Msg::LockSet(r) => self.lock_set(r),
        }
    }


    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(shown(smooth_core::i18n::resolve(&cfg.general.language, sys.language)));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => self.st.windows_accent(),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    pub fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    pub fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    fn sheets(&mut self, restyle: bool) {
        let look = &self.st.cfg.look;
        let on = look.any_glass() && !self.solid() && util::win11();
        let which = os::glassed::Which { apps: look.glass_apps.clone(), except: look.glass_except.clone(), also: look.glass_also.clone(), games: self.st.cfg.games.exes.clone() };
        let (dark, from_below) = (self.st.pal.dark, self.st.cfg.bar.edge == Edge::Bottom);
        let spring = self.motion.panel().filter(|_| look.glass_spring);
        let (soft, behind) = (self.motion.closing(), look.glass_behind);
        let look = crate::sheets::Look { which, tint: look.tint, text: look.glass_text, dark, soft, spring, from_below };
        let walls = || {
            let all = if behind == Behind::Wallpaper { util::monitors() } else { vec![] };
            all.iter().filter_map(|m| Wall::new(&self.gfx, (m.x, m.y, m.w, m.h), self.walls.get(&m.id)?).ok()).collect()
        };
        if crate::sheets::sync(&self.gfx, on.then_some(look), walls, restyle) {
            self.later(Tick::Sheets, 1500);
        }
    }
    pub fn restyle(&mut self) {
        self.sheets(true);
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.notch_restyle();
        self.dirty = topic::ALL;
    }
    pub fn busy_screen(&self) -> bool {
        self.game || !self.covered.is_empty()
    }
    pub fn lay_mist(&mut self, on: bool) {
        let solid = self.solid();
        for s in &mut self.screens {
            let _ = s.mist(self.motion, on, solid, self.walls.get(&s.m.id));
        }
    }
    pub fn wallpaper(&self) {
        let look = &self.st.cfg.look;
        let behind = look.any_glass() && look.glass_behind == Behind::Wallpaper && util::win11();
        let cards = self.st.cfg.desktop.on || self.st.cfg.desktop.blur;
        let v = if behind || cards || self.wallpaper_glass() || crate::hall::wanted(&self.st.cfg) { util::monitors().iter().map(|m| (m.id, m.x, m.y, m.w, m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => with_bar(all, &self.st.cfg.bar.screens_off, util::screen_names),
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn share_taskbar(&self) {
        if !self.run.trial && self.run.screens == 0 {
            let ours: Vec<isize> = self.monitors().iter().map(|m| m.id).collect();
            taskbar::leave(util::monitors().iter().map(|m| m.id).filter(|id| !ours.contains(id)).collect());
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        self.share_taskbar();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            self.share_taskbar();
            if !self.run.trial {
                taskbar::cover();
                self.after(Tick::Cover, 1500);
            }
            for s in &self.screens {
                s.put_back();
            }
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
            }
            return;
        }
        self.start_over();
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
            if !self.run.trial {
                self.after(Tick::Cover, 1500);
            }
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.notch_moved_screens();
        self.look_around();
    }

    fn instead_of_bubble(&mut self) {
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        keys::publish();
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::needs_place(self.needs_place());
            taskbar::hide();
            self.after(Tick::Cover, 500);
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    fn reserves(&self) -> bool {
        let c = &self.st.cfg;
        c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial
    }
    fn needs_place(&self) -> bool {
        let on = self.reserves();
        !self.screens.iter().all(|s| s.covers_taskbar(&self.st, on))
    }
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered || c.bar.shelf == Shelf::Maximised, Relaxed);
        let on = self.reserves();
        if c.general.replace_taskbar && !self.run.trial && taskbar::needs_place(self.needs_place()) {
            taskbar::cover_again();
        }
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
        if on {
            self.after(Tick::Display, 1500);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
            if self.st.tasks_of_windows.is_empty() {
                jobs::settings(&self.link);
            }
        }
    }
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if !matches!(self.panel(), Some(What::Start | What::Widget(Island::Find))) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps, &shared);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.hall_closed();
        self.sheets(false);
        self.activated();
        self.web_arrived();
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
        self.notch_look();
        self.desk_order();
        self.desk_look();
    }
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            let open = self.shown.panel.as_ref().is_some_and(|p| p.monitor == id);
            self.screens[n].vanish(self.game && full && !open);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || self.st.toast.is_some() && self.shown.notes.contains(&id) || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
            let wanted = match self.st.cfg.bar.shelf {
                Shelf::Never => false,
                Shelf::Always => true,
                Shelf::Open => self.st.wins.iter().any(|w| w.monitor == id && !w.minimized),
                Shelf::Maximised => self.st.wins.iter().any(|w| w.monitor == id && !w.minimized && wins::maximised(w.hwnd)),
            };
            let s = &mut self.screens[n];
            let on = wanted && !full && s.side == Side::Here;
            let _ = s.lay_shelf(&self.st, self.motion, on);
            self.look_beside(n, on);
            let _ = self.screens[n].colour_shelf(&self.st, self.motion);
        }
    }
    fn look_beside(&mut self, n: usize, on: bool) {
        const AGAIN: Duration = Duration::from_millis(1900);
        let (id, m) = (self.screens[n].m.id, self.screens[n].m.clone());
        if !on || self.st.cfg.bar.shelf_colour != "app" || self.run.hands_off {
            self.screens[n].beside = Default::default();
            return;
        }
        if !self.visible {
            return;
        }
        let (_, top, _, bottom) = self.screens[n].area(&self.st);
        let line = if self.st.cfg.bar.edge == Edge::Bottom { top.min(m.y + m.h) - 6 } else { bottom + 4 };
        let window = self.st.wins.iter().find(|w| w.monitor == id && !w.minimized && wins::reaches(w.hwnd, id, (m.x, line, m.x + m.w, line + 2))).map_or(0, |w| w.hwnd);
        let b = &mut self.screens[n].beside;
        if window == 0 {
            *b = Default::default();
            return;
        }
        let other = std::mem::replace(&mut b.window, window) != window;
        if other {
            b.looked = Some(Instant::now());
            self.after(Tick::Look, 320);
            self.after(Tick::Look, 900);
            return;
        }
        let early = b.looked.is_some_and(|t| t.elapsed() < if b.colour.is_some() { AGAIN } else { Duration::from_millis(280) });
        if early || self.shown.panel.as_ref().is_some_and(|p| p.monitor == id) || self.shown.menu.is_some() {
            return;
        }
        self.screens[n].beside.looked = Some(Instant::now());
        jobs::edge_colour(&self.link, id, window, (m.x, line, m.w));
    }
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        let gone = |a| st.cfg.notch.takes(a);
        let code = code && !gone(smooth_core::notch::Activity::Messages);
        st.volume_until.is_some_and(|t| t > now) && !gone(smooth_core::notch::Activity::Volume) || !full && (shot || !st.cfg.alerts.island && !st.notch_says() && st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }


    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) => Island::Status,
            What::Start if crate::overlay::floats(&self.st, &what) => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let set = self.screen(monitor).filter(|_| what == What::Start).and_then(|s| {
            let x = match self.st.cfg.bar.start_at {
                StartAt::Apps | StartAt::Pill => return None,
                StartAt::Left => 0.0,
                StartAt::Middle => s.ctx.w / 2.0,
                StartAt::Right => s.ctx.w,
            };
            Some(rect(x, 0.0, 0.0, 0.0))
        });
        let from = set.or(from).or_else(|| {
            let s = self.screen(monitor)?;
            if !crate::overlay::floats(&self.st, &what) {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        let fresh = self.panel() != Some(&what);
        if fresh && what == What::Widget(Island::Steam) {
            let post = self.link.post(Msg::Games);
            util::thread("games", move || post(os::steam::games()));
        }
        if fresh && what == What::Widget(Island::Downloads) {
            self.st.download_open = None;
        }
        if matches!(what, What::Settings(_)) {
            self.st.drafts.remove(&Field::Setting);
        }
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    pub fn mixer_watch(&mut self) {
        let on = self.mixes || self.notch_plays();
        if self.watched != Some(on) {
            self.watched = Some(on);
            let _ = self.to.audio.send(audio::Cmd::Watch(on));
        }
    }
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        self.mixes = matches!(w, What::Quick(Quick::Sound));
        self.mixer_watch();
        match w {
            What::Widget(Island::Find) => {
                self.load_browsers();
                self.st.web_ask = None;
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
            }
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(i @ (Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::TaskManager)) => {
                self.st.top.clear();
                if *i == Island::TaskManager {
                    self.st.tm.past.clear();
                    let (cpu, net) = (self.st.cpu.iter().map(|v| (*v, 0.0)).collect(), self.st.traffic.clone());
                    self.st.tm.past.extend([(crate::views::taskman::Meter::Processor, cpu), (crate::views::taskman::Meter::Network, net)]);
                    (self.st.tm.ask, self.st.tm.chosen) = (None, None);
                    self.st.tm.labels.clear();
                    self.st.drafts.insert(Field::Tasks, TextBox::default());
                }
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
                self.st.connected = connected();
                self.st.lock_source = os::lockscreen::source();
            }
            _ => {}
        }
    }
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.mixes = false;
        self.mixer_watch();
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
        if self.game {
            self.aside();
        }
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }


    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                let gone: Vec<u32> = self.st.notes.iter().map(|n| n.id).filter(|id| !v.iter().any(|n| n.id == *id)).collect();
                self.st.notes = v;
                let arrived: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id)).cloned().collect();
                self.notch_notes(&arrived, &gone);
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    pub fn place_note(&mut self) {
        let a = &self.st.cfg.alerts;
        if self.st.toast.as_ref().is_some_and(|t| self.st.cfg.notch.shows(crate::views::notch::kind_of(t))) {
            let time = Duration::from_secs(self.st.cfg.notch.seconds as u64);
            let until = Instant::now() + if self.st.line.len() > 0 { time.min(crate::notes::SHORT) } else { time };
            self.st.toast.iter_mut().for_each(|t| t.until = until);
            self.shown.notes.clear();
            return;
        }
        let used = self.st.wins.iter().find(|w| w.hwnd == self.st.active).map_or_else(|| util::monitor_at(self.last.0, self.last.1), |w| w.monitor);
        let main = self.screens.first().map(|s| s.m.id);
        let one = if a.island_on == NoteOn::Active && self.screens.iter().any(|s| s.m.id == used) { Some(used) } else { main };
        let ids = self.screens.iter().map(|s| s.m.id).filter(|id| a.island && (a.island_on == NoteOn::Every || Some(*id) == one) && !self.covered.contains(id));
        self.shown.notes = ids.collect();
    }
    fn downloads(&mut self, r: os::downloads::Report) {
        self.st.downloads = r.all;
        self.dirty |= topic::DOWNLOADS;
        if self.st.cfg.downloads.ring {
            for d in r.ready.iter().filter(|d| d.source == smooth_core::config::DownloadSource::Browsers) {
                self.st.web_full.retain(|f| f.0 != d.from);
                self.st.web_full.push((d.from, Instant::now() + FULL));
                self.after(Tick::Full, FULL.as_millis() as u64 + 20);
            }
        }
        if !self.st.cfg.downloads.tell || !self.loads_told || self.quiet() {
            return;
        }
        for d in r.ready {
            let to = To::Open(crate::views::downloads::place(d.source));
            self.say_then(&tr("{} is ready").replace("{}", &d.name), d.from, |t| t.to = to);
        }
    }
    pub fn test_note(&mut self) {
        let note = notify::Note { id: 0, app: smooth_core::NAME.into(), aumid: String::new(), title: tr("Notification island").into(), body: tr("Notifications appear here").into(), at: util::now(), face: None, click: None, source: None, tray: None, asks: false };
        self.tell(Toast { note, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
    }
    pub fn toast(&mut self, n: notify::Note) {
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        if self.agents_wanted() != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        let above = self.st.cfg.notch.shows(smooth_core::notch::Activity::Messages);
        if (self.st.cfg.alerts.in_pill || self.st.cfg.alerts.island || above) && !self.quiet() {
            self.notch_message(&n);
            self.tell(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
        }
    }
    pub fn say(&mut self, title: &str, body: &str) {
        self.say_then(title, body, |_| {});
    }
    pub fn say_then(&mut self, title: &str, body: &str, change: impl FnOnce(&mut Toast)) {
        let n = notify::Note { id: 0, app: smooth_core::NAME.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, click: None, source: None, tray: None, asks: false };
        let mut t = Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender };
        change(&mut t);
        self.tell(t);
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
                self.voice_look();
                let now: Vec<String> = self.st.tray.iter().filter(|t| t.available()).map(|t| t.pin_key.clone()).collect();
                if self.st.cfg.bar.clone().tray_seen(&now) {
                    self.set(|c| {
                        c.bar.tray_seen(&now);
                    });
                }
            }
            tray::Event::Badges(all) => {
                self.st.badges = all.into_iter().map(|(w, p)| (w, Bitmap::new(p.w, p.h, p.bgra.clone()))).collect();
                self.dirty |= topic::APPS;
            }
            tray::Event::Progress(all) => {
                self.st.progress = all;
                self.dirty |= topic::APPS;
            }
            tray::Event::Balloon { hwnd, title, body, .. } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, click: None, source: None, tray: None, asks: false });
                }
            }
        }
    }
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    fn agents_wanted(&self) -> Agents {
        match self.st.cfg.alerts.agents {
            Agents::Off if self.st.cfg.notch.shows(smooth_core::notch::Activity::Agents) => Agents::Needed,
            a => a,
        }
    }
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.agents_wanted()));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say_then(&a.title, &body, |t| (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id)));
    }

    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own).filter(|_| crate::update::ON);
        if self.memory != was {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    fn say_update(&mut self, title: &str, body: &str) {
        self.say_then(title, body, |t| {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        });
    }
    pub fn look_for_update(&mut self) {
        if crate::update::ON && !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }


    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if (was.look.glass, was.look.glass_behind, was.look.any_glass()) != (now.look.glass, now.look.glass_behind, now.look.any_glass()) {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if !crate::hall::wanted(&was) && crate::hall::wanted(&now) {
            self.wallpaper();
        }
        let resized = self.screens.iter().any(|s| (s.scale - crate::overlay::scale_of(&self.st, &s.m)).abs() > 0.001);
        if resized || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens || was.bar.screens_off != now.bar.screens_off {
            let open = self.shown.panel.clone();
            self.start_over();
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide, c.bar.shelf)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if (&was.bar.shelf_colour, was.bar.shelf_tint, was.bar.shelf_strength) != (&now.bar.shelf_colour, now.bar.shelf_tint, now.bar.shelf_strength) {
            self.aside();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.bar.badges != now.bar.badges {
            if let Some(old) = self.to.badges.take() {
                let _ = old.send(notify::Cmd::Stop);
            }
            self.to.badges = now.bar.badges.then(|| os::badges::start(self.link.post(Msg::Numbers)));
            self.dirty |= topic::APPS;
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk) && now.bar.order.contains(&Island::Disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        if was.desktop != now.desktop {
            self.desk_changed(&was.desktop);
        }
        if was.notch != now.notch {
            self.notch_changed(&was.notch);
            self.after(Tick::Agents, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        self.keep_note(false);
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
        self.lock_ends();
    }
    pub fn quitting(&self) -> bool {
        self.quit
    }
    fn leave(&mut self) {
        self.screen_time();
        self.save();
        audio::stop_listening();
        if let Some((h, _)) = self.voice_view.take() {
            os::voiceview::say(h, 0);
        }
        keys::stop();
        tray::stop();
        self.screens.clear();
        crate::sheets::clear();
        self.desk.clear();
        self.notch_ends();
        if !self.run.trial {
            crate::lock::restore_now(Duration::from_secs(3));
            taskbar::give_back(Duration::from_secs(2));
        }
    }


    pub fn desk_wall(&self, monitor: isize) -> Option<Rc<Bitmap>> {
        self.walls.get(&monitor).cloned()
    }
    pub fn awake(&self) -> bool {
        self.visible
    }
    pub fn link_host(&self) -> isize {
        self.host
    }
    pub fn before(&self) -> isize {
        self.before
    }
}

fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_that_is_switched_off_gets_no_bar() {
        let screen = |n: usize| util::Monitor { id: n as isize, name: format!("D{n}"), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: n == 1 };
        let names = || (1..=2).map(|n| util::ScreenName { device: format!("D{n}"), key: format!("K{n}"), model: String::new() }).collect::<Vec<_>>();
        let ids = |off: &[&str]| {
            let off: Vec<String> = off.iter().map(|k| k.to_string()).collect();
            with_bar(vec![screen(1), screen(2)], &off, names).iter().map(|m| m.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(&[]), [1, 2]);
        assert_eq!(ids(&["K2"]), [1]);
        assert_eq!(ids(&["K1"]), [2], "also without the main one");
        assert_eq!(ids(&["K1", "K2"]), [1], "never without any");
        assert_eq!(ids(&["K9"]), [1, 2], "that one is not here");
        let name = |model: &str| screen_label(&util::ScreenName { device: r"\\.\DISPLAY2".into(), key: String::new(), model: model.into() });
        assert_eq!((name("LM22-B201SW"), name("")), ("Display 2: LM22-B201SW".into(), "Display 2".into()));
    }

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        assert!(step_aside_game(true, false, true, true, false));
        assert!(step_aside_game(true, true, true, false, true));
        assert!(step_aside_game(true, true, false, false, true));
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
