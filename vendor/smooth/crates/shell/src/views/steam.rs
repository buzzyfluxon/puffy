use super::bar::percent;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::DownloadSource;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::steam::Game;
use std::path::PathBuf;

const PAD: f32 = 16.0;
const GAP: f32 = 9.0;
const TALL: (f32, f32) = (88.0, 132.0);
const WIDE_H: f32 = 41.0;
const HEAD: f32 = 36.0;
const LABEL: f32 = 32.0;
const LOAD: f32 = 46.0;
const ROW: f32 = TALL.1 + GAP;
const ROWS: usize = 2;
pub const COVER: &str = "cover:";

fn columns(st: &State) -> usize {
    st.games.as_ref().map_or(5, |g| g.len()).clamp(3, 5)
}
fn recent(st: &State) -> Vec<&Game> {
    let mut all: Vec<&Game> = st.games.iter().flatten().filter(|g| g.played > 0).collect();
    all.sort_by_key(|g| std::cmp::Reverse(g.played));
    all.truncate(columns(st));
    all
}
fn loading(st: &State) -> Option<&smooth_platform::downloads::Download> {
    st.downloads.iter().find(|d| d.source == DownloadSource::Steam)
}
fn rows(st: &State) -> usize {
    st.games.as_ref().map_or(0, |g| g.len()).div_ceil(columns(st))
}

pub fn size(st: &State, max: f32) -> (f32, f32) {
    let n = columns(st) as f32;
    let games = if rows(st) == 0 { 150.0 } else { rows(st).min(ROWS) as f32 * ROW - GAP };
    let load = if loading(st).is_some() { LOAD + 10.0 } else { 0.0 };
    let last = if recent(st).is_empty() { 0.0 } else { LABEL + WIDE_H };
    (n * TALL.0 + (n - 1.0) * GAP + PAD * 2.0, (PAD * 2.0 + HEAD + load + games + last).min(max))
}

fn cover(ui: &mut Ui, r: Rect, g: &Game, p: &Option<PathBuf>) {
    let c = ui.c;
    let there = p.as_ref().filter(|_| ui.p.sees(r)).and_then(|p| ui.st.icon(&format!("{COVER}{}", p.to_string_lossy())));
    match there {
        Some(b) => ui.p.image(&b, r, 9.0, if g.installed { 1.0 } else { 0.55 }),
        None => {
            ui.p.fill(r, 9.0, c.track);
            if p.is_none() {
                ui.para(&g.name, r.inset(8.0, 8.0), 11.5, c.dim);
            }
        }
    }
    if !g.installed {
        let q = rect(r.right() - 25.0, r.bottom() - 25.0, 19.0, 19.0);
        ui.p.circle(q.cx(), q.cy(), 9.5, smooth_core::color::Color::BLACK.alpha(0.6));
        ui.p.icon(g::DOWNLOAD, q, 10.0, smooth_core::color::Color::WHITE);
    }
    let name = if g.name.is_empty() { tr("Steam game") } else { &g.name };
    let (label, act) = if g.installed { (name.to_string(), Act::Launch(format!("steam://rungameid/{}", g.id))) } else { (format!("{name}, {}", tr("not installed")), Act::Url(format!("steam://nav/games/details/{}", g.id))) };
    let s = ui.spot(r, &label, 9.0, act);
    s.tip = Some(label);
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut h = a.cut_top(HEAD);
    h.cut_bottom(8.0);
    for (glyph, label, to) in [(g::OPEN, tr("Open {}").replace("{}", "Steam"), "main"), (g::GAMEPAD, tr("Big Picture").into(), "bigpicture"), (g::DOWNLOAD, tr("Downloads").into(), "downloads")] {
        let r = h.cut_right(34.0).center(28.0, 28.0);
        ui.icon_button(r, glyph, &label, Act::Url(format!("steam://open/{to}"))).tip = Some(label.clone());
    }
    let w = ui.p.measure("Steam", 15.0, 600) + 14.0;
    ui.text("Steam", h.cut_left(w), 15.0, 600, c.text);
    let online = st.steam.as_ref().is_some_and(|s| s.online);
    ui.p.circle(h.x + 4.0, h.cy() + 0.5, 4.0, if online { c.good } else { c.faint });
    h.cut_left(15.0);
    ui.text(if online { tr("Online") } else { tr("Offline") }, h, 12.5, 400, c.dim);

    if let Some(d) = loading(st) {
        let r = a.cut_top(LOAD);
        a.cut_top(10.0);
        ui.card(r);
        let mut q = r.inset(12.0, 8.0);
        let right = d.share().map_or_else(|| super::downloads::state_name(d.state).to_string(), percent);
        let mut top = q.cut_top(18.0);
        let w = ui.p.measure(&right, 12.5, 600) + 4.0;
        ui.right(&right, top.cut_right(w), 12.5, 600, c.text);
        ui.text(&d.name, top, 12.5, 600, c.text);
        if let Some(v) = d.share() {
            super::downloads::line(ui, rect(q.x, q.bottom() - 6.0, q.w, 4.0), v);
        }
        ui.spot(r, &format!("{}, {right}", d.name), 14.0, Act::Toggle(What::Widget(smooth_core::config::Island::Downloads)));
    }
    let last = recent(st);
    if !last.is_empty() {
        let mut low = a.cut_bottom(LABEL + WIDE_H);
        ui.text(tr("Recently played"), low.cut_top(LABEL), 12.5, 600, c.dim);
        for (n, g) in last.iter().enumerate() {
            cover(ui, rect(low.x + n as f32 * (TALL.0 + GAP), low.y, TALL.0, WIDE_H), g, &g.wide);
        }
    }
    match &st.games {
        None => ui.center(tr("Looking for your games"), a, 12.5, 400, c.dim),
        Some(all) if all.is_empty() => ui.empty(a, g::GAMEPAD, tr("No games installed"), ""),
        Some(_) => ui.out.body = Some((a, rows(st) as f32 * ROW - GAP)),
    }
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let a = ui.p.area();
    let n = columns(st);
    for (k, g) in st.games.iter().flatten().enumerate() {
        let r = rect(a.x + (k % n) as f32 * (TALL.0 + GAP), a.y + (k / n) as f32 * ROW, TALL.0, TALL.1);
        cover(ui, r, g, &g.tall);
    }
}
