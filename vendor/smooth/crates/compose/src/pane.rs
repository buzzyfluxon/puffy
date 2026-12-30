use crate::effect::Effect;
use crate::gfx::{Gfx, Layer};
use crate::painter::Bitmap;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub dark: bool,
    pub glow: f32,
}

pub struct Wall {
    pub at: (i32, i32, i32, i32),
    picture: Layer,
}
impl Wall {
    pub fn new(gfx: &Rc<Gfx>, at: (i32, i32, i32, i32), b: &Bitmap) -> Result<Wall> {
        let picture = gfx.layer()?;
        picture.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
        picture.stretch()?;
        Ok(Wall { at, picture })
    }
}

pub struct Pane {
    _target: DesktopWindowTarget,
    sheet: SpriteVisual,
    walls: Vec<(SpriteVisual, (i32, i32))>,
}

impl Pane {
    pub fn new(gfx: &Gfx, win: HWND) -> Result<Pane> {
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(win, false)? };
        let sheet = c.CreateSpriteVisual()?;
        sheet.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&sheet)?;
        Ok(Pane { _target: target, sheet, walls: vec![] })
    }
    pub fn style(&mut self, gfx: &Gfx, tone: Tone, walls: &[Wall]) -> Result<()> {
        let c = &gfx.compositor;
        let src = || CompositionEffectSourceParameter::Create(h!("behind"))?.cast::<IGraphicsEffectSource>();
        let colour = |amount| Ok::<_, Error>(Effect::saturation(src()?, amount));
        let factory = if tone.dark {
            let glow = Effect::exposure(colour(2.0)?.cast()?, tone.glow);
            c.CreateEffectFactory(&glow).or_else(|_| c.CreateEffectFactory(&colour(1.8)?))?
        } else {
            c.CreateEffectFactory(&colour(1.5)?)?
        };
        let brush = |source: &CompositionBrush| {
            let b = factory.CreateBrush()?;
            b.SetSourceParameter(h!("behind"), source)?;
            Ok::<_, Error>(b)
        };
        let kids = self.sheet.Children()?;
        kids.RemoveAll()?;
        self.walls.clear();
        if walls.is_empty() {
            return self.sheet.SetBrush(&brush(&c.CreateHostBackdropBrush()?.cast()?)?);
        }
        self.sheet.SetBrush(None)?;
        for w in walls {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: w.at.2 as f32, Y: w.at.3 as f32 })?;
            v.SetBrush(&brush(&w.picture.brush().cast()?)?)?;
            kids.InsertAtTop(&v)?;
            self.walls.push((v, (w.at.0, w.at.1)));
        }
        Ok(())
    }
    pub fn place(&self, x: i32, y: i32) -> Result<()> {
        self.walls.iter().try_for_each(|(v, at)| v.SetOffset(Vector3 { X: (at.0 - x) as f32, Y: (at.1 - y) as f32, Z: 0.0 }))
    }
    pub fn appear(&self, time: Duration) -> Result<()> {
        crate::glass::fade(&self.sheet, Some(0.0), 1.0, time, Duration::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::WinRT::*;

    #[test]
    fn windows_knows_the_effects_of_the_glass() {
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        crate::gfx::com_stays();
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let c = Compositor::new().unwrap();
        let src = || CompositionEffectSourceParameter::Create(h!("behind")).unwrap().cast::<IGraphicsEffectSource>().unwrap();
        c.CreateEffectFactory(&Effect::saturation(src(), 1.5)).unwrap();
        for stops in [-0.4, 0.2, 0.9] {
            let glow = Effect::exposure(Effect::saturation(src(), 2.0).cast().unwrap(), stops);
            c.CreateEffectFactory(&glow).unwrap().CreateBrush().unwrap();
        }
    }
}
