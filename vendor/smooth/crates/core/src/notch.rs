use crate::{rect, Rect};
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Activity {
    Calls,
    Voice,
    Timer,
    Agents,
    Camera,
    Downloads,
    Music,
    Events,
    Messages,
    Devices,
    Charging,
    Volume,
}
impl Activity {
    pub const ALL: &'static [Activity] = &[
        Activity::Calls,
        Activity::Voice,
        Activity::Timer,
        Activity::Agents,
        Activity::Camera,
        Activity::Downloads,
        Activity::Music,
        Activity::Events,
        Activity::Messages,
        Activity::Devices,
        Activity::Charging,
        Activity::Volume,
    ];
    pub fn opens(self) -> bool {
        !matches!(self, Activity::Calls | Activity::Volume)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Screens {
    #[default]
    Main,
    Active,
    Every,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum When {
    #[default]
    Running,
    Always,
    News,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Small {
    #[default]
    Icons,
    Text,
}
impl Small {
    pub fn high(self) -> f32 {
        match self {
            Small::Icons => LITTLE,
            Small::Text => HIGH,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Look {
    #[default]
    Black,
    Glass,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notch {
    pub on: bool,
    #[serde(deserialize_with = "known")]
    pub show: Vec<Activity>,
    pub screens: Screens,
    pub when: When,
    pub seconds: u32,
    pub hover: bool,
    pub bar_too: bool,
    pub games: bool,
    pub small: Small,
    pub look: Look,
    pub size: f32,
}
impl Default for Notch {
    fn default() -> Self {
        Self { on: false, show: Activity::ALL.to_vec(), screens: Screens::Main, when: When::Running, seconds: 10, hover: true, bar_too: false, games: false, small: Small::Icons, look: Look::Black, size: 1.0 }
    }
}
fn known<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Activity>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum One {
        Known(Activity),
        Other(IgnoredAny),
    }
    let all = Vec::<One>::deserialize(d)?;
    let known = |o: One| match o {
        One::Known(a) => Some(a),
        One::Other(_) => None,
    };
    Ok(all.into_iter().filter_map(known).collect())
}
impl Notch {
    pub const SIZE: (f32, f32) = (0.8, 1.4);
    pub const SECONDS: (u32, u32) = (3, 60);
    pub fn repair(&mut self) {
        self.seconds = self.seconds.clamp(Self::SECONDS.0, Self::SECONDS.1);
        let mut seen = std::collections::HashSet::new();
        self.show.retain(|a| seen.insert(*a));
        self.show.sort();
        self.size = if self.size.is_finite() { self.size.clamp(Self::SIZE.0, Self::SIZE.1) } else { 1.0 };
    }
    pub fn shows(&self, a: Activity) -> bool {
        self.on && self.show.contains(&a)
    }
    pub fn takes(&self, a: Activity) -> bool {
        self.shows(a) && !self.bar_too
    }
    pub fn toggle(&mut self, a: Activity) {
        if self.show.contains(&a) {
            self.show.retain(|x| *x != a);
        } else {
            self.show.push(a);
            self.show.sort();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub what: Activity,
    pub soon: bool,
}
impl Now {
    pub fn new(what: Activity) -> Now {
        Now { what, soon: false }
    }
    fn rank(&self) -> (Activity, bool) {
        if self.soon {
            (Activity::Camera, true)
        } else {
            (self.what, false)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub pill: Vec<Activity>,
    pub bubbles: Vec<Activity>,
    pub waiting: Vec<Activity>,
}
pub const IN_PILL: usize = 2;
pub const BUBBLES: usize = 2;
impl Places {
    pub fn of(now: &[Now]) -> Places {
        let mut all = now.to_vec();
        all.sort_by_key(Now::rank);
        all.dedup_by_key(|n| n.what);
        let mut all = all.into_iter().map(|n| n.what);
        Places { pill: all.by_ref().take(IN_PILL).collect(), bubbles: all.by_ref().take(BUBBLES).collect(), waiting: all.collect() }
    }
    pub fn is_empty(&self) -> bool {
        self.pill.is_empty()
    }
    pub fn all(&self) -> impl Iterator<Item = Activity> + '_ {
        self.pill.iter().chain(&self.bubbles).chain(&self.waiting).copied()
    }
    pub fn beside(&self, open: Option<Activity>) -> Vec<Activity> {
        self.bubbles.iter().copied().filter(|b| Some(*b) != open).collect()
    }
    pub fn tabs(&self, open: Option<Activity>) -> Vec<Activity> {
        let beside = self.beside(open);
        self.all().filter(|a| a.opens() && !beside.contains(a)).collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Away,
    Rest,
    Pill,
    Moment,
    Open,
    Ringing,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    pub ringing: bool,
    pub open: bool,
    pub moment: Option<Activity>,
    pub running: bool,
    pub news: bool,
    pub when: When,
    pub games: bool,
    pub full: bool,
    pub game: bool,
    pub taken: bool,
}
impl View {
    pub fn of(s: Scene) -> View {
        if s.full || s.game {
            return match s.moment {
                _ if s.ringing && s.games => View::Ringing,
                Some(Activity::Volume) if !s.game && !s.taken => View::Moment,
                _ => View::Away,
            };
        }
        match s {
            _ if s.ringing => View::Ringing,
            _ if s.taken => View::Away,
            _ if s.open => View::Open,
            _ if s.moment.is_some() => View::Moment,
            _ if s.running && (s.when != When::News || s.news) => View::Pill,
            _ if s.when == When::Always => View::Rest,
            _ => View::Away,
        }
    }
    pub fn has_bubbles(self) -> bool {
        matches!(self, View::Pill | View::Moment | View::Open)
    }
}

pub const HIGH: f32 = 38.0;
pub const LITTLE: f32 = 34.0;
pub const GAP: f32 = 7.0;
const MARGIN: f32 = 12.0;
pub const ROUND: f32 = 15.0;
pub const MOST: (f32, f32) = (586.0, 250.0);

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub main: Rect,
    pub bubbles: Vec<Rect>,
}
pub fn arrange(size: (f32, f32), bubbles: usize, high: f32, w: f32, y: f32) -> Group {
    let beside = |n: usize| n as f32 * (high + GAP);
    let middle = w / 2.0 - beside(bubbles) / 2.0;
    let x = (middle - size.0 / 2.0).round();
    let x = x.min(w - MARGIN - beside(bubbles) - size.0).max(MARGIN);
    let main = rect(x, y, size.0, size.1);
    let bubbles = (0..bubbles).map(|n| rect(main.right() + GAP + beside(n), y, high, high)).collect();
    Group { main, bubbles }
}

pub fn doorstep(w: i32, scale: f32) -> (i32, i32) {
    let half = ((110.0 * scale) as i32).min(w / 6).max(1);
    (w / 2 - half, w / 2 + half)
}

pub type Fact = (Activity, String);
pub fn news(was: &[Fact], is: &[Fact]) -> Vec<Activity> {
    is.iter().filter(|i| !was.contains(i)).map(|i| i.0).collect()
}
pub fn told_for(seconds: u32, new: &[Activity]) -> u64 {
    let most = if new.iter().all(|a| *a == Activity::Music) { 5 } else { Notch::SECONDS.1 };
    seconds.min(most) as u64
}
pub fn stays_for(a: Activity) -> u64 {
    match a {
        Activity::Music => 30,
        Activity::Devices | Activity::Charging => 600,
        _ => 0,
    }
}

pub const LOW: u8 = 15;
pub fn turned_low(was: Option<u8>, is: Option<u8>, charging: bool) -> bool {
    !charging && matches!((was, is), (Some(w), Some(i)) if w > LOW && i <= LOW)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Here,
    Low,
}
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    pub percent: Option<u8>,
    pub charging: bool,
    pub there: bool,
    pub sleeps: bool,
}
#[derive(Default)]
pub struct Known(std::collections::HashMap<String, Was>);
struct Was {
    at: u64,
    percent: Option<u8>,
    low: bool,
}
impl Known {
    const GONE: u64 = 300;
    const CHARGED: u8 = 10;

    pub fn hear(&mut self, key: &str, h: Heard, first: bool, now: u64) -> Option<News> {
        let Some(was) = self.0.get_mut(key) else {
            self.0.insert(key.to_owned(), Was { at: now, percent: h.percent, low: h.percent.is_some_and(|p| p <= LOW) });
            return (h.there && !first).then_some(News::Here);
        };
        if !h.there {
            return None;
        }
        let back = !h.sleeps && !first && now.saturating_sub(was.at) >= Self::GONE;
        let low = !was.low && turned_low(was.percent, h.percent, h.charging);
        was.low = (was.low || low) && !h.charging && h.percent.is_none_or(|p| p < LOW + Self::CHARGED);
        (was.at, was.percent) = (now, h.percent.or(was.percent));
        if low {
            return Some(News::Low);
        }
        back.then_some(News::Here)
    }
}

pub const SOON: i64 = 10;

#[cfg(test)]
mod tests {
    use super::*;
    use Activity::*;

    fn now(all: &[Activity]) -> Vec<Now> {
        all.iter().map(|a| Now::new(*a)).collect()
    }

    #[test]
    fn two_share_the_pill_and_two_hang_beside_it() {
        let p = Places::of(&now(&[Music]));
        assert_eq!((p.pill.as_slice(), p.bubbles.as_slice()), (&[Music][..], &[][..]));
        let p = Places::of(&now(&[Music, Downloads]));
        assert_eq!(p.pill, [Downloads, Music]);
        assert!(p.bubbles.is_empty());
        let p = Places::of(&now(&[Messages, Music, Timer, Downloads, Voice, Devices]));
        assert_eq!((p.pill.as_slice(), p.bubbles.as_slice(), p.waiting.as_slice()), (&[Voice, Timer][..], &[Downloads, Music][..], &[Messages, Devices][..]));
        assert_eq!(p.all().count(), 6, "nobody is lost");
        assert!(Places::of(&[]).is_empty());
    }
    #[test]
    fn nothing_is_there_twice() {
        let p = Places::of(&now(&[Music, Music, Timer]));
        assert_eq!(p.pill, [Timer, Music]);
        assert!(p.bubbles.is_empty());
    }
    #[test]
    fn an_appointment_that_begins_comes_before_music_but_not_before_a_call() {
        let mut all = now(&[Music, Downloads, Events, Voice]);
        assert_eq!(Places::of(&all).pill, [Voice, Downloads]);
        all[2].soon = true;
        assert_eq!(Places::of(&all).pill, [Voice, Events]);
        let mut all = now(&[Events, Agents, Timer]);
        all[0].soon = true;
        assert_eq!((Places::of(&all).pill, Places::of(&all).bubbles), (vec![Timer, Agents], vec![Events]));
    }
    #[test]
    fn everything_that_runs_can_be_reached_and_only_once() {
        let p = Places::of(&now(&[Voice, Timer, Downloads, Music, Messages]));
        for open in [None, Some(Voice), Some(Timer), Some(Downloads), Some(Music), Some(Messages)] {
            let (beside, tabs) = (p.beside(open), p.tabs(open));
            for a in p.all() {
                assert_eq!(beside.contains(&a) as u8 + tabs.contains(&a) as u8, 1, "{a:?} with {open:?} open");
            }
            assert!(open.is_none_or(|o| tabs.contains(&o)));
        }
        assert!(!Volume.opens() && !Calls.opens() && Music.opens());
    }

    #[test]
    fn what_is_seen_on_a_screen() {
        let quiet = Scene::default();
        assert_eq!(View::of(quiet), View::Away);
        assert_eq!(View::of(Scene { running: true, ..quiet }), View::Pill);
        let always = Scene { when: When::Always, ..quiet };
        assert_eq!((View::of(always), View::of(Scene { running: true, ..always })), (View::Rest, View::Pill), "never without anything");
        let news = Scene { when: When::News, ..quiet };
        assert_eq!((View::of(news), View::of(Scene { running: true, ..news })), (View::Away, View::Away), "seen already");
        assert_eq!(View::of(Scene { running: true, news: true, ..news }), View::Pill);
        assert_eq!(View::of(Scene { news: true, ..news }), View::Away, "there is nothing any more");
        assert_eq!(View::of(Scene { moment: Some(Messages), ..news }), View::Moment);
        assert_eq!(View::of(Scene { open: true, ..news }), View::Open);
        assert_eq!(View::of(Scene { running: true, moment: Some(Messages), ..quiet }), View::Moment);
        assert_eq!(View::of(Scene { running: true, moment: Some(Messages), open: true, ..quiet }), View::Open, "nobody takes away what is being used");
        assert_eq!(View::of(Scene { running: true, open: true, ringing: true, ..quiet }), View::Ringing);
        assert_eq!(View::of(Scene { running: true, taken: true, ..quiet }), View::Away);
        assert_eq!(View::of(Scene { ringing: true, taken: true, ..quiet }), View::Ringing);
    }
    #[test]
    fn nothing_lies_over_a_game() {
        let busy = Scene { running: true, open: true, moment: Some(Messages), ringing: true, when: When::Always, news: true, full: true, ..Default::default() };
        for game in [true, false] {
            assert_eq!(View::of(Scene { game, ..busy }), View::Away);
            assert_eq!(View::of(Scene { game, games: true, ..busy }), View::Ringing);
            assert_eq!(View::of(Scene { game, games: true, ringing: false, ..busy }), View::Away, "only calls");
        }
        let loud = Scene { full: true, moment: Some(Volume), ..Default::default() };
        assert_eq!(View::of(loud), View::Moment, "over a video, as the pill does");
        assert_eq!(View::of(Scene { game: true, ..loud }), View::Away);
    }

    #[test]
    fn it_stands_in_the_middle_and_keeps_its_own() {
        let (pill, w) = (236.0, 1920.0);
        for n in 0..=2 {
            let g = arrange((pill, HIGH), n, HIGH, w, 0.0);
            let right = g.bubbles.last().map_or(g.main.right(), Rect::right);
            assert!(((g.main.x + right) / 2.0 - w / 2.0).abs() <= 1.0, "{n} bubbles");
            let open = arrange((560.0, 160.0), n, HIGH, w, 0.0);
            assert!((open.main.cx() - g.main.cx()).abs() <= 1.0);
            assert_eq!(open.main.y, 0.0);
            for v in [&g, &open] {
                let mut last = v.main.right();
                for b in &v.bubbles {
                    assert_eq!((b.x - last, b.w, b.h, b.y), (GAP, HIGH, HIGH, 0.0));
                    last = b.right();
                }
            }
        }
    }
    #[test]
    fn it_stays_on_a_narrow_screen() {
        for w in [600.0, 640.0, 800.0] {
            let g = arrange(MOST, 2, HIGH, w, 0.0);
            assert!(g.main.x >= MARGIN, "{g:?} on {w}");
        }
        let g = arrange(MOST, 2, HIGH, 700.0, 0.0);
        assert!(g.bubbles[1].right() <= 700.0 - MARGIN + 0.5);
    }
    #[test]
    fn the_pointer_calls_it_in_the_middle_only() {
        assert_eq!(doorstep(1920, 1.0), (850, 1070));
        assert_eq!(doorstep(3840, 2.0), (1700, 2140));
        let (l, r) = doorstep(600, 2.0);
        assert!(l >= 200 && r <= 400, "{l} {r}");
    }

    #[test]
    fn what_is_shown_leaves_the_bar_and_comes_back() {
        let mut n = Notch::default();
        assert!(Activity::ALL.iter().all(|a| !n.shows(*a) && !n.takes(*a)), "off from the start");
        n.on = true;
        assert!(Activity::ALL.iter().all(|a| n.shows(*a) && n.takes(*a)));
        n.toggle(Music);
        assert!(!n.shows(Music) && !n.takes(Music) && n.takes(Downloads), "it stays where it was");
        n.bar_too = true;
        assert!(n.shows(Downloads) && !n.takes(Downloads));
        n.toggle(Music);
        assert_eq!(n.show, Activity::ALL, "in its old place");
        n.on = false;
        assert!(!n.shows(Music));
    }
    #[test]
    fn only_what_begins_or_changes_is_news() {
        let v = |all: &[(Activity, &str)]| all.iter().map(|s| (s.0, s.1.to_string())).collect::<Vec<_>>();
        let (a, b, load) = ((Music, "a"), (Music, "b"), (Downloads, "1"));
        assert_eq!(news(&v(&[]), &v(&[a])), [Music]);
        assert!(news(&v(&[a]), &v(&[a])).is_empty(), "it only goes on");
        assert_eq!((news(&v(&[a]), &v(&[b])), news(&v(&[a]), &v(&[load, a]))), (vec![Music], vec![Downloads]));
        assert!(news(&v(&[load, a]), &v(&[a])).is_empty(), "one is over");
        assert!(news(&v(&[load, a]), &v(&[a, load])).is_empty(), "in another order");
    }
    #[test]
    fn another_song_is_told_only_briefly() {
        assert_eq!((told_for(10, &[Music]), told_for(3, &[Music])), (5, 3));
        assert_eq!((told_for(10, &[Downloads]), told_for(60, &[Music, Voice])), (10, 60));
    }
    #[test]
    fn a_strange_file_does_no_harm() {
        let read = |t: &str| {
            let mut n: Notch = toml::from_str(t).unwrap();
            n.repair();
            n
        };
        assert_eq!(read(""), Notch::default());
        assert_eq!(read("show = [\"music\", \"holograms\", \"calls\", \"music\", 7]").show, [Calls, Music]);
        assert_eq!(read("show = []").show, []);
        assert_eq!((read("size = 9.0").size, read("size = 0.1").size, read("size = nan").size), (1.4, 0.8, 1.0));
        assert_eq!((read("seconds = 0").seconds, read("seconds = 900").seconds, read("").seconds), (3, 60, 10));
        assert_eq!((read("when = \"news\"").when, read("when = \"always\"").when, read("").when), (When::News, When::Always, When::Running));
        assert_eq!((read("small = \"text\"").small, read("").small), (Small::Text, Small::Icons));
        let n = read("on = true\nscreens = \"every\"\nlook = \"glass\"");
        assert_eq!((n.on, n.screens, n.look, n.hover), (true, Screens::Every, Look::Glass, true));
        assert_eq!(read(&toml::to_string(&n).unwrap()), n);
    }

    #[test]
    fn a_mouse_that_wakes_up_is_no_news() {
        let mouse = |there| Heard { percent: Some(80), charging: false, there, sleeps: true };
        let mut k = Known::default();
        assert_eq!(k.hear("m", mouse(true), true, 0), None, "it was there already");
        for t in 1..200u64 {
            assert_eq!(k.hear("m", mouse(t % 3 == 0), false, t * 900), None, "{t}");
        }
        assert_eq!(k.hear("n", mouse(true), false, 200_000), Some(News::Here));
        assert_eq!(k.hear("n", mouse(false), false, 200_090), None);
        assert_eq!(k.hear("n", mouse(true), false, 200_180), None);
        let mut k = Known::default();
        assert_eq!((k.hear("m", mouse(false), true, 0), k.hear("m", mouse(true), false, 90)), (None, None));
    }
    #[test]
    fn a_headset_is_told_when_it_was_really_gone() {
        let headset = |there| Heard { percent: Some(80), charging: false, there, sleeps: false };
        let mut k = Known::default();
        k.hear("h", headset(true), true, 0);
        assert_eq!((k.hear("h", headset(false), false, 90), k.hear("h", headset(true), false, 180)), (None, None));
        assert_eq!(k.hear("h", headset(false), false, 270), None);
        assert_eq!(k.hear("h", headset(true), false, 1000), Some(News::Here));
        assert_eq!((k.hear("h", headset(true), true, 9000), k.hear("h", headset(true), false, 9090)), (None, None));
    }
    #[test]
    fn a_low_battery_is_told_once_until_it_is_charged() {
        let at = |percent, charging| Heard { percent: Some(percent), charging, there: true, sleeps: true };
        let mut k = Known::default();
        let mut say = |p, c, t| k.hear("m", at(p, c), false, t);
        say(20, false, 0);
        assert_eq!(say(15, false, 90), Some(News::Low));
        assert_eq!([say(16, false, 180), say(15, false, 270), say(17, false, 360), say(14, false, 450)], [None; 4]);
        assert_eq!([say(14, true, 540), say(60, true, 630), say(60, false, 720)], [None; 3]);
        assert_eq!(say(15, false, 9000), Some(News::Low));
    }
    #[test]
    fn a_battery_is_told_once() {
        assert!(turned_low(Some(16), Some(15), false) && turned_low(Some(80), Some(3), false));
        assert!(!turned_low(Some(15), Some(14), false), "said already");
        assert!(!turned_low(None, Some(5), false) && !turned_low(Some(20), None, false));
        assert!(!turned_low(Some(16), Some(15), true));
    }
}
