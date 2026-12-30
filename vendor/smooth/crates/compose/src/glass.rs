use crate::effect::Effect;
use crate::gfx::Gfx;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

#[derive(Clone)]
pub enum Backdrop {
    Live,
    Wallpaper(CompositionBrush),
    Solid,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    pub shadow: CompositionNineGridBrush,
    pub shadow_reach: f32,
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32) -> Result<GlassStyle> {
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale).round());
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels(n, reach, corner, strength);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        Ok(GlassStyle { backdrop, shadow: nine, shadow_reach: reach })
    }
}

fn drop_of(reach: f32) -> f32 {
    (reach * 0.18).round()
}
fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let t = d + drop_of(reach);
            let out_there = t.max(0.0);
            let soft = (1.0 - out_there / (reach + drop_of(reach))).clamp(0.0, 1.0).powf(2.4) * 0.40;
            let tight = (1.0 - out_there / (reach * 0.3)).clamp(0.0, 1.0).powi(2) * 0.16;
            let under = (1.0 + t.min(0.0) / (reach * 0.25)).clamp(0.0, 1.0);
            let a = ((soft + tight) * under * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub type Sides = (Option<f32>, Option<f32>);

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    pub content: ContainerVisual,
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    shaded: Cell<(Sides, f32)>,
    bared: Cell<bool>,
    fade_until: Cell<Option<Instant>>,
    frost: RefCell<Option<SpriteVisual>>,
    washed: RefCell<Option<Wash>>,
}
struct Wash {
    brush: CompositionColorBrush,
    now: (Color, f32),
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];
const LIFT: &HSTRING = h!("lift");
const SINK: &HSTRING = h!("sink");
const CORNER3: &str = "Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay - g.lift, 0)";
const WHOLE: &str = "Vector2(g.w, g.h + g.lift)";
const ROUNDED: &str = "Min(g.r, (g.h + g.lift) / 2)";

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay"), LIFT, SINK]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay - g.lift)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from(CORNER3))?;
        let size = expr(&HSTRING::from(WHOLE))?;
        let radius = expr(&HSTRING::from(format!("Vector2({ROUNDED}, {ROUNDED})")))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay - g.lift + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h + g.lift - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(&HSTRING::from(format!("Vector2({ROUNDED} - 0.5, {ROUNDED} - 0.5)")))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            shadow,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            shaded: Cell::new(((None, None), 0.0)),
            bared: Cell::new(false),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            washed: RefCell::new(None),
        })
    }

    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    pub fn wash(&self, colour: Color, own: f32, time: Duration) -> Result<()> {
        let c = &self.gfx.compositor;
        let mut washed = self.washed.borrow_mut();
        if washed.is_none() {
            if colour.a <= 0.0 && own >= 1.0 {
                return Ok(());
            }
            let v = c.CreateSpriteVisual()?;
            v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
            let brush = c.CreateColorBrushWithColor(ui_color(colour.alpha(0.0)))?;
            v.SetBrush(&brush)?;
            self.tint.Parent()?.Children()?.InsertBelow(&v, &self.tint)?;
            *washed = Some(Wash { brush, now: (colour.alpha(0.0), 1.0) });
        }
        let Some(w) = washed.as_mut().filter(|w| w.now != (colour, own)) else { return Ok(()) };
        let to = if colour.a <= 0.0 { w.now.0.alpha(0.0) } else { colour };
        w.now = (colour, own);
        let a = c.CreateColorKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, ui_color(to))?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        w.brush.StartAnimation(h!("Color"), &a)?;
        fade(&self.rim, None, own, time, Duration::ZERO)?;
        fade(&self.tint, None, own, time, Duration::ZERO)
    }
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(&HSTRING::from(CORNER3))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(&HSTRING::from(WHOLE))?)?;
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;
        self.tint.SetBrush(&tint)?;

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.alpha(p.rim.a * 0.3)))?)?;
        self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;

        self.shadow.SetBrush(&s.shadow)?;
        let r = s.shadow_reach;
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - g.lift - {r} + {}, 0)", drop_of(r))))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + g.lift + {})", r * 2.0, r * 2.0)))?)
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay + g.sink, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    pub fn hang(&self, lift: f32) -> Result<()> {
        self.props.InsertScalar(LIFT, lift)
    }
    pub fn sink(&self, by: f32) -> Result<()> {
        self.props.InsertScalar(SINK, by)
    }
    pub fn bare(&self, on: bool) -> Result<()> {
        if self.bared.replace(on) == on {
            return Ok(());
        }
        for v in [&self.backdrop, &self.tint, &self.shadow] {
            v.SetIsVisible(!on)?;
        }
        self.rim.SetIsVisible(!on)
    }
    pub fn is_bare(&self) -> bool {
        self.bared.get()
    }
    pub fn flare(&self, r: f32, colour: Color) -> Result<()> {
        for left in [true, false] {
            let l = self.gfx.layer()?;
            l.paint(r, r, 1.0, |p| p.flare(left, colour))?;
            let x = if left { format!("-{r}") } else { "+ g.w".into() };
            l.visual.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax {x}, Min(g.py - g.h * g.ay, 0), 0)")))?)?;
            self.root.Children()?.InsertAtTop(&l.visual)?;
        }
        Ok(())
    }

    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        zoom(&self.root, None, 0.96, time)
    }
    pub fn unfold(&self, home: Home, time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: home.at.0, Y: home.at.1, Z: 0.0 })?;
        let ease = self.gfx.compositor.CreateCubicBezierEasingFunction(Vector2 { X: 0.12, Y: 0.9 }, Vector2 { X: 0.2, Y: 1.0 })?;
        self.run(&SIDES, Some(home.small), 0.0, 1.0, 1.0, &ease, time)?;
        self.run(&[h!("Opacity")], Some(0.0), 0.0, 1.0, 0.3, &ease, time)
    }
    pub fn stow(&self, home: Home, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        self.root.SetCenterPoint(Vector3 { X: home.at.0, Y: home.at.1, Z: 0.0 })?;
        let ease = self.gfx.compositor.CreateCubicBezierEasingFunction(Vector2 { X: 0.45, Y: 0.05 }, Vector2 { X: 0.8, Y: 0.55 })?;
        self.run(&SIDES, None, 0.0, home.small, 1.0, &ease, time)?;
        self.run(&[h!("Opacity")], None, 0.7, 0.0, 1.0, &ease, time)
    }
    #[allow(clippy::too_many_arguments)]
    fn run(&self, names: &[&HSTRING], from: Option<f32>, out: f32, to: f32, there: f32, ease: &CubicBezierEasingFunction, time: Duration) -> Result<()> {
        let a = self.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        match from {
            Some(f) => a.InsertKeyFrame(out, f)?,
            None => a.InsertExpressionKeyFrame(out, h!("this.StartingValue"))?,
        }
        a.InsertKeyFrameWithEasingFunction(there, to, ease)?;
        if there < 1.0 {
            a.InsertKeyFrame(1.0, to)?;
        }
        a.SetDuration(span(time))?;
        names.iter().try_for_each(|n| self.root.StartAnimation(n, &a))
    }
    pub fn shade(&self, sides: Sides, reach: f32) -> Result<()> {
        if self.shaded.replace((sides, reach)) == (sides, reach) {
            return Ok(());
        }
        if sides == (None, None) {
            return self.shadow.SetClip(None::<&CompositionClip>);
        }
        let clip = self.gfx.compositor.CreateInsetClip()?;
        clip.SetLeftInset(sides.0.map_or(0.0, |s| (reach - s).max(0.0)))?;
        clip.SetRightInset(sides.1.map_or(0.0, |s| (reach - s).max(0.0)))?;
        self.shadow.SetClip(&clip)
    }
    pub fn dim(&self, to: f32, time: Duration) -> Result<()> {
        if to > 0.0 {
            let from = (!self.root.IsVisible()?).then_some(0.0);
            self.visible.set(true);
            self.fade_until.set(None);
            self.root.SetIsVisible(true)?;
            return fade(&self.root, from, to.min(1.0), time, Duration::ZERO);
        }
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)
    }
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub at: (f32, f32),
    pub small: f32,
}
impl Home {
    pub fn new(panel: Rect, from: Rect) -> Home {
        let small = (from.w.min(from.h * 1.6) / panel.w.max(1.0)).clamp(0.04, 0.6);
        let stays = |from: f32, own: f32| (from - small * own) / (1.0 - small);
        Home { at: (stays(from.cx(), panel.cx()), stays(from.cy(), panel.cy())), small }
    }
}

const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::WinRT::*;

    #[test]
    fn a_panel_comes_and_flies_back() {
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        crate::gfx::com_stays();
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = Gfx::new().unwrap();
        let glass = Glass::new(&gfx, (800.0, 600.0)).unwrap();
        glass.show().unwrap();
        let time = Duration::from_millis(200);
        for (hex, own) in [(0x204060u32, 0.2), (0x802010, 0.2)] {
            glass.wash(smooth_shapes::color::rgb(hex).alpha(0.8), own, time).unwrap();
        }
        glass.wash(Color::BLACK.alpha(0.0), 1.0, Duration::ZERO).unwrap();
        let home = Home::new(rect(100.0, 50.0, 500.0, 300.0), rect(400.0, 560.0, 40.0, 40.0));
        glass.unfold(home, time).unwrap();
        assert!(glass.visible() && !glass.leaving());
        glass.stow(home, time).unwrap();
        assert!(glass.leaving() && !glass.visible());
        assert!(glass.tick(Instant::now()).unwrap().is_some(), "still to be seen");
        assert!(glass.tick(Instant::now() + time).unwrap().is_none() && !glass.leaving());
        glass.show().unwrap();
        glass.stow(home, Duration::ZERO).unwrap();
        assert!(!glass.leaving() && !glass.visible());
    }
    #[test]
    fn a_panel_ends_on_the_button_it_came_from() {
        let (panel, button) = (rect(620.0, 300.0, 1000.0, 612.0), rect(490.0, 1030.0, 73.0, 40.0));
        let h = Home::new(panel, button);
        let end = |v: f32, stays: f32| stays + (v - stays) * h.small;
        assert!((end(panel.cx(), h.at.0) - button.cx()).abs() < 0.01 && (end(panel.cy(), h.at.1) - button.cy()).abs() < 0.01);
        assert!(panel.w * h.small <= button.w && h.small > 0.03);
        assert!(Home::new(panel, rect(5.0, 5.0, 0.0, 0.0)).small > 0.0, "a point will do");
    }

    #[test]
    fn the_shadow_is_soft_and_only_around_the_glass() {
        let (reach, corner) = (34.0, 22.0);
        let n = (reach + corner) as u32 * 2 + 2;
        let line = |strength: f32| -> Vec<u8> {
            let px = shadow_pixels(n, reach, corner, strength);
            (0..n).map(|y| px[((y * n + n / 2) * 4 + 3) as usize]).collect()
        };
        let one = line(1.0);
        assert_eq!(one[n as usize / 2], 0, "nothing below the glass");
        assert!(one[n as usize - 1] < 4, "gone where the picture ends: {}", one[n as usize - 1]);
        let edge = (n as f32 - reach - drop_of(reach)) as usize;
        assert!(one[edge..].windows(2).all(|w| w[0] >= w[1]), "{:?}", &one[edge..]);
        assert!((120..160).contains(&one[edge]), "{}", one[edge]);
        assert!(line(1.5).iter().all(|a| *a < 230), "never a black edge");
        assert!(line(0.0).iter().all(|a| *a == 0));
    }
}
