use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: ((hex >> 16) & 255) as f32 / 255.0, g: ((hex >> 8) & 255) as f32 / 255.0, b: (hex & 255) as f32 / 255.0, a: 1.0 }
}

impl Color {
    pub const WHITE: Color = rgb(0xffffff);
    pub const BLACK: Color = rgb(0);
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
    pub fn luminance(self) -> f32 {
        let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn hsl(self) -> (f32, f32, f32) {
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        let (l, d) = ((mx + mn) / 2.0, mx - mn);
        if d < 1e-5 {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let h = if mx == self.r {
            ((self.g - self.b) / d).rem_euclid(6.0)
        } else if mx == self.g {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };
        (h * 60.0, s.min(1.0), l)
    }
    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r, g, b) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        Color { r: r + m, g: g + m, b: b + m, a: 1.0 }
    }
    pub fn hex(self) -> String {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", q(self.r), q(self.g), q(self.b))
    }
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.trim().trim_start_matches('#');
        (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(rgb)
    }
}

fn seen(c: Color) -> (f32, f32, f32) {
    let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (f(c.r), f(c.g), f(c.b));
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let x = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let y = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, x.hypot(y), y.atan2(x))
}
fn as_seen(l: f32, strength: f32, hue: f32) -> Color {
    let f = |c: f32| if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    let mut k = strength;
    loop {
        let (x, y) = (k * hue.cos(), k * hue.sin());
        let a = (l + 0.396_337_78 * x + 0.215_803_76 * y).powi(3);
        let b = (l - 0.105_561_346 * x - 0.063_854_17 * y).powi(3);
        let c = (l - 0.089_484_18 * x - 1.291_485_5 * y).powi(3);
        let rgb = [4.076_741_7 * a - 3.307_711_6 * b + 0.230_969_94 * c, -1.268_438 * a + 2.609_757_4 * b - 0.341_319_4 * c, -0.004_196_086 * a - 0.703_418_6 * b + 1.707_614_7 * c];
        if k <= 0.0 || rgb.iter().all(|v| (-0.0005..=1.0005).contains(v)) {
            let [r, g, b] = rgb.map(|v| f(v.clamp(0.0, 1.0)));
            return Color { r, g, b, a: 1.0 };
        }
        k = (k - 0.004).max(0.0);
    }
}

pub fn accent(rgba: &[u8]) -> Option<Color> {
    const N: usize = 36;
    #[derive(Clone, Copy, Default)]
    struct Bin {
        all: f32,
        sure: f32,
        x: f32,
        y: f32,
        l: f32,
        k: f32,
    }
    let mut bins = [Bin::default(); N];
    let mut n = 0f32;
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
        let (l, k, h) = seen(Color { r: p[0] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[2] as f32 / 255.0, a: 1.0 });
        n += 1.0;
        let w = k * ((k - 0.03) / 0.05).clamp(0.0, 1.0) * l * l;
        if w <= 0.0 {
            continue;
        }
        let b = &mut bins[(h.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * N as f32) as usize % N];
        let q = w * k;
        *b = Bin { all: b.all + w, sure: b.sure + q, x: b.x + q * k * h.cos(), y: b.y + q * k * h.sin(), l: b.l + q * l, k: b.k + q * k };
    }
    let around = |i: usize| [bins[(i + N - 1) % N], bins[i], bins[(i + 1) % N]];
    let smooth = |i: usize| around(i).iter().map(|b| b.all).sum::<f32>() * 0.6 + bins[i].all * 0.4;
    let i = (0..N).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b)))?;
    let of = |f: fn(&Bin) -> f32| around(i).iter().map(f).sum::<f32>();
    if of(|b| b.all) <= n * 0.0002 {
        return None;
    }
    let sure = of(|b| b.sure);
    let strength = of(|b| b.k) / sure;
    let strength = if strength < 0.13 { (strength * 1.2).clamp(0.07, 0.13) } else { strength.min(0.21) };
    Some(on_glass(of(|b| b.l) / sure, strength, of(|b| b.y).atan2(of(|b| b.x))))
}
fn on_glass(l: f32, strength: f32, hue: f32) -> Color {
    let mut l = l.clamp(0.64, 0.88);
    loop {
        let c = as_seen(l, strength, hue);
        if l >= 1.0 || c.contrast(rgb(0x131318)) >= 5.0 {
            return c;
        }
        l += 0.01;
    }
}

pub fn vivid(c: Color) -> Color {
    let (h, s, l) = c.hsl();
    readable(Color::from_hsl(h, s.clamp(0.55, 0.85), l.clamp(0.58, 0.68)))
}
pub fn readable(mut out: Color) -> Color {
    let (mut l, k, h) = seen(out);
    while l < 1.0 && out.contrast(rgb(0x131318)) < 5.0 {
        l = (l + 0.01).min(1.0);
        out = as_seen(l, k, h);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub card: Color,
    pub track: Color,
    pub well: Color,
    pub raised: Color,
    pub glow: Color,
    pub line: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub tint: (Color, Color),
    pub solid: Color,
    pub rim: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
}

impl Palette {
    pub fn new(dark: bool, accent: Color, strength: f32) -> Self {
        let (h, _, _) = accent.hsl();
        let strength = strength.clamp(0.3, 0.95);
        let on_accent = if accent.contrast(rgb(0x101014)) >= accent.contrast(Color::WHITE) { rgb(0x101014) } else { Color::WHITE };
        if dark {
            let base = Color::from_hsl(h, 0.16, 0.075);
            let deep = Color::from_hsl(h, 0.20, 0.055);
            Self {
                dark,
                text: rgb(0xf6f6f8),
                dim: Color::WHITE.alpha(0.66),
                faint: Color::WHITE.alpha(0.42),
                card: Color::WHITE.alpha(0.065),
                track: Color::WHITE.alpha(0.12),
                well: Color::WHITE.alpha(0.065),
                raised: Color::WHITE.alpha(0.17),
                glow: Color::WHITE.alpha(0.065),
                line: Color::WHITE.alpha(0.09),
                accent,
                on_accent,
                tint: (base.alpha(strength), deep.alpha((strength + 0.08).min(0.97))),
                solid: Color::from_hsl(h, 0.10, 0.09),
                rim: Color::WHITE.alpha(0.16),
                good: rgb(0x4ade80),
                warn: rgb(0xfbbf24),
                bad: rgb(0xf87171),
            }
        } else {
            let strength = 1.0 - (1.0 - strength) * 0.62;
            let base = Color::from_hsl(h, 0.30, 0.97);
            let mut accent = accent;
            while accent.contrast(Color::WHITE) < 4.5 {
                accent = accent.mix(Color::BLACK, 0.06);
            }
            Self {
                dark,
                text: rgb(0x16161a),
                dim: Color::BLACK.alpha(0.62),
                faint: Color::BLACK.alpha(0.44),
                card: Color::WHITE.alpha(0.46),
                track: Color::BLACK.alpha(0.08),
                well: Color::BLACK.alpha(0.055),
                raised: Color::WHITE.alpha(0.88),
                glow: Color::BLACK.alpha(0.045),
                line: Color::BLACK.alpha(0.08),
                accent,
                on_accent: Color::WHITE,
                tint: (base.alpha(strength), base.mix(Color::from_hsl(h, 0.35, 0.9), 0.6).alpha((strength + 0.06).min(0.97))),
                solid: Color::from_hsl(h, 0.16, 0.95),
                rim: Color::WHITE.alpha(0.7),
                good: rgb(0x16a34a),
                warn: rgb(0xb45309),
                bad: rgb(0xdc2626),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hsl_round_trip() {
        for c in [0x336699, 0xffcc00, 0x10ff80, 0x7f7f7f, 0xd76689] {
            let (h, s, l) = rgb(c).hsl();
            assert_eq!(Color::from_hsl(h, s, l).hex(), rgb(c).hex());
        }
    }
    #[test]
    fn the_eye_sees_the_same_colour_again() {
        for c in [0x336699, 0xffcc00, 0x10ff80, 0x7f7f7f, 0xd76689, 0x0000ff] {
            let (l, k, h) = seen(rgb(c));
            assert_eq!(as_seen(l, k, h).hex(), rgb(c).hex());
        }
        let (h, ..) = readable(rgb(0x2040d0)).hsl();
        assert!((215.0..240.0).contains(&h), "{h}");
    }
    #[test]
    fn a_dull_colour_becomes_readable_and_keeps_its_hue() {
        let c = readable(rgb(0x7b797d));
        assert!(c.contrast(rgb(0x131318)) >= 5.0);
        assert!(c.hsl().1 < 0.1, "grey stays grey");
        assert_eq!(readable(Color::WHITE), Color::WHITE);
    }
    #[test]
    fn accent_follows_the_image() {
        let img = |hex: u32, n: usize| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255].repeat(n);
        let mut px = img(0x808080, 600);
        px.extend(img(0xd05070, 300));
        px.extend(img(0x3060c0, 100));
        let (h, ..) = accent(&px).unwrap().hsl();
        assert!(!(20.0..=330.0).contains(&h), "{h}");
        assert_eq!(accent(&img(0x404040, 100)), None);
        let near = |a: Color, b: u32| (a.r - rgb(b).r).abs() < 0.06 && (a.g - rgb(b).g).abs() < 0.06 && (a.b - rgb(b).b).abs() < 0.06;
        for c in [0x3b8bff, 0xff5c7a, 0x2fc18c] {
            let got = accent(&img(c, 100)).unwrap();
            assert!(near(got, c), "{} for {c:06x}", got.hex());
        }
        let mut sky = img(0x5a6472, 960);
        sky.extend(img(0xe8e020, 40));
        let (h, s, _) = accent(&sky).unwrap().hsl();
        assert!((52.0..68.0).contains(&h) && s > 0.6, "{h} {s}");
        let mut two = img(0xb8862f, 100);
        two.extend(img(0x9a9a2c, 100));
        assert!(accent(&two).is_some());
        let mut glow = img(0x07083a, 700);
        glow.extend(img(0x12a070, 300));
        let (h, ..) = accent(&glow).unwrap().hsl();
        assert!((130.0..180.0).contains(&h), "{h}");
        assert_eq!(accent(&[]), None);
    }
    #[test]
    fn text_is_readable_on_every_accent() {
        for h in (0..360).step_by(15) {
            for dark in [true, false] {
                let p = Palette::new(dark, vivid(Color::from_hsl(h as f32, 0.9, 0.4)), 0.7);
                assert!(p.text.contrast(p.solid) > 7.0);
                assert!(p.on_accent.contrast(p.accent) > 3.0, "hue {h} dark {dark}: {}", p.on_accent.contrast(p.accent));
            }
        }
    }
}
