use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    GlassApp { Explorer, Settings, Menus, Notepad, Calculator, Terminal, Others }
);
choice!(
    GlassText { Balanced, Clear, Glass }
);
choice!(
    NoteSize { Auto, Small, Normal, Large }
);
choice!(
    NoteOn { Active, Main, Every }
);
choice!(
    NoteSpeed { Smooth, Fast, Slow }
);
choice!(
    Behind { Wallpaper, Live }
);
choice!(
    StartAt { Apps, Pill, Left, Middle, Right }
);
choice!(
    Shelf { Maximised, Never, Always, Open }
);
choice!(
    SwitchStyle { Grid, Flip, Cover }
);
choice!(
    Hide { Never, Covered, Always }
);
choice!(
    Number { Fullest, Session, Week }
);
choice!(
    Count { Left, Used }
);
choice!(
    Detail { Rings, Numbers, Names }
);
choice!(
    Agents { Off, Needed, All }
);
choice!(
    Seat { Bar, Panel, Hidden }
);
choice!(
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    TaskManager,
    Batteries,
    Voice,
    #[serde(rename = "search")]
    Find,
    Downloads,
    Steam,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::TaskManager,
        Island::Batteries,
        Island::Voice,
        Island::Find,
        Island::Downloads,
        Island::Steam,
    ];
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub switcher: Switcher,
    pub feeds: Feeds,
    pub ai: Ai,
    pub desktop: crate::desk::Desktop,
    pub downloads: Downloads,
    pub notch: crate::notch::Notch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadSource {
    Steam,
    Epic,
    Ea,
    Ubisoft,
    BattleNet,
    Gog,
    Store,
    Browsers,
}
impl DownloadSource {
    pub const ALL: &'static [DownloadSource] = &[
        DownloadSource::Steam,
        DownloadSource::Epic,
        DownloadSource::Ea,
        DownloadSource::Ubisoft,
        DownloadSource::BattleNet,
        DownloadSource::Gog,
        DownloadSource::Store,
        DownloadSource::Browsers,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Downloads {
    pub sources: Vec<DownloadSource>,
    pub tell: bool,
    pub ring: bool,
}
impl Default for Downloads {
    fn default() -> Self {
        Self { sources: DownloadSource::ALL.to_vec(), tell: true, ring: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    pub tint: f32,
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    pub shadow: bool,
    pub shadow_strength: f32,
    pub glass_apps: Vec<GlassApp>,
    pub glass_except: Vec<String>,
    pub glass_also: Vec<String>,
    pub glass_spring: bool,
    pub glass_behind: Behind,
    pub glass_text: GlassText,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub offered: u32,
    pub combine: bool,
    pub groups: Vec<Vec<Island>>,
    pub all_screens: bool,
    pub screens_off: Vec<String>,
    pub apps_on: AppsOn,
    pub floating_panels: bool,
    pub start_at: StartAt,
    pub apps_in_middle: bool,
    pub shrink: bool,
    pub shelf: Shelf,
    pub shelf_strength: f32,
    pub shelf_colour: String,
    pub shelf_tint: f32,
    pub hide: Hide,
    pub reserve_space: bool,
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub badges: bool,
    pub disk: DiskShows,
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    pub tray_pins: Vec<String>,
    pub tray_auto: bool,
    pub tray_off: Vec<String>,
    pub device_names: BTreeMap<String, String>,
}

impl Look {
    pub fn has_glass(&self, file: &str) -> bool {
        let others = self.glass_apps.contains(&GlassApp::Others);
        self.glass_also.iter().any(|f| f == file) || others && !self.glass_except.iter().any(|f| f == file)
    }
    pub fn toggle_program(&mut self, file: &str) {
        let on = self.has_glass(file);
        self.glass_also.retain(|f| f != file);
        self.glass_except.retain(|f| f != file);
        if on {
            self.glass_except.push(file.to_owned());
        } else if !self.glass_apps.contains(&GlassApp::Others) {
            self.glass_also.push(file.to_owned());
        }
    }
    pub fn any_glass(&self) -> bool {
        !self.glass_apps.is_empty() || !self.glass_also.is_empty()
    }
    pub fn toggle_glass(&mut self, app: GlassApp) {
        if self.glass_apps.contains(&app) {
            self.glass_apps.retain(|a| *a != app);
        } else {
            self.glass_apps.push(app);
        }
    }
}

impl Bar {
    pub fn toggle_screen(&mut self, key: &str, here: &[String]) {
        let mut off = self.off_here(here);
        if off.iter().any(|k| k == key) {
            off.retain(|k| k != key);
        } else if off.len() + 1 < here.len() {
            off.push(key.to_owned());
        } else {
            return;
        }
        off.extend(self.screens_off.iter().filter(|k| !here.contains(k)).cloned());
        (self.all_screens, self.screens_off) = (true, off);
    }
    pub fn off_here(&self, here: &[String]) -> Vec<String> {
        let off = |n: usize, k: &String| if self.all_screens { self.screens_off.contains(k) } else { n > 0 };
        here.iter().enumerate().filter(|(n, k)| off(*n, k)).map(|x| x.1.clone()).collect()
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
            self.tray_off.push(key.to_owned());
        } else {
            self.tray_off.retain(|k| !same_tray_icon(k, key));
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

pub fn tray_key(owner: &str, number: u32) -> String {
    if number > 0xFFFF {
        format!("{owner}:any")
    } else {
        format!("{owner}:{number}")
    }
}

fn tray_program(key: &str) -> &str {
    if key.starts_with("guid:") {
        return key;
    }
    key.rsplit_once(':').map_or(key, |k| k.0)
}
fn same_tray_icon(a: &str, b: &str) -> bool {
    tray_program(a) == tray_program(b)
}

impl Bar {
    pub fn group_of(&self, i: Island) -> Option<usize> {
        self.groups.iter().position(|g| self.combine && g.contains(&i))
    }
    pub fn together(&self, a: Island, b: Island) -> bool {
        self.group_of(a).is_some_and(|g| self.group_of(b) == Some(g))
    }
    pub fn gather(&mut self) {
        let mut seen = std::collections::HashSet::new();
        for g in &mut self.groups {
            g.retain(|i| seen.insert(*i));
        }
        self.groups.retain(|g| !g.is_empty());
        if !self.combine {
            return;
        }
        for g in &self.groups {
            let Some(at) = self.order.iter().position(|i| g.contains(i)) else { continue };
            let (mine, mut rest): (Vec<_>, Vec<_>) = self.order.iter().partition(|i| g.contains(i));
            rest.splice(at..at, mine);
            self.order = rest;
        }
    }
    pub fn tray_room(&self) -> usize {
        self.tray_pins.len().min(10)
    }
    pub fn tray_seen(&mut self, now: &[String]) -> bool {
        if !self.tray_auto || !self.order.contains(&Island::Tray) {
            return false;
        }
        let mut changed = false;
        for key in now {
            let renamed = |k: &String| k == key || same_tray_icon(k, key) && !now.contains(k);
            if self.tray_pins.contains(key) || self.tray_off.iter().any(renamed) {
                continue;
            }
            match self.tray_pins.iter().position(renamed) {
                Some(at) => self.tray_pins[at] = key.clone(),
                None => self.tray_pins.push(key.clone()),
            }
            changed = true;
        }
        changed
    }
    pub fn put(&mut self, i: Island) {
        let at = self.order.len() - (i != Island::ShowDesktop && self.order.last() == Some(&Island::ShowDesktop)) as usize;
        let at = self.order.iter().position(|o| *o == Island::Pill).filter(|_| i == Island::Find).unwrap_or(at);
        self.order.insert(at, i);
    }
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    pub all_apps: bool,
    pub browser: String,
    pub window: WebSize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WebSize {
    Small,
    #[default]
    Medium,
    Large,
    Full,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    pub shots: bool,
    pub muted: Vec<String>,
    pub island: bool,
    pub island_size: NoteSize,
    pub island_on: NoteOn,
    pub island_speed: NoteSpeed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Switcher {
    pub style: SwitchStyle,
    pub reflections: bool,
}
impl Default for Switcher {
    fn default() -> Self {
        Self { style: SwitchStyle::Grid, reflections: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    pub skip_secrets: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    pub t3: bool,
    pub claude: bool,
    pub codex: bool,
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            glass_apps: GlassApp::ALL.to_vec(),
            glass_except: vec![],
            glass_also: vec![],
            glass_spring: false,
            shadow: true,
            shadow_strength: 1.0,
            glass_behind: Behind::Wallpaper,
            glass_text: GlassText::Balanced,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Find, Pill, Apps, Cpu, Downloads, Voice, Tray, Status, Ai, Steam, ShowDesktop],
            offered: 2,
            combine: false,
            groups: vec![vec![Disk, Memory, Cpu]],
            all_screens: true,
            screens_off: vec![],
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            start_at: StartAt::Apps,
            apps_in_middle: true,
            shrink: false,
            shelf: Shelf::Maximised,
            shelf_strength: 1.0,
            shelf_colour: "app".into(),
            shelf_tint: 1.0,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            badges: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            tray_auto: true,
            tray_off: vec![],
            device_names: BTreeMap::new(),
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true, browser: String::new(), window: WebSize::Medium }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![], island: false, island_size: NoteSize::Auto, island_on: NoteOn::Active, island_speed: NoteSpeed::Smooth }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, skip_secrets: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            switcher: section(&t, "switcher"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            downloads: section(&t, "downloads"),
            desktop: section(&t, "desktop"),
            notch: section(&t, "notch"),
        };
        c.repair();
        c
    }
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes || self.notch.shows(crate::notch::Activity::Messages) || self.notch.shows(crate::notch::Activity::Calls)
    }
    pub fn repair(&mut self) {
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.gather();
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.bar.shelf_colour.as_str(), "" | "app") && Color::parse(&self.bar.shelf_colour).is_none() {
            self.bar.shelf_colour.clear();
        }
        self.bar.shelf_tint = if self.bar.shelf_tint.is_finite() { self.bar.shelf_tint.clamp(0.0, 1.0) } else { 1.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        if self.search.browser.len() > 20 || !self.search.browser.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
            self.search.browser.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        let mut once = std::collections::HashSet::new();
        self.downloads.sources.retain(|s| once.insert(*s));
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.desktop.repair();
        self.notch.repair();
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        Config::keep_copy(path, &t, t.parse::<toml::Table>().is_err());
        Config::parse(&t).offer(&t)
    }
    fn keep_copy(path: &Path, text: &str, broken: bool) {
        let lost = crate::desk::lost(text);
        if !broken && lost.is_empty() || text.trim().is_empty() {
            return;
        }
        for n in 1..=9 {
            let copy = path.with_extension(if n == 1 { "broken.toml".to_string() } else { format!("broken-{n}.toml") });
            let free = match std::fs::read_to_string(&copy) {
                Err(e) => e.kind() == std::io::ErrorKind::NotFound,
                Ok(old) => {
                    let kept = crate::desk::lost(&old);
                    if old == text || !broken && lost.iter().all(|l| kept.contains(l)) {
                        return;
                    }
                    old.parse::<toml::Table>().is_ok() && kept.iter().all(|k| lost.contains(k))
                }
            };
            if free {
                let _ = std::fs::copy(path, copy);
                return;
            }
        }
    }
    pub fn knows_the_new(text: &str) -> bool {
        Config::offered(text) >= Bar::default().offered
    }
    fn offered(text: &str) -> u32 {
        let of = |t: toml::Table| t.get("bar")?.get("offered")?.as_integer();
        text.parse::<toml::Table>().ok().and_then(of).map_or(0, |n| n.max(0) as u32)
    }
    fn offer(mut self, text: &str) -> Config {
        if !Config::knows_the_new(text) {
            let new = [(1, Island::Find), (1, Island::Downloads), (1, Island::Voice), (2, Island::Steam)];
            for i in new.into_iter().filter(|n| n.0 > Config::offered(text)).map(|n| n.1) {
                if !self.bar.order.contains(&i) {
                    self.bar.put(i);
                }
            }
            self.bar.offered = Bar::default().offered;
        }
        self
    }
    pub fn reload(path: &Path) -> Option<Config> {
        let text = crate::store::read(path)?;
        let good = text.parse::<toml::Table>().is_ok_and(|t| !t.is_empty());
        Config::keep_copy(path, &text, !good);
        good.then(|| Config::parse(&text).offer(&text))
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn a_program_can_have_glass_with_or_without_all_others() {
        let mut look = Look { glass_apps: vec![], ..Default::default() };
        look.toggle_program("mspaint.exe");
        assert!(look.has_glass("mspaint.exe") && !look.has_glass("photos.exe") && look.any_glass());
        look.toggle_glass(GlassApp::Others);
        assert!(look.has_glass("mspaint.exe") && look.has_glass("photos.exe"));
        look.toggle_program("mspaint.exe");
        assert!(!look.has_glass("mspaint.exe"));
        look.toggle_glass(GlassApp::Others);
        assert!(!look.has_glass("mspaint.exe") && !look.any_glass());
    }
    #[test]
    fn tray_icons_come_by_themselves_until_they_are_taken_off() {
        let keys = |k: &[&str]| k.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        let mut bar = Bar::default();
        assert!(bar.tray_seen(&keys(&["app:chat:1", "guid:22"])));
        assert_eq!(bar.tray_pins, ["app:chat:1", "guid:22"]);
        assert!(!bar.tray_seen(&keys(&["app:chat:1", "guid:22"])), "nothing new");
        bar.toggle_tray_pin("app:chat:1");
        assert!(!bar.tray_seen(&keys(&["app:chat:1", "guid:22"])) && !bar.tray_seen(&keys(&["app:chat:7"])));
        assert_eq!(bar.tray_pins, ["guid:22"]);
        bar.toggle_tray_pin("app:chat:7");
        assert!(bar.tray_off.is_empty());
        assert!(bar.tray_seen(&keys(&["guid:33", "app:chat:9"])));
        assert_eq!(bar.tray_pins, ["guid:22", "app:chat:9", "guid:33"]);
        assert!(bar.tray_seen(&keys(&["app:chat:9", "app:chat:10"])));
        assert_eq!(bar.tray_pins.len(), 4);
        bar.tray_auto = false;
        assert!(!bar.tray_seen(&keys(&["app:new:1"])));
    }

    #[test]
    fn the_search_button_and_its_browser() {
        let c = Config::parse("[bar]\norder = [\"search\", \"voice\", \"pill\"]\n[search]\nbrowser = \"opera-gx\"\nwindow = \"large\"");
        assert!(c.bar.order.contains(&Island::Find) && c.bar.order.contains(&Island::Voice));
        assert_eq!((c.search.browser.as_str(), c.search.window), ("opera-gx", WebSize::Large));
        assert!(Config::parse("[search]\nbrowser = \"x\\\" --y\"").search.browser.is_empty());
        let mut bar = Bar::default();
        bar.order.retain(|i| *i != Island::Find);
        bar.put(Island::Find);
        let pill = bar.order.iter().position(|i| *i == Island::Pill).unwrap();
        assert_eq!(bar.order[pill - 1], Island::Find);
    }

    #[test]
    fn sections_stand_side_by_side() {
        use Island::*;
        let read = |t: &str| Config::parse(t).bar;
        let text = "[bar]\norder = [\"disk\", \"pill\", \"cpu\", \"apps\", \"memory\", \"status\", \"network\"]\n";
        let apart = read(text);
        assert_eq!((apart.order[..].to_vec(), apart.group_of(Cpu)), (vec![Disk, Pill, Cpu, Apps, Memory, Status, Network], None), "switched off, nothing moves");
        let b = read(&format!("{text}combine = true\ngroups = [[\"cpu\", \"disk\", \"memory\"], [\"network\", \"status\", \"cpu\"], [\"cpu\"]]\n"));
        assert_eq!(b.order, [Disk, Cpu, Memory, Pill, Apps, Status, Network], "in the order they are in on the bar, where the first one is");
        assert_eq!(b.groups, [vec![Cpu, Disk, Memory], vec![Network, Status]], "none is in two of them");
        assert!(b.together(Cpu, Memory) && !b.together(Cpu, Network) && !b.together(Pill, Pill));
    }
    #[test]
    fn new_islands_are_put_on_an_older_bar_once() {
        let old = "[bar]\norder = [\"disk\", \"pill\", \"apps\", \"status\", \"show-desktop\"]";
        use Island::*;
        let mut c = Config::parse(old).offer(old);
        assert_eq!(c.bar.order, [Disk, Find, Pill, Apps, Status, Downloads, Voice, Steam, ShowDesktop]);
        c.bar.order.retain(|i| !matches!(i, Find | Voice));
        let text = toml::to_string_pretty(&c).unwrap();
        assert!(Config::knows_the_new(&text));
        assert_eq!(Config::parse(&text).offer(&text).bar.order, c.bar.order);
        assert_eq!(Config::parse("").offer("").bar.order, Bar::default().order);
        let some = text.replace("offered = 2", "offered = 1").replace("\n    \"steam\",", "");
        let order = Config::parse(&some).offer(&some).bar.order;
        assert!(order.contains(&Steam) && !order.contains(&Find) && !order.contains(&Voice), "{order:?}");
    }

    #[test]
    fn each_screen_can_be_switched() {
        let here = ["A".to_string(), "B".into()];
        let mut bar = Bar { screens_off: vec!["Z".into()], ..Default::default() };
        bar.toggle_screen("B", &here);
        assert_eq!(bar.screens_off, ["B", "Z"]);
        bar.toggle_screen("A", &here);
        assert_eq!(bar.off_here(&here), ["B"], "one has to stay");
        bar.toggle_screen("B", &here);
        assert_eq!(bar.screens_off, ["Z"], "one that is not connected is kept");
        bar.all_screens = false;
        assert_eq!(bar.off_here(&here), ["B"]);
        bar.toggle_screen("B", &here);
        assert!(bar.all_screens && bar.off_here(&here).is_empty());
    }

    #[test]
    fn a_new_island_leaves_the_desktop_button_in_its_corner() {
        let mut bar = Bar::default();
        bar.put(Island::Network);
        assert_eq!(bar.order[bar.order.len() - 2..], [Island::Network, Island::ShowDesktop]);
        bar.order.pop();
        bar.put(Island::Github);
        bar.put(Island::ShowDesktop);
        assert_eq!(bar.order[bar.order.len() - 2..], [Island::Github, Island::ShowDesktop]);
    }

    #[test]
    fn a_file_that_cannot_be_read_does_not_reset_a_running_copy() {
        let dir = std::env::temp_dir().join(format!("smooth-reload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        assert_eq!(Config::reload(&file), None, "gone");
        for broken in ["", "[bar\norder = "] {
            std::fs::write(&file, broken).unwrap();
            assert_eq!(Config::reload(&file), None, "{broken}");
        }
        let mut c = Config::default();
        c.bar.order.rotate_left(2);
        c.save(&file).unwrap();
        assert_eq!(Config::reload(&file), Some(c));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!(c.bar.order.last(), Some(&Island::ShowDesktop));
        c.bar.order.retain(|i| *i != Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        assert!(!c.bar.tray_seen(&["app:chat:1".into()]), "not without a place for them");
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn downloads_are_watched_everywhere_unless_said_otherwise() {
        assert_eq!(Config::default().downloads.sources, DownloadSource::ALL);
        let c = Config::parse("[downloads]\nsources = [\"battle-net\", \"steam\", \"steam\"]\ntell = false");
        assert_eq!(c.downloads, Downloads { sources: vec![DownloadSource::BattleNet, DownloadSource::Steam], tell: false, ..Default::default() });
    }

    #[test]
    fn a_card_that_cannot_be_read_is_kept_in_a_copy() {
        let dir = std::env::temp_dir().join(format!("smooth-cards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let cards = |text: &str, size: &str| format!("[desktop]\non = true\n[[desktop.items]]\nkind = \"note\"\ntext = \"{text}\"\nsize = \"{size}\"\n[[desktop.items]]\nkind = \"clock\"\n");
        std::fs::write(&file, cards("fine", "small")).unwrap();
        assert_eq!(Config::load(&file).desktop.items.len(), 2);
        assert_eq!(read("config.broken.toml"), None);
        let first = cards("first", "smal");
        std::fs::write(&file, &first).unwrap();
        for _ in 0..2 {
            assert_eq!(Config::load(&file).desktop.items.len(), 1);
            assert_eq!(Config::reload(&file).unwrap().desktop.items.len(), 1);
        }
        assert_eq!((read("config.broken.toml"), read("config.broken-2.toml")), (Some(first.clone()), None));
        let second = cards("second", "big");
        for text in [second.as_str(), "[desktop\n"] {
            std::fs::write(&file, text).unwrap();
            Config::load(&file);
        }
        assert_eq!(read("config.broken.toml"), Some(first.clone()));
        assert_eq!(read("config.broken-2.toml"), Some(second));
        assert_eq!(read("config.broken-3.toml").as_deref(), Some("[desktop\n"));
        std::fs::write(dir.join("config.broken.toml"), "[look]\n").unwrap();
        std::fs::write(&file, &first).unwrap();
        Config::load(&file);
        assert_eq!(read("config.broken.toml"), Some(first));
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
