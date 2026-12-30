use crate::app::{App, Tick};
use crate::jobs::{Link, Msg};
use crate::views::desk::{self as view, Card};
use smooth_compose::Bitmap;
use smooth_core::desk;
use smooth_core::i18n::tr;
use smooth_core::{rect, store};
use smooth_platform::image::{self, Pixels};
use smooth_platform::lockscreen::{self, Source};
use smooth_platform::util;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(10 * 60);
const AWAKE: Duration = Duration::from_secs(5 * 60);

pub struct Base {
    whole: Pixels,
    blurred: Pixels,
}

#[derive(Default)]
pub struct Lock {
    pub locked: bool,
    busy: bool,
    again: bool,
    there: u64,
    at: Option<Instant>,
    ending: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stop {
    Late,
    Failed(String),
}
impl Stop {
    fn new(e: impl std::fmt::Display) -> Stop {
        Stop::Failed(e.to_string())
    }
}

static TURN: AtomicU64 = AtomicU64::new(0);
fn next_turn() -> u64 {
    TURN.fetch_add(1, SeqCst) + 1
}
fn since(turn: u64) -> impl Fn() -> bool {
    move || TURN.load(SeqCst) == turn
}

fn folder() -> PathBuf {
    util::data_dir().join("lockscreen")
}
static FILES: Mutex<()> = Mutex::new(());

struct Kept {
    bytes: PathBuf,
    origin: PathBuf,
}
impl Kept {
    fn new(dir: &Path) -> Kept {
        Kept { bytes: dir.join("before.bin"), origin: dir.join("before.txt") }
    }
    fn look(&self, dir: &Path, now: (Vec<u8>, Option<PathBuf>)) -> Result<Vec<u8>, Stop> {
        let (bytes, file) = now;
        if file.as_ref().is_none_or(|f| ours(f, dir)) && self.there() {
            return std::fs::read(&self.bytes).map_err(Stop::new);
        }
        if !file.as_ref().is_some_and(|f| ours(f, dir)) {
            return self.keep(bytes, file);
        }
        let origin = self.origin().filter(|o| !ours(o, dir));
        match origin.and_then(|o| Some((std::fs::read(&o).ok()?, o))) {
            Some((bytes, o)) => self.keep(bytes, Some(o)),
            None => Err(Stop::new(tr("Choose a picture for the lock screen in Windows first"))),
        }
    }
    fn there(&self) -> bool {
        self.bytes.is_file()
    }
    fn origin(&self) -> Option<PathBuf> {
        std::fs::read_to_string(&self.origin).map(PathBuf::from).ok().filter(|o| o.is_file())
    }
    fn keep(&self, bytes: Vec<u8>, file: Option<PathBuf>) -> Result<Vec<u8>, Stop> {
        store::write_atomic(&self.origin, b"").map_err(Stop::new)?;
        store::write_atomic(&self.bytes, &bytes).map_err(Stop::new)?;
        store::write_atomic(&self.origin, file.unwrap_or_default().to_string_lossy().as_bytes()).map_err(Stop::new)?;
        Ok(bytes)
    }
    fn file(&self, dir: &Path) -> Option<PathBuf> {
        let bytes = std::fs::read(&self.bytes).ok()?;
        if let Some(origin) = self.origin() {
            return Some(origin);
        }
        let kind = match bytes.get(..4)? {
            [0x89, b'P', b'N', b'G'] => "png",
            [b'B', b'M', ..] => "bmp",
            _ => "jpg",
        };
        let copy = dir.join(format!("before.{kind}"));
        std::fs::write(&copy, bytes).ok()?;
        Some(copy)
    }
    fn forget(&self, dir: &Path) {
        let _ = std::fs::remove_file(&self.origin);
        let _ = std::fs::remove_file(&self.bytes);
        for f in ["cards-0.png", "cards-1.png"] {
            let _ = std::fs::remove_file(dir.join(f));
        }
    }
}

fn ours(file: &Path, dir: &Path) -> bool {
    let low = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let copy = low(file).file_name().is_some_and(|n| n.to_string_lossy().starts_with("before."));
    low(file).starts_with(low(dir)) && !copy
}

fn cover(p: &Pixels, w: u32, h: u32) -> Pixels {
    let k = (w as f64 / p.w as f64).max(h as f64 / p.h as f64);
    let (pw, ph) = (((p.w as f64 * k).round() as u32).max(w), ((p.h as f64 * k).round() as u32).max(h));
    let (left, top) = ((pw - w) / 2, (ph - h) / 2);
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let v = ((y + top) as f64 + 0.5) / k - 0.5;
        for x in 0..w {
            let u = ((x + left) as f64 + 0.5) / k - 0.5;
            bgra.extend(between(p, u, v));
        }
    }
    Pixels { w, h, bgra }
}
fn between(p: &Pixels, u: f64, v: f64) -> [u8; 4] {
    let (u, v) = (u.clamp(0.0, (p.w - 1) as f64), v.clamp(0.0, (p.h - 1) as f64));
    let (x, y) = (u as u32, v as u32);
    let (fx, fy) = (u - x as f64, v - y as f64);
    let at = |x: u32, y: u32, c: usize| p.bgra[((y.min(p.h - 1) * p.w + x.min(p.w - 1)) * 4) as usize + c] as f64;
    std::array::from_fn(|c| {
        let top = at(x, y, c) * (1.0 - fx) + at(x + 1, y, c) * fx;
        let low = at(x, y + 1, c) * (1.0 - fx) + at(x + 1, y + 1, c) * fx;
        (top * (1.0 - fy) + low * fy).round() as u8
    })
}
pub fn lay(on: &mut Pixels, (x, y): (i32, i32), p: &Pixels) {
    for row in 0..p.h as i32 {
        for col in 0..p.w as i32 {
            let (tx, ty) = (x + col, y + row);
            if tx < 0 || ty < 0 || tx >= on.w as i32 || ty >= on.h as i32 {
                continue;
            }
            let from = ((row as u32 * p.w + col as u32) * 4) as usize;
            let to = ((ty as u32 * on.w + tx as u32) * 4) as usize;
            let rest = 255 - p.bgra[from + 3] as u32;
            for c in 0..4 {
                on.bgra[to + c] = (p.bgra[from + c] as u32 + (on.bgra[to + c] as u32 * rest + 127) / 255).min(255) as u8;
            }
        }
    }
}

fn find(link: &Link, w: u32, h: u32) {
    let link = link.clone();
    let wanted = since(TURN.load(SeqCst));
    util::thread("lock screen", move || {
        let look = || -> Result<Base, Stop> {
            let bytes = {
                let _files = FILES.lock().unwrap_or_else(|e| e.into_inner());
                if !wanted() {
                    return Err(Stop::Late);
                }
                let dir = folder();
                Kept::new(&dir).look(&dir, lockscreen::current().map_err(|e| Stop::Failed(e.message()))?)?
            };
            let picture = image::decode(&bytes, 0).map_err(|e| Stop::Failed(e.message()))?;
            let whole = cover(&picture, w, h);
            let mut blurred = whole.shrink((w / 8).max(1), (h / 8).max(1));
            blurred.blur(9);
            blurred.saturate(1.35);
            Ok(Base { whole, blurred })
        };
        link.send(Msg::LockBase(look().map(Arc::new)));
    });
}
fn hand_over(link: &Link, base: Arc<Base>, painted: Vec<((i32, i32), Pixels)>, sum: u64) {
    let link = link.clone();
    let wanted = since(TURN.load(SeqCst));
    util::thread("lock screen", move || {
        let mut whole = base.whole.clone();
        painted.iter().for_each(|(at, p)| lay(&mut whole, *at, p));
        let set = |file: &Path| lockscreen::set(file).map_err(|e| Stop::Failed(e.message()));
        link.send(Msg::LockSet(put(&folder(), &FILES, &whole, sum, wanted, set)));
    });
}
fn put(dir: &Path, files: &Mutex<()>, whole: &Pixels, sum: u64, wanted: impl Fn() -> bool, set: impl FnOnce(&Path) -> Result<(), Stop>) -> Result<u64, Stop> {
    let _files = files.lock().unwrap_or_else(|e| e.into_inner());
    if !wanted() || !Kept::new(dir).there() {
        return Err(Stop::Late);
    }
    let file = dir.join(format!("cards-{}.png", sum % 2));
    image::save_png(&file, whole).map_err(|e| Stop::Failed(e.message()))?;
    set(&file)?;
    Ok(sum)
}
fn restore(wanted: impl Fn() -> bool) -> Result<(), Stop> {
    let current = || lockscreen::current().map(|c| c.1).map_err(|e| Stop::Failed(e.message()));
    let set = |file: &Path| lockscreen::set(file).map_err(|e| Stop::Failed(e.message()));
    bring_back(&folder(), &FILES, wanted, current, lockscreen::source, set)
}
fn bring_back(
    dir: &Path,
    files: &Mutex<()>,
    wanted: impl Fn() -> bool,
    current: impl FnOnce() -> Result<Option<PathBuf>, Stop>,
    source: impl FnOnce() -> Source,
    set: impl FnOnce(&Path) -> Result<(), Stop>,
) -> Result<(), Stop> {
    let _files = files.lock().unwrap_or_else(|e| e.into_inner());
    if !wanted() {
        return Err(Stop::Late);
    }
    let kept = Kept::new(dir);
    let Some(file) = kept.file(dir) else { return Ok(()) };
    if current()?.is_none_or(|f| ours(&f, dir)) {
        if source() != Source::Picture {
            return Ok(());
        }
        set(&file)?;
    }
    kept.forget(dir);
    Ok(())
}
pub fn restore_now(patience: Duration) {
    let turn = next_turn();
    let (tx, rx) = std::sync::mpsc::channel();
    util::thread("lock screen", move || {
        let _ = tx.send(restore(since(turn)));
    });
    let _ = rx.recv_timeout(patience);
}

fn worth_it(awake: bool, age: Option<Duration>) -> bool {
    awake || age.is_none_or(|a| a >= EVERY * 3)
}

impl App {
    fn lock_wanted(&self) -> bool {
        let d = &self.st.cfg.desktop;
        d.lock && !self.lock.ending && !self.quitting() && !self.run.trial && !self.run.hands_off && d.on(true).next().is_some()
    }
    pub fn lock_changed(&mut self, on: bool) {
        let turn = next_turn();
        if on {
            self.later(Tick::Lock, 2500);
        } else {
            self.cancel(Tick::Lock);
            self.lock.there = 0;
            if !self.run.trial && !self.run.hands_off {
                let link = self.link.clone();
                util::thread("lock screen", move || {
                    if let Err(e) = restore(since(turn)) {
                        link.send(Msg::LockSet(Err(e)));
                    }
                });
            }
        }
    }
    pub fn lock_ends(&mut self) {
        next_turn();
        self.lock.ending = true;
        self.cancel(Tick::Lock);
    }
    pub fn locked(&mut self, on: bool) {
        self.lock.ending = false;
        self.lock.locked = on;
        self.cancel(Tick::Lock);
        if on {
            self.lock.at = None;
            self.lock_renew();
        } else {
            self.desk_look();
        }
    }
    pub fn lock_lit(&mut self) {
        if self.lock.locked && self.lock.at.is_some_and(|t| t.elapsed() > AWAKE) {
            self.lock_renew();
        }
    }
    pub fn lock_renew(&mut self) {
        if !self.lock_wanted() {
            return;
        }
        if self.lock.locked {
            self.later(Tick::Lock, EVERY.as_millis() as u64);
            if !worth_it(self.awake(), self.lock.at.map(|t| t.elapsed())) {
                return;
            }
        }
        if self.lock.busy {
            (self.lock.again, self.lock.at) = (true, None);
            return;
        }
        if lockscreen::source() != Source::Picture {
            return;
        }
        let Some(m) = util::monitors().into_iter().next() else { return };
        self.lock.busy = true;
        self.lock.at = Some(Instant::now());
        self.st.now = util::local_now();
        find(&self.link, m.w as u32, m.h as u32);
    }
    pub fn lock_base(&mut self, base: Result<Arc<Base>, Stop>) {
        let base = match base {
            Ok(b) => b,
            Err(e) => return self.lock_set(Err(e)),
        };
        if !self.lock_wanted() {
            return self.lock_set(Err(Stop::Late));
        }
        let scale = util::monitors().first().map_or(1.0, |m| m.scale);
        let painted = paint(self, &base, scale);
        let sum = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            painted.iter().for_each(|(at, p)| (at, &p.bgra).hash(&mut h));
            (base.whole.w, base.whole.h, &base.blurred.bgra).hash(&mut h);
            h.finish().max(1)
        };
        if sum == self.lock.there {
            return self.lock_set(Ok(sum));
        }
        hand_over(&self.link, base, painted, sum);
    }
    pub fn lock_set(&mut self, done: Result<u64, Stop>) {
        self.lock.busy = false;
        match done {
            Ok(sum) => self.lock.there = sum,
            Err(Stop::Failed(e)) if !self.lock.locked => self.say(&format!("{}: {}", tr("That did not work"), tr("Lock screen")), &e),
            Err(_) => {}
        }
        if std::mem::take(&mut self.lock.again) {
            self.after(Tick::Lock, 1000);
        }
    }
}
fn paint(a: &App, base: &Base, scale: f32) -> Vec<((i32, i32), Pixels)> {
    let wall: Rc<Bitmap> = Bitmap::new(base.blurred.w, base.blurred.h, base.blurred.bgra.clone());
    onto(&a.gfx, &a.st, &wall, (base.whole.w, base.whole.h), scale)
}
pub fn onto(gfx: &smooth_compose::Gfx, st: &crate::state::State, wall: &Bitmap, (w, h): (u32, u32), scale: f32) -> Vec<((i32, i32), Pixels)> {
    let area = rect(0.0, 0.0, w as f32, h as f32);
    let unit = crate::desk::unit_of(area, scale);
    let mut out = vec![];
    for (n, item) in st.cfg.desktop.on(true) {
        let mut card = Card { item: item.clone(), n, light_ink: true };
        let (cw, ch) = view::size(st, &gfx.shared, &card);
        let r = desk::place(item, (cw * unit, ch * unit), area);
        let r = rect(r.x.round(), r.y.round(), r.w.round(), r.h.round());
        card.light_ink = view::light_behind(wall, rect(r.x / area.w, r.y / area.h, r.w / area.w, r.h / area.h)) < view::LIGHT;
        if let Ok((bgra, _)) = crate::desk::paint(gfx, st, &card, r, unit, Some((wall, area)), false) {
            out.push(((r.x as i32, r.y as i32), Pixels { w: r.w as u32, h: r.h as u32, bgra }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_made_when_the_session_is_locked_however_young_the_last_one_is() {
        assert!(worth_it(false, None), "what `locked` asks for");
        assert!(!worth_it(false, Some(EVERY)) && worth_it(false, Some(EVERY * 3)));
        assert!(worth_it(true, Some(EVERY)));
    }
    #[test]
    fn a_card_lies_on_the_picture() {
        let mut p = Pixels { w: 4, h: 1, bgra: [100, 100, 100, 255].repeat(4) };
        lay(&mut p, (2, 0), &Pixels { w: 3, h: 1, bgra: [128, 128, 128, 128].repeat(3) });
        assert_eq!(p.bgra[..8], [100, 100, 100, 255].repeat(2)[..]);
        assert_eq!(p.bgra[8..], [178, 178, 178, 255].repeat(2)[..]);
    }
    #[test]
    fn the_picture_covers_the_screen_from_its_middle() {
        let mut bgra = vec![];
        for x in 0..40u8 {
            bgra.extend([x * 6, 0, 0, 255]);
        }
        let p = cover(&Pixels { w: 40, h: 1, bgra }, 20, 1);
        assert_eq!((p.w, p.h, p.bgra[0], p.bgra[19 * 4]), (20, 1, 60, 29 * 6));
        let p = cover(&Pixels { w: 1, h: 1, bgra: vec![9, 8, 7, 255] }, 30, 20);
        assert!(p.bgra.as_chunks::<4>().0.iter().all(|c| *c == [9, 8, 7, 255]));
    }
    #[test]
    fn what_was_there_before_is_never_lost() {
        let dir = std::env::temp_dir().join(format!("smooth-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mine = std::env::temp_dir().join(format!("smooth-lock-{}.jpg", std::process::id()));
        std::fs::write(&mine, b"mine").unwrap();
        let kept = Kept::new(&dir);
        assert_eq!(kept.file(&dir), None, "nothing was changed, so there is nothing to bring back");
        assert_eq!(kept.look(&dir, (b"mine".to_vec(), Some(mine.clone()))).unwrap(), b"mine");
        for file in [Some(dir.join("cards-0.png")), None] {
            assert_eq!(kept.look(&dir, (b"ours".to_vec(), file)).unwrap(), b"mine");
        }
        assert_eq!(kept.file(&dir), Some(mine.clone()));
        std::fs::remove_file(&mine).unwrap();
        assert_eq!(std::fs::read(kept.file(&dir).unwrap()).unwrap(), b"mine");
        assert_eq!(kept.look(&dir, (b"\x89PNG new".to_vec(), Some(mine))).unwrap(), b"\x89PNG new");
        assert_eq!(kept.file(&dir), Some(dir.join("before.png")));
        kept.forget(&dir);
        assert_eq!(kept.file(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    fn kept(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("smooth-lock-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("own")).unwrap();
        let (dir, mine) = (dir.join("own"), dir.join("mine.jpg"));
        std::fs::write(&mine, b"mine").unwrap();
        assert_eq!(Kept::new(&dir).look(&dir, (b"mine".to_vec(), Some(mine.clone()))).unwrap(), b"mine");
        (dir, mine)
    }
    fn gone(dir: &Path) {
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
    fn com() {
        unsafe { windows::Win32::System::Com::CoIncrementMTAUsage().unwrap() };
    }

    #[test]
    fn no_cards_once_the_picture_from_before_is_back() {
        com();
        let (dir, mine) = kept("late");
        let files = Mutex::new(());
        let whole = Pixels { w: 2, h: 1, bgra: vec![255; 8] };
        let shown = std::cell::RefCell::new(None);
        let set = |f: &Path| {
            *shown.borrow_mut() = Some(f.to_path_buf());
            Ok(())
        };
        assert_eq!(put(&dir, &files, &whole, 4, || true, set), Ok(4));
        assert_eq!(*shown.borrow(), Some(dir.join("cards-0.png")));
        bring_back(&dir, &files, || true, || Ok(shown.borrow().clone()), || Source::Picture, set).unwrap();
        assert_eq!(*shown.borrow(), Some(mine.clone()));
        assert_eq!(put(&dir, &files, &whole, 5, || true, set), Err(Stop::Late), "there is no way back any more");
        assert_eq!(*shown.borrow(), Some(mine));
        assert!(!dir.join("cards-1.png").exists());
        gone(&dir);
    }
    #[test]
    fn who_comes_first_does_not_matter() {
        com();
        for _ in 0..20 {
            let (dir, mine) = kept("race");
            let (files, shown) = (Mutex::new(()), Mutex::new(Some(mine.clone())));
            let whole = Pixels { w: 2, h: 1, bgra: vec![255; 8] };
            let set = |f: &Path| {
                *shown.lock().unwrap() = Some(f.to_path_buf());
                Ok(())
            };
            std::thread::scope(|s| {
                s.spawn(|| put(&dir, &files, &whole, 1, || true, set));
                s.spawn(|| bring_back(&dir, &files, || true, || Ok(shown.lock().unwrap().clone()), || Source::Picture, set).unwrap());
            });
            assert_eq!(*shown.lock().unwrap(), Some(mine));
            gone(&dir);
        }
    }
    #[test]
    fn work_for_an_earlier_wish_gives_up() {
        com();
        let (dir, _) = kept("wish");
        let files = Mutex::new(());
        let whole = Pixels { w: 1, h: 1, bgra: vec![255; 4] };
        let never = |_: &Path| -> Result<(), Stop> { panic!("Windows must not hear of it") };
        assert_eq!(put(&dir, &files, &whole, 1, || false, never), Err(Stop::Late));
        assert_eq!(bring_back(&dir, &files, || false, || panic!("nor be asked"), || Source::Picture, never), Err(Stop::Late));
        assert!(Kept::new(&dir).there(), "it is still needed");
        gone(&dir);
        let turn = next_turn();
        let wanted = since(turn);
        next_turn();
        assert!(!wanted());
    }
    #[test]
    fn ours_is_never_taken_for_the_one_from_before() {
        let (dir, mine) = kept("ours");
        let kept = Kept::new(&dir);
        let now = || (b"ours".to_vec(), Some(dir.join("CARDS-1.png")));
        std::fs::remove_file(&kept.bytes).unwrap();
        assert_eq!(kept.look(&dir, now()).unwrap(), b"mine", "its file is still known");
        assert_eq!(std::fs::read(&kept.bytes).unwrap(), b"mine");
        std::fs::write(dir.join("cards-0.png"), b"ours").unwrap();
        for origin in [None, Some(PathBuf::new()), Some(mine.with_extension("gone")), Some(dir.join("cards-0.png"))] {
            let _ = (std::fs::remove_file(&kept.bytes), std::fs::remove_file(&kept.origin));
            if let Some(o) = &origin {
                std::fs::write(&kept.origin, o.to_string_lossy().as_bytes()).unwrap();
            }
            assert!(matches!(kept.look(&dir, now()), Err(Stop::Failed(_))), "{origin:?}");
            assert!(!kept.there());
        }
        assert_eq!(kept.look(&dir, (b"theirs".to_vec(), None)).unwrap(), b"theirs");
        kept.forget(&dir);
        std::fs::write(dir.join("before.jpg"), b"copy").unwrap();
        assert_eq!(kept.look(&dir, (b"copy".to_vec(), Some(dir.join("before.jpg")))).unwrap(), b"copy");
        gone(&dir);
    }
    #[test]
    fn the_picture_from_before_waits_until_it_can_be_brought_back() {
        let (dir, mine) = kept("waits");
        let files = Mutex::new(());
        let kept = Kept::new(&dir);
        let cards = || Ok(Some(dir.join("cards-0.png")));
        let never = |_: &Path| -> Result<(), Stop> { panic!("not now") };
        let failed = || Stop::Failed("no".into());
        assert_eq!(bring_back(&dir, &files, || true, || Err(failed()), || Source::Picture, never), Err(failed()));
        assert_eq!(bring_back(&dir, &files, || true, cards, || Source::Picture, |_| Err(failed())), Err(failed()));
        assert_eq!(bring_back(&dir, &files, || true, cards, || Source::Spotlight, never), Ok(()));
        assert_eq!(kept.file(&dir), Some(mine.clone()));
        assert_eq!(bring_back(&dir, &files, || true, || Ok(Some(mine)), || Source::Picture, never), Ok(()));
        assert!(!kept.there());
        gone(&dir);
    }
    #[test]
    #[ignore = "changes the lock screen of this computer for a moment"]
    fn there_and_back_again() {
        unsafe { windows::Win32::System::Com::CoIncrementMTAUsage().unwrap() };
        assert_eq!(lockscreen::source(), Source::Picture);
        let before = lockscreen::current().unwrap().0;
        let dir = folder();
        std::fs::create_dir_all(&dir).unwrap();
        Kept::new(&dir).look(&dir, lockscreen::current().unwrap()).unwrap();
        let file = dir.join("cards-0.png");
        image::save_png(&file, &Pixels { w: 1920, h: 1080, bgra: [90, 60, 30, 255].repeat(1920 * 1080) }).unwrap();
        lockscreen::set(&file).unwrap();
        assert_ne!(lockscreen::current().unwrap().0, before);
        restore(|| true).unwrap();
        assert_eq!(lockscreen::current().unwrap().0.len(), before.len());
    }
}
