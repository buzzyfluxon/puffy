use crate::clips::Flight;
use crate::hall::{Hall, StandIn};
use crate::layout;
use crate::notes::Step;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::glass::{fade, ui_color, Glass, Home, Shape};
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Thumbs};
use smooth_core::color::Color;
use smooth_core::config::{Edge, Island, StartAt};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring};
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    pub from: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    pub at: (i32, i32),
    pub grip: (f32, f32),
    pub home: Rect,
    pub to: Option<Landing>,
}

pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    if floats(st, w) {
        None
    } else {
        panel_owner(w)
    }
}

pub fn floats(st: &State, w: &What) -> bool {
    panel_owner(w).is_some() && (section_of(st, w).is_some() || st.cfg.bar.floating_panels || *w == What::Start && st.cfg.bar.start_at != StartAt::Pill)
}

pub fn section_of(st: &State, w: &What) -> Option<Island> {
    let i = match w {
        What::Widget(i) => *i,
        What::Weather => Island::Status,
        What::Start if st.cfg.bar.start_at != StartAt::Pill => return None,
        w => panel_owner(w)?,
    };
    st.cfg.bar.group_of(i).map(|_| i)
}

pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
fn shelf_rect((w, h): (f32, f32), height: f32, edge: Edge) -> Rect {
    let height = height.round();
    match edge {
        Edge::Bottom => rect(-2.0, h - height, w + 4.0, height + 2.0),
        Edge::Top => rect(-2.0, -2.0, w + 4.0, height + 2.0),
    }
}
struct Mist {
    root: ContainerVisual,
    _wall: Option<Layer>,
    gone: Option<Instant>,
}
fn small(w: &What) -> bool {
    matches!(w, What::Windows(_) | What::Shot)
}
fn go_home(s: &Surface, k: f32, motion: Motion) -> Result<()> {
    let to = s.from;
    s.glass.move_to(Shape { rect: px(to, k), radius: to.h / 2.0 * k }, motion.retreat())?;
    s.glass.dim(0.0, motion.closing().mul_f32(0.8))
}
fn over_the_edge(bottom: bool, scale: f32) -> Away {
    Away { x: 0.0, y: if bottom { 76.0 } else { -76.0 } * scale, scale: 1.0 }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    Pill,
    Panel,
    Gone,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    pub away: bool,
    pub revealed: bool,
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    pub picker: Option<Panel>,
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
    pub notes: Vec<isize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    Note,
    Bar(Island),
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    bars: ContainerVisual,
    panels: ContainerVisual,
    under: ContainerVisual,
    shelf: Option<Glass>,
    mist: Option<Mist>,
    shelf_on: f32,
    pub beside: Beside,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    strip: Option<Strip>,
    strip_at: Option<Instant>,
    strip_asked: i32,
    strip_tries: u8,
    pub bar: Vec<(Island, Surface)>,
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    pub note: Option<Surface>,
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    pub leaving: Vec<(Surface, Option<Carrier>)>,
    floor: ContainerVisual,
    joined: Vec<Joined>,
    low: bool,
    fading_drags: Vec<(ContainerVisual, Instant)>,
    shot_flight: Option<ContainerVisual>,
    held: Option<Held>,
    pub hall: Option<Hall>,
    flat: StandIn,
    pub scenery: Option<Rc<Bitmap>>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    alone: bool,
    unseen: bool,
    kept_off: bool,
    hide_at: Option<Instant>,
}

#[derive(Default, Clone, Copy)]
pub struct Beside {
    pub window: isize,
    pub colour: Option<Color>,
    pub looked: Option<Instant>,
}
fn beside(strip: Color, pal: &smooth_core::color::Palette) -> Color {
    let seen = strip.mix(pal.tint.0.alpha(1.0), pal.tint.0.a);
    if pal.text.contrast(seen) >= 5.0 {
        strip
    } else {
        strip.mix(pal.solid, 0.82)
    }
}

fn room(places: &[(Island, Rect)], i: Island, scale: f32, reach: f32) -> (Option<f32>, Option<f32>) {
    let Some((_, own)) = places.iter().find(|p| p.0 == i) else { return (None, None) };
    let near = |gaps: &mut dyn Iterator<Item = f32>| gaps.filter(|g| *g >= 0.0).map(|g| g * scale).filter(|g| *g < reach).reduce(f32::min);
    let others = || places.iter().filter(|p| p.0 != i).map(|p| p.1);
    (near(&mut others().map(|o| own.x - o.right())), near(&mut others().map(|o| o.x - own.right())))
}

pub fn scale_of(st: &State, m: &Monitor) -> f32 {
    let scale = m.scale * st.cfg.general.size.factor();
    let bar = &st.cfg.bar;
    let order: Vec<Island> = bar.order.iter().copied().filter(|i| *i != Island::Steam || st.steam.is_some()).collect();
    scale * if bar.shrink { smooth_core::layout::bar_fit(&order, bar.tray_room(), bar.apps_in_middle, m.w as f32 / scale, &|a, b| bar.together(a, b)) } else { 1.0 }
}

struct Joined {
    group: usize,
    glass: Glass,
    carrier: Carrier,
    mark: Frame,
    leaving: bool,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = scale_of(st, m);
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        let floor = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&floor)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let under = c.CreateContainerVisual()?;
        root.Children()?.InsertAtBottom(&under)?;
        let o = Overlay {
            under,
            floor,
            joined: vec![],
            low: false,
            shelf: None,
            mist: None,
            shelf_on: 0.0,
            beside: Beside::default(),
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            thumbs_for: vec![],
            strip: None,
            strip_at: None,
            strip_asked: 0,
            strip_tries: 0,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            note: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            hall: None,
            flat: StandIn::default(),
            scenery: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        let own = if st.cfg.look.shadow { st.cfg.look.shadow_strength.clamp(0.0, 1.5) } else { 0.0 };
        own * if st.pal.dark { 1.0 } else { 0.55 }
    }
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.note, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        self.target = None;
        for j in &self.joined {
            j.glass.style(&self.style, &st.pal)?;
            j.mark.color(&self.gfx, st.pal.accent)?;
        }
        if let Some(g) = &self.shelf {
            g.style(&self.style, &st.pal)?;
        }
        Ok(())
    }

    pub fn mist(&mut self, motion: Motion, on: bool, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        if on == self.mist.as_ref().is_some_and(|m| m.gone.is_none()) {
            return Ok(());
        }
        let time = |ms| if motion.reduced { Duration::ZERO } else { Duration::from_millis(ms) };
        if let Some(m) = self.mist.as_mut().filter(|_| !on) {
            m.gone = Some(Instant::now() + time(260));
            return fade(&m.root, None, 0.0, time(260), Duration::ZERO);
        }
        if let Some(old) = self.mist.take() {
            self.under.Children()?.Remove(&old.root)?;
        }
        let c = &self.gfx.compositor;
        let root = c.CreateContainerVisual()?;
        let size = Vector2 { X: self.m.w as f32, Y: self.m.h as f32 };
        let sheet = || -> Result<SpriteVisual> {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(size)?;
            root.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        if let Some(behind) = c.CreateHostBackdropBrush().ok().filter(|_| !solid) {
            sheet()?.SetBrush(&behind)?;
        }
        let mut layer = None;
        let mut shade = Color::BLACK.alpha(if solid { 0.6 } else { 0.34 });
        if let Some(b) = wall {
            let l = self.gfx.layer()?;
            l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
            l.stretch()?;
            let v = sheet()?;
            v.SetBrush(l.brush())?;
            v.SetOpacity(if solid { 1.0 } else { 0.7 })?;
            layer = Some(l);
            let light = crate::views::desk::light_behind(b, rect(0.0, 0.0, 1.0, 1.0)) >= crate::views::desk::LIGHT;
            shade = if light { Color::WHITE.alpha(0.16) } else { Color::BLACK.alpha(0.24) };
        }
        sheet()?.SetBrush(&c.CreateColorBrushWithColor(ui_color(shade))?)?;
        self.under.Children()?.InsertAtBottom(&root)?;
        fade(&root, Some(0.0), 1.0, time(900), Duration::ZERO)?;
        self.mist = Some(Mist { root, _wall: layer, gone: None });
        Ok(())
    }

    pub fn lay_shelf(&mut self, st: &State, motion: Motion, on: bool) -> Result<()> {
        let to = if on { st.cfg.bar.shelf_strength.clamp(0.15, 1.0) } else { 0.0 };
        if std::mem::replace(&mut self.shelf_on, to) == to {
            return Ok(());
        }
        if on && self.shelf.is_none() {
            let size = (self.m.w as f32, self.m.h as f32);
            let g = Glass::new(&self.gfx, size)?;
            g.style(&self.style, &st.pal)?;
            g.move_to(Shape { rect: shelf_rect(size, layout::STRIP * self.scale, st.cfg.bar.edge), radius: 0.0 }, None)?;
            self.under.Children()?.InsertAtTop(&g.root)?;
            self.shelf = Some(g);
        }
        self.shelf.as_ref().map_or(Ok(()), |g| g.dim(to, motion.popover()))
    }
    pub fn colour_shelf(&self, st: &State, motion: Motion) -> Result<()> {
        let bar = &st.cfg.bar;
        let colour = match bar.shelf_colour.as_str() {
            "" => None,
            "app" => self.beside.colour,
            own => Color::parse(own),
        };
        let (strip, islands) = match colour.filter(|_| self.shelf_on > 0.0) {
            Some(c) => (Some(c), Some(beside(c, &st.pal))),
            None => (None, None),
        };
        let none = (Color::BLACK.alpha(0.0), 1.0);
        let time = if motion.reduced { Duration::ZERO } else { Duration::from_millis(380) };
        if let Some(g) = &self.shelf {
            let (c, own) = strip.map_or(none, |c| (c.alpha(bar.shelf_tint), 1.0 - bar.shelf_tint));
            g.wash(c, own, time)?;
        }
        let paint = islands.map_or(none, |c| (c.alpha(bar.shelf_tint.max(0.35)), 1.0));
        for j in &self.joined {
            j.glass.wash(paint.0, paint.1, time)?;
        }
        for (_, s) in self.bar.iter().filter(|b| bar.group_of(b.0).is_none()) {
            let (c, own) = islands.filter(|_| matches!(s.what, What::Island(_))).map_or(none, |c| (c.alpha(bar.shelf_tint.max(0.35)), 1.0));
            s.glass.wash(c, own, time)?;
        }
        Ok(())
    }

    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            self.strip_at = None;
            return;
        }
        let top = st.cfg.bar.edge == Edge::Top;
        let ask = self.strip_height();
        self.strip_asked = ask;
        self.strip_tries = 0;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, top, ask);
        self.strip_at = Some(Instant::now());
    }
    fn strip_height(&self) -> i32 {
        (layout::STRIP * self.scale).round() as i32
    }
    pub fn covers_taskbar(&self, st: &State, reserved: bool) -> bool {
        use smooth_platform::taskbar;
        taskbar::covers(taskbar::place(&self.m), st.cfg.bar.edge == Edge::Top, if reserved { self.strip_height() } else { 0 })
    }
    pub fn check_strip(&mut self, st: &State) {
        use smooth_platform::taskbar;
        if self.strip.is_none() || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let (height, top) = (self.strip_height(), st.cfg.bar.edge == Edge::Top);
        let Some(work) = taskbar::work_area(self.m.id) else { return };
        let ask = taskbar::strip_height(self.strip_asked, height, taskbar::taken(work, &self.m, top), taskbar::kept(taskbar::place(&self.m), top));
        if ask == self.strip_asked && !taskbar::strip_uncovered(work, &self.m, top, height) {
            self.strip_tries = 0;
        } else if let Some(s) = self.strip.as_ref().filter(|_| self.strip_tries < 6) {
            self.strip_tries += 1;
            s.set(&self.m, top, ask);
            self.strip_asked = ask;
            self.strip_at = Some(Instant::now());
        }
    }
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::STRIP + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.strip_at = None;
    }

    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        let mut groups = layout::joined(st, &places);
        let around = panel.as_ref().and_then(|p| {
            let section = section_of(st, &p.what)?;
            let g = st.cfg.bar.group_of(section)?;
            let from = groups.iter().find(|j| j.0 == g)?.1;
            let own = places.iter().find(|p| p.0 == section).map_or(from, |p| p.1);
            let (whole, page) = layout::around(st, self.ctx, from, own, views::size(st, &sh, self.ctx, &p.what));
            Some((p.what.clone(), g, whole, page))
        });
        if let Some((_, g, whole, _)) = around.as_ref().filter(|a| a.2 != a.3) {
            layout::make_room(st, self.ctx, &mut places, *g, *whole);
            groups = layout::joined(st, &places);
        }
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            let bare = st.cfg.bar.group_of(*i).is_some() && matches!(what, What::Island(_));
            if let Some(k) = old.iter().position(|b| b.0 == *i && b.1.glass.is_bare() && !bare) {
                let was = old.remove(k).1;
                if let Some(c) = self.carriers.iter().position(|c| c.0 == *i).map(|n| self.carriers.remove(n).1) {
                    let _ = self.bars.Children().and_then(|v| v.Remove(&c.visual));
                }
                let mut s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                let c = Carrier::new(&self.gfx, &s.glass)?;
                self.bars.Children()?.InsertAtTop(&c.visual)?;
                s.glass.move_to(was.glass.shape(Instant::now()), None)?;
                s.glass.show()?;
                if !self.side.shows(*i) {
                    c.stow()?;
                }
                s.update(&cx, &what, *r, 0, motion.panel())?;
                self.carriers.push((*i, c));
                self.bar.push((*i, s));
                continue;
            }
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    s.glass.bare(bare)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                    s.glass.bare(bare)?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else if st.notch.moving() {
                        c.stow()?;
                        s.glass.show()?;
                        c.enter(over_the_edge(bottom, self.scale), motion.emerge(0.0), motion.popover(), motion.content_in())?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            if let Some(c) = c.as_ref().filter(|_| st.notch.moving()) {
                c.leave(over_the_edge(bottom, self.scale), motion.sink(), Duration::ZERO, motion.popover())?;
            }
            self.leaving.push((s, c));
        }
        for j in &mut self.joined {
            if !j.leaving && !groups.iter().any(|g| g.0 == j.group) {
                j.leaving = true;
                j.mark.hide(motion.popover())?;
                j.glass.pop_out(motion.popover())?;
            }
        }
        let marked = around.as_ref().and_then(|a| section_of(st, &a.0)).and_then(|i| places.iter().find(|p| p.0 == i));
        for (g, r) in &groups {
            let shape = Shape { rect: px(*r, self.scale), radius: views::radius(&What::Island(Island::Pill), r.h) * self.scale };
            let at = match self.joined.iter().position(|j| j.group == *g && !j.leaving) {
                Some(at) => {
                    let j = &self.joined[at];
                    let less = shape.rect.w < j.glass.target().rect.w;
                    j.glass.move_to(shape, if unseen || shown.held.is_some() { None } else if less { motion.retreat() } else { motion.panel() })?;
                    at
                }
                None => {
                    let glass = Glass::new(&self.gfx, size)?;
                    glass.style(&self.style, &st.pal)?;
                    glass.set_anchor(edge.0, edge.1)?;
                    glass.move_to(shape, None)?;
                    let carrier = Carrier::new(&self.gfx, &glass)?;
                    self.floor.Children()?.InsertAtTop(&carrier.visual)?;
                    if first || self.side != Side::Here {
                        carrier.stow()?;
                        glass.show()?;
                    } else {
                        glass.pop_in(shape.rect.center_point(), motion.popover())?;
                    }
                    let mark = Frame::new(&self.gfx, size, (2.0 * self.scale).round(), st.pal.accent)?;
                    carrier.visual.Children()?.InsertAtTop(&mark.visual)?;
                    self.joined.push(Joined { group: *g, glass, carrier, mark, leaving: false });
                    self.joined.len() - 1
                }
            };
            let j = &self.joined[at];
            match marked.filter(|m| st.cfg.bar.group_of(m.0) == Some(*g)) {
                Some((_, r)) => {
                    let r = px(r.inset(3.0, 4.0), self.scale);
                    j.mark.go(r, r.h / 2.0, motion.follow(), motion.popover())?;
                }
                None => j.mark.hide(motion.popover())?,
            }
        }
        self.colour_shelf(st, motion)?;
        let reach = self.style.shadow_reach;
        for (i, s) in &self.bar {
            let sides = if matches!(s.what, What::Island(_)) { room(&places, *i, self.scale, reach) } else { (None, None) };
            s.glass.shade(sides, reach)?;
        }
        for j in self.joined.iter().filter(|j| !j.leaving) {
            let (Some(a), Some(b)) = (places.iter().find(|p| st.cfg.bar.group_of(p.0) == Some(j.group)), places.iter().rfind(|p| st.cfg.bar.group_of(p.0) == Some(j.group))) else { continue };
            j.glass.shade((room(&places, a.0, self.scale, reach).0, room(&places, b.0, self.scale, reach).1), reach)?;
        }

        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        let open = panel.as_ref().is_some_and(|p| p.what == What::Switcher);
        let switching = self.flat.wants_hall(open);
        let staged = match Hall::sync(&mut self.hall, &self.gfx, st, motion, (&self.m, self.scale), self.scenery.as_deref(), switching) {
            Ok(there) => there,
            Err(e) if self.gfx.lost() => return Err(e),
            Err(_) => {
                self.flat.needed();
                false
            }
        };
        let other = self.low && self.pop.as_ref().is_some_and(|s| section_of(st, &s.what).and_then(|i| st.cfg.bar.group_of(i)) != around.as_ref().map(|a| a.1));
        if self.pop.is_some() && (self.low != around.is_some() || other) {
            let s = self.pop.take().unwrap();
            if self.low {
                go_home(&s, self.scale, motion)?;
            } else {
                s.glass.stow(Home::new(px(s.rect, self.scale), px(s.from, self.scale)), motion.closing())?;
            }
            self.leaving.push((s, None));
        }
        if let Some((what, g, whole, page)) = &around {
            let from = match marked.filter(|_| whole == page) {
                Some((_, r)) => *r,
                None => groups.iter().find(|j| j.0 == *g).map_or(*whole, |j| j.1),
            };
            match self.pop.as_mut() {
                Some(s) => {
                    s.stand(*whole, *page, self.scale)?;
                    let less = whole.w <= s.glass.target().rect.w / self.scale && whole.h <= s.glass.target().rect.h / self.scale;
                    s.update(&cx, what, *page, dirty, if less { motion.retreat() } else { motion.panel() })?;
                }
                None => {
                    let mut s = Surface::new(&cx, &self.style, size, what, *page, edge)?;
                    s.stand(*whole, *page, self.scale)?;
                    s.glass.move_to(Shape { rect: px(from, self.scale), radius: from.h / 2.0 * self.scale }, None)?;
                    self.floor.Children()?.InsertAtBottom(&s.glass.root)?;
                    s.glass.show()?;
                    s.update(&cx, what, *page, 0, motion.panel())?;
                    self.pop = Some(s);
                }
            }
            self.pop.iter_mut().for_each(|s| s.from = from);
        }
        self.low = around.is_some();
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && (sheet || around.is_none()) && in_the_middle(&p.what) == sheet && !(staged && p.what == What::Switcher));
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                w if floats(st, w) => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        let pop = if around.is_some() { &mut None } else { &mut self.pop };
        let slots = [(pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    s.from = p.from;
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let mut s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx().clamp(r.x, r.right()), if bottom { r.bottom() } else { r.y }),
                    };
                    match &p.what {
                        What::Switcher => s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), motion.popover().mul_f32(0.6))?,
                        What::Menu(_) | What::Tip(_) => s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), motion.popover())?,
                        what => s.glass.unfold(Home::new(px(r, self.scale), px(p.from, self.scale)), motion.opening().mul_f32(if small(what) { 0.7 } else { 1.0 }))?,
                    }
                    s.from = p.from;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    let home = Home::new(px(s.rect, self.scale), px(s.from, self.scale));
                    match &s.what {
                        What::Switcher | What::Tip(_) | What::Menu(_) => s.glass.pop_out(motion.popover().mul_f32(0.8))?,
                        what => s.glass.stow(home, motion.closing().mul_f32(if small(what) { 0.7 } else { 1.0 }))?,
                    }
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        let wanted = st.toast.is_some() && shown.notes.contains(&self.m.id);
        let pace = crate::notes::pace(st.cfg.alerts.island_speed);
        let paced = |s: Option<Spring>| s.map(|s| Spring { omega: s.omega / pace, ..s });
        let k = cx.scale;
        match (self.note.as_mut(), wanted) {
            (now, true) => {
                let (w, h) = views::size(st, &sh, cx.ctx, &What::Note);
                let r = rect(((cx.ctx.w - w) / 2.0).round(), if bottom { 12.0 } else { layout::STRIP + 8.0 }, w, h);
                if let Some(s) = now {
                    let on = if st.note_step == Step::Leave { motion.retreat() } else { motion.panel() };
                    s.update(&cx, &What::Note, r, dirty, paced(on))?;
                } else {
                    let s = Surface::new(&cx, &self.style, size, &What::Note, r, (0.5, 0.0))?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let there = s.glass.target();
                    if motion.island().is_some() {
                        let (w, h) = (there.rect.w * 0.74, there.rect.h * 1.26);
                        s.glass.move_to(Shape { rect: rect(there.rect.cx() - w / 2.0, -h - 8.0 * k, w, h), radius: w / 2.0 }, None)?;
                    }
                    s.glass.show()?;
                    s.glass.move_to(there, paced(motion.island()))?;
                    self.note = Some(s);
                }
            }
            (Some(_), false) => {
                let s = self.note.take().unwrap();
                let from = s.glass.target();
                let (w, h) = (from.rect.w * 0.82, from.rect.h * 1.15);
                let up = Shape { rect: rect(from.rect.cx() - w / 2.0, -h - 14.0 * k, w, h), radius: (w / 2.0).min(from.radius) };
                s.glass.move_to(up, paced(motion.retreat()))?;
                s.glass.dim(0.0, (motion.content_out() * 2).mul_f32(pace))?;
                self.leaving.push((s, None));
            }
            (None, false) => {}
        }
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if st.cfg.bar.edge == Edge::Bottom { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    pub fn recover_thumbs(&mut self) {
        self.hall = None;
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        let now = Instant::now();
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        if let Some(r) = self.pop.as_ref().and_then(|s| s.whole).map(|r| px(r, k)) {
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (24.0 * k) as i32));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.note].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(&s.what, s.rect.h) * k) as i32));
        }
        if self.staged() {
            v = vec![(0, 0, self.m.w, self.m.h, 0)];
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    pub fn staged(&self) -> bool {
        self.hall.as_ref().is_some_and(|h| !h.leaving())
    }

    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let corner = i == Island::ShowDesktop && r.right() > self.ctx.w - layout::MARGIN - 1.0;
        let r = if corner { rect(r.x, r.y, self.ctx.w - r.x, r.h) } else { r };
        match st.cfg.bar.edge {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.note, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Note => self.note.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Note => self.note.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Note, Slot::Sheet, Slot::Pop];
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                self.to_the_edge(st, i, f.rect).contains(x, y).then(|| ((x - f.rect.x).min(f.rect.w - 1.0), f.rect.h / 2.0))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.cfg.bar.edge == Edge::Bottom { 76.0 } else { -76.0 } * self.scale;
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let of = |g: Option<usize>, own: Rect| self.joined.iter().find(|j| !j.leaving && Some(j.group) == g).map_or(own, |j| {
            let r = j.glass.target().rect;
            rect(r.x / self.scale, r.y / self.scale, r.w / self.scale, r.h / self.scale)
        });
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let mut groups: Vec<(usize, bool)> = vec![];
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        let mut all: Vec<_> = list.into_iter().map(|(i, s, c, on)| (Some((i, s)), c, on, st.cfg.bar.group_of(i), s.rect)).collect();
        for (_, _, on, g, _) in &all {
            if let Some(g) = g.filter(|g| !groups.iter().any(|k| k.0 == *g)) {
                groups.push((g, *on));
            }
        }
        for j in self.joined.iter().filter(|j| !j.leaving) {
            if let Some((g, on)) = groups.iter().find(|g| g.0 == j.group) {
                all.push((None, &j.carrier, *on, Some(*g), Rect::default()));
            }
        }
        for (own, c, on, g, r) in all {
            let r = of(g, r);
            let f = far(r);
            let small = |v: f32| if g.is_some() { 1.0 } else { v };
            let pull = if self.alone || g.is_some() { 0.0 } else { ((x - r.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if let Some((_, s)) = own.filter(|o| o.0 == Island::Apps) {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: small(0.66 - 0.36 * near) }, motion.emerge(near), after, motion.content_out())
            } else {
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: small(0.72) }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && st.cfg.bar.group_of(i).is_none() && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if st.cfg.bar.edge == Edge::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    pub fn hold(&mut self, st: &State, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), (k, Self::shadow(st)), motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, (k, Self::shadow(st)), from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    pub fn put_back(&self) {
        let (m, b) = (&self.m, self.input_bounds);
        win::place(self.show, m.x, m.y, m.w, m.h);
        win::place(self.input, m.x + b.0, m.y + b.1, b.2, b.3);
        self.raise();
    }
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.note, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None if s.whole.is_some() => self.floor.Children().and_then(|k| k.Remove(&s.glass.root)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        soon(self.shelf.as_ref().and_then(|g| g.tick(now).ok().flatten()));
        match self.mist.as_ref().and_then(|m| m.gone) {
            Some(t) if now >= t => {
                let old = self.mist.take().map(|m| m.root);
                let _ = old.map(|r| self.under.Children().and_then(|k| k.Remove(&r)));
            }
            left => soon(left),
        }
        self.joined.retain(|j| {
            soon(j.glass.tick(now).ok().flatten());
            let keep = !j.leaving || j.glass.leaving();
            if !keep {
                let _ = self.floor.Children().and_then(|k| k.Remove(&j.carrier.visual));
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        if let Some(h) = &mut self.hall {
            match h.tick(now) {
                Some(t) => soon(t),
                None => self.hall = None,
            }
        }
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
        if let Some(h) = &self.hall {
            win::raise(h.win);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_shelf_fills_the_strip_and_shows_one_edge_only() {
        let screen = rect(0.0, 0.0, 1920.0, 1080.0);
        let low = shelf_rect((1920.0, 1080.0), 58.0, Edge::Bottom);
        assert_eq!(low.y, 1022.0);
        assert!(low.x < 0.0 && low.right() > screen.w && low.bottom() > screen.h);
        let high = shelf_rect((1920.0, 1080.0), 58.0, Edge::Top);
        assert_eq!(high.bottom(), 58.0);
        assert!(high.y < 0.0);
    }
    #[test]
    fn start_opens_beside_the_bar_unless_it_is_to_grow_out_of_the_pill() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for at in StartAt::ALL {
            st.cfg.bar.start_at = *at;
            assert_eq!(floats(&st, &What::Start), *at != StartAt::Pill, "{at:?}");
            assert_eq!(grows_from(&st, &What::Home), Some(Island::Pill), "the others stay as they are");
        }
    }
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.start_at = StartAt::Pill;
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }

    #[test]
    fn a_shadow_ends_at_the_next_island() {
        let at = |x, w| rect(x, 0.0, w, 40.0);
        let p = [(Island::Apps, at(100.0, 50.0)), (Island::Pill, at(0.0, 92.0)), (Island::Status, at(400.0, 50.0))];
        assert_eq!(room(&p, Island::Apps, 1.5, 51.0), (Some(12.0), None));
        assert_eq!(room(&p, Island::Pill, 1.5, 51.0), (None, Some(12.0)));
        assert_eq!(room(&p, Island::Status, 1.5, 51.0), (None, None));
        assert_eq!(room(&p, Island::Disk, 1.5, 51.0), (None, None));
    }
    #[test]
    fn islands_stay_readable_on_a_strip_of_any_colour() {
        use smooth_core::color::{rgb, Palette};
        for dark in [true, false] {
            for tint in [0.3, 0.62, 0.95] {
                let pal = Palette::new(dark, rgb(0x7aa2f7), tint);
                for strip in [0xffffff, 0xc8c8d8, 0x808080, 0x7a2030, 0x181818, 0x000000] {
                    let c = beside(rgb(strip), &pal);
                    let seen = c.mix(pal.tint.0.alpha(1.0), pal.tint.0.a);
                    assert!(pal.text.contrast(seen) >= 4.5, "dark {dark} tint {tint} strip {strip:06x}: {}", pal.text.contrast(seen));
                }
            }
        }
        let pal = Palette::new(true, rgb(0x7aa2f7), 0.62);
        assert_eq!(beside(rgb(0x181818), &pal), rgb(0x181818), "a dark app and a dark theme go together");
    }

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_group_opens_slides_and_closes() {
        crate::hidden::there(w!("SmoothGroupTest"), || {
            use crate::{hidden, render};
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(true, None, None);
            use Island::*;
            st.cfg.bar.order = vec![Disk, Memory, Cpu, Pill, Apps, Status, Ai];
            st.cfg.bar.combine = true;
            st.cfg.bar.groups = vec![vec![Disk, Memory, Cpu], vec![Status, Ai]];
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let mut shots = 0;
            let mut film = |o: &mut Overlay, times: &[u64]| {
                for ms in times {
                    hidden::rest(Duration::from_millis(*ms), |now| o.tick(now));
                    hidden::picture(o.show, (100, m.h - 560, 1100, 560), &format!("group-{shots:02}"));
                    shots += 1;
                }
            };
            let open = |i: Island| Shown { panel: Some(Panel { what: What::Widget(i), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() };
            let none = Shown::default();
            o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
            film(&mut o, &[500]);
            assert_eq!(o.joined.len(), 2);
            let before = o.island(Pill).unwrap();
            o.refresh(&st, motion, &open(Memory), 0).unwrap();
            film(&mut o, &[50, 60, 80, 400]);
            let s = o.pop.as_ref().unwrap();
            let (whole, page) = (s.whole.unwrap(), s.rect);
            assert!(whole.bottom() > o.island(Memory).unwrap().bottom() && page.bottom() < o.island(Memory).unwrap().y);
            assert!(o.island(Pill).unwrap().x >= whole.right() + 7.9, "the neighbour has made room");
            assert!(matches!(o.hit(&st, page.cx(), page.cy()), Some((Slot::Pop, _))));
            let cpu = o.island(Cpu).unwrap();
            assert!(matches!(o.hit(&st, cpu.cx(), cpu.cy()), Some((Slot::Bar(Cpu), Some(_)))), "its foot answers as before");
            o.refresh(&st, motion, &open(Cpu), 0).unwrap();
            film(&mut o, &[50, 50, 60, 400]);
            o.refresh(&st, motion, &open(Disk), 0).unwrap();
            film(&mut o, &[50, 50, 60, 400]);
            o.refresh(&st, motion, &Shown { panel: Some(Panel { what: What::Quick(Quick::Main), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() }, 0).unwrap();
            film(&mut o, &[60, 400]);
            assert_eq!(o.leaving.len(), 0, "the first one went home");
            o.refresh(&st, motion, &none, 0).unwrap();
            film(&mut o, &[60, 80, 600]);
            assert_eq!(o.island(Pill).unwrap(), before, "all of it is back in its place");
            assert!(o.pop.is_none() && o.leaving.is_empty());
            o.refresh(&st, motion, &open(Memory), 0).unwrap();
            hidden::rest(Duration::from_millis(80), |now| o.tick(now));
            st.cfg.bar.combine = false;
            o.refresh(&st, motion, &open(Memory), 0).unwrap();
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            assert!(o.joined.is_empty() && o.leaving.is_empty() && o.pop.as_ref().unwrap().whole.is_none());
        });
    }

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn whatever_is_on_the_bar_can_be_in_a_group() {
        crate::hidden::there(w!("SmoothAllTest"), || {
            use crate::{hidden, render};
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            for (n, edge) in [Edge::Bottom, Edge::Top].into_iter().enumerate() {
                let mut st = render::demo(n == 0, None, None);
                use Island::*;
                st.cfg.bar.edge = edge;
                st.cfg.bar.order = vec![Memory, Pill, Apps, Status, Ai];
                (st.cfg.bar.combine, st.cfg.bar.groups) = (true, vec![vec![Pill, Apps, Status]]);
                let mut o = Overlay::new(&gfx, &st, &m).unwrap();
                let y = if n == 0 { m.h - 800 } else { 0 };
                for (k, what) in [None, Some(What::Home), Some(What::Quick(Quick::Main)), Some(What::Start), Some(What::Weather), None].into_iter().enumerate() {
                    let panel = what.map(|what| Panel { what, monitor: m.id, from: rect(900.0, if n == 0 { m.h as f32 - 50.0 } else { 10.0 }, 40.0, 40.0) });
                    o.refresh(&st, motion, &Shown { panel, ..Default::default() }, crate::views::topic::ALL).unwrap();
                    hidden::rest(Duration::from_millis(900), |now| o.tick(now));
                    hidden::picture(o.show, (460, y, 1000, 800), &format!("all-{}", n * 6 + k));
                    assert!(o.leaving.is_empty() && o.island(Apps).is_some());
                }
            }
        });
    }

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn an_island_leaves_a_long_group() {
        crate::hidden::there(w!("SmoothLongTest"), || {
            use crate::{hidden, render};
            use Island::*;
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(false, None, None);
            render::steam(&mut st);
            st.cfg.bar.order = vec![Memory, TaskManager, Find, Pill, Apps, Status, Ai, Steam, ShowDesktop];
            (st.cfg.bar.combine, st.cfg.bar.groups) = (true, vec![st.cfg.bar.order.clone()]);
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            let open = |i: Island| Shown { panel: Some(Panel { what: What::Widget(i), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() };
            let mut shots = 0;
            let mut film = |o: &mut Overlay, times: &[u64]| {
                for ms in times {
                    hidden::rest(Duration::from_millis(*ms), |now| o.tick(now));
                    hidden::picture(o.show, (0, m.h - 560, m.w, 560), &format!("long-{shots:02}"));
                    shots += 1;
                }
            };
            let row = |o: &Overlay| o.bar.iter().map(|b| b.1.rect).fold((f32::MAX, 0.0f32), |a, r| (a.0.min(r.x), a.1.max(r.right())));
            o.refresh(&st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
            film(&mut o, &[500]);
            let all = row(&o);
            o.refresh(&st, motion, &open(Steam), 0).unwrap();
            film(&mut o, &[60, 60, 700]);
            let s = o.pop.as_ref().unwrap();
            assert!(s.rect.w < 600.0 && s.whole == Some(s.rect) && s.rect.bottom() < o.island(Steam).unwrap().y);
            assert_eq!(row(&o), all, "nobody had to move for it");
            o.refresh(&st, motion, &open(Memory), 0).unwrap();
            film(&mut o, &[60, 60, 700]);
            o.refresh(&st, motion, &Shown::default(), 0).unwrap();
            film(&mut o, &[700]);
            st.cfg.bar.groups[0].retain(|i| *i != Apps);
            st.cfg.bar.gather();
            o.refresh(&st, motion, &Shown::default(), 0).unwrap();
            film(&mut o, &[60, 100, 700]);
            let now = row(&o);
            assert!((now.0 + now.1 - o.ctx.w).abs() < 4.0, "all of it is in the middle: {now:?}");
            assert_eq!(o.bar.len(), 9);
            assert!(o.bar.iter().all(|b| b.1.glass.is_bare() == (b.0 != Apps)) && o.carriers.len() == 9 && o.leaving.is_empty());
            st.cfg.bar.groups[0].push(Apps);
            st.cfg.bar.gather();
            o.refresh(&st, motion, &Shown::default(), 0).unwrap();
            film(&mut o, &[700]);
            assert!(o.bar.iter().all(|b| b.1.glass.is_bare()));
        });
    }

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_browser_gets_its_ring() {
        crate::hidden::there(w!("SmoothRingTest"), || {
            use crate::{hidden, render};
            use smooth_core::config::DownloadSource;
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(true, None, None);
            st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Status];
            st.cfg.downloads.ring = true;
            let task = st.tasks.first().unwrap().clone();
            st.wins.push(smooth_platform::wins::Win { hwnd: 401, title: "Edge".into(), aumid: task.id.clone(), exe: r"C:\Edge\msedge.exe".into(), pid: 1, minimized: false, monitor: m.id });
            st.tasks[0].windows = vec![401];
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            let mut shots = 0;
            let mut step = |o: &mut Overlay, st: &State, times: &[u64]| {
                o.refresh(st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
                for ms in times {
                    hidden::rest(Duration::from_millis(*ms), |now| o.tick(now));
                    hidden::picture(o.show, (m.w / 2 - 420, m.h - 90, 840, 90), &format!("ring-{shots:02}"));
                    shots += 1;
                }
            };
            step(&mut o, &st, &[400]);
            let load = |done, total| smooth_platform::downloads::Download { done, total, ..smooth_platform::downloads::Download::sample("web:a", DownloadSource::Browsers, "Edge") };
            st.downloads = vec![load(1, None)];
            step(&mut o, &st, &[500, 400]);
            for done in [20, 55, 90] {
                st.downloads = vec![load(done, Some(100))];
                step(&mut o, &st, &[700, 1300]);
            }
            st.downloads.clear();
            st.web_full = vec![("Edge", Instant::now())];
            step(&mut o, &st, &[120, 500]);
            st.web_full.clear();
            step(&mut o, &st, &[500]);
        });
    }

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn apps_wear_their_badges() {
        crate::hidden::there(w!("SmoothBadgeTest"), || {
            use crate::{hidden, render};
            use smooth_platform::tray::{Pace, Progress};
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(true, None, None);
            st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Status];
            let ids: Vec<String> = st.tasks.iter().map(|t| t.id.to_lowercase()).collect();
            st.tasks[1].windows = vec![402];
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            let mut shots = 0;
            let mut step = |o: &mut Overlay, st: &State| {
                o.refresh(st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
                hidden::rest(Duration::from_millis(700), |now| o.tick(now));
                hidden::picture(o.show, (m.w / 2 - 420, m.h - 90, 840, 90), &format!("badge-{shots:02}"));
                shots += 1;
            };
            step(&mut o, &st);
            st.numbers = [(ids[0].clone(), "3".into()), (ids[2].clone(), String::new()), (ids[4].clone(), "99+".into())].into();
            step(&mut o, &st);
            st.numbers.insert(ids[0].clone(), "12".into());
            st.progress.insert(402, Progress { percent: 20, pace: Pace::Going });
            step(&mut o, &st);
            st.progress.insert(402, Progress { percent: 80, pace: Pace::Paused });
            st.numbers.remove(&ids[2]);
            step(&mut o, &st);
            st.progress.clear();
            st.numbers.clear();
            step(&mut o, &st);
        });
    }

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn all_but_the_bar_is_blurred() {
        crate::hidden::there(w!("SmoothMistTest"), || {
            use crate::{hidden, render};
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let st = render::demo(true, None, None);
            let wall = Bitmap::new(16, 9, (0..144).flat_map(|i| [200 - (i % 16) as u8 * 12, 40, (i % 16) as u8 * 12, 255]).collect::<Vec<u8>>());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            o.refresh(&st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
            let look = |o: &mut Overlay, ms, name: &str| {
                hidden::rest(Duration::from_millis(ms), |now| o.tick(now));
                hidden::picture(o.show, (0, 0, m.w, m.h), name);
            };
            look(&mut o, 500, "mist-0");
            o.mist(motion, true, false, Some(&wall)).unwrap();
            look(&mut o, 350, "mist-1");
            o.mist(motion, true, false, Some(&wall)).unwrap();
            look(&mut o, 900, "mist-2");
            o.mist(motion, false, false, Some(&wall)).unwrap();
            hidden::rest(Duration::from_millis(100), |now| o.tick(now));
            o.mist(motion, true, false, Some(&wall)).unwrap();
            hidden::rest(Duration::from_millis(1000), |now| o.tick(now));
            assert_eq!(o.under.Children().unwrap().Count().unwrap(), 1);
            o.mist(motion, false, false, None).unwrap();
            look(&mut o, 500, "mist-3");
            assert!(o.mist.is_none() && o.under.Children().unwrap().Count().unwrap() == 0, "nothing is left of it");
        });
    }
}
