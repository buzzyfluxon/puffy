use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{balanced, fit_apps, grow, hold_middle, row, Item, Placed};
use smooth_core::notch::Activity;
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
pub const SEAM: f32 = 2.0;
pub const FOOT: f32 = 6.0;
const UNEVEN: f32 = 300.0;
const WIDER: f32 = 1.25;
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let centred = st.cfg.bar.apps_in_middle;
    let mut wanted = st.cfg.bar.order.clone();
    let open = grown.map(|g| g.0);
    wanted.retain(|i| match i {
        Island::Downloads => !st.downloads.is_empty() && !st.cfg.notch.takes(Activity::Downloads) || open == Some(*i),
        Island::Steam => st.steam.is_some(),
        Island::Voice => st.voice.is_some() && !st.cfg.notch.takes(Activity::Voice),
        _ => true,
    });
    let order = &if centred { balanced(&wanted, st.cfg.bar.tray_room(), ctx.w, &|a, b| st.cfg.bar.together(a, b)) } else { wanted };
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Voice) || i.w > 0.0);
    let n = st.tasks_on(ctx.monitor).len();
    let one = |i: Island| i == Island::Apps || st.cfg.bar.together(i, Island::Apps);
    let beside = |items: &[Item<Island>]| {
        let w = |all: &[Item<Island>]| all.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum::<f32>();
        let (a, b) = (items.iter().position(|i| one(i.kind)).unwrap_or(0), items.iter().rposition(|i| one(i.kind)).map_or(0, |n| n + 1));
        (w(&items[..a]), w(&items[a..b]), w(&items[b..]))
    };
    let needs = |(before, inside, after): (f32, f32, f32)| inside + 2.0 * before.max(after);
    let kinds: Vec<_> = items.iter().map(|i| i.kind).collect();
    let grouped = smooth_core::layout::has_groups(&kinds, &|a, b| st.cfg.bar.together(a, b));
    ctx.apps = n;
    let sides = beside(&items);
    let whole = needs(sides) + bar::size(st, sh, *ctx, Island::Apps).0 > ctx.w - MARGIN * 2.0 || (sides.0 - sides.2).abs() > UNEVEN;
    let centred = centred && !(grouped && whole);
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let others = if centred { needs(beside(&items)) } else { others };
        let (least, room) = (10.0 + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let kinds: Vec<_> = items.iter().map(|i| i.kind).collect();
    let near = |i: Island| kinds.iter().position(|k| *k == i).and_then(|n| kinds.get(n + 1)).is_some_and(|next| st.cfg.bar.together(i, *next));
    for i in items.iter_mut().filter(|i| near(i.kind)) {
        i.w -= GAP - SEAM;
    }
    let corner = items.pop_if(|i| i.kind == Island::ShowDesktop && st.cfg.bar.group_of(i.kind).is_none()).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let mut placed = row(&items, ctx.w, GAP);
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, GAP);
        }
        room
    });
    if centred {
        let end = corner.map_or(ctx.w - MARGIN, |c| c.x - GAP);
        hold_middle(&mut placed, &one, ctx.w, MARGIN, end);
    }
    if let Some((i, s)) = grown {
        let mid = if centred { order.iter().position(|o| *o == Island::Apps).unwrap_or(mid) } else { mid };
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        let w = if near(p.kind) { p.w + GAP - SEAM } else { p.w };
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, w, h))
    };
    placed.into_iter().map(place).collect()
}

pub fn joined(st: &State, places: &[(Island, Rect)]) -> Vec<(usize, Rect)> {
    let of = |g: usize| {
        let all = places.iter().filter(|p| st.cfg.bar.group_of(p.0) == Some(g)).map(|p| p.1);
        all.reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        })
    };
    (0..st.cfg.bar.groups.len()).filter_map(|g| Some((g, of(g)?))).collect()
}
pub fn around(st: &State, ctx: Ctx, from: Rect, section: Rect, s: (f32, f32)) -> (Rect, Rect) {
    if from.w > s.0 * WIDER {
        let r = above(st, ctx, section, s, 10.0);
        return (r, r);
    }
    let foot = from.h + 2.0 * FOOT;
    let w = s.0.max(from.w + 2.0 * FOOT).min(ctx.w - 2.0 * FOOT);
    let h = s.1.min(ctx.h - foot - MARGIN);
    let x = (from.cx() - w / 2.0).clamp(FOOT.min(MARGIN), (ctx.w - w - FOOT.min(MARGIN)).max(0.0)).round();
    if st.cfg.bar.edge == Edge::Bottom {
        let y = from.y - FOOT - h;
        (rect(x, y, w, h + foot), rect(x, y, w, h))
    } else {
        let y = from.y - FOOT;
        (rect(x, y, w, h + foot), rect(x, y + foot, w, h))
    }
}
pub fn make_room(st: &State, ctx: Ctx, places: &mut Vec<(Island, Rect)>, group: usize, glass: Rect) {
    let ours = |i: Island| st.cfg.bar.group_of(i) == Some(group);
    let Some(first) = places.iter().position(|p| ours(p.0)) else { return };
    let last = places.iter().rposition(|p| ours(p.0)).unwrap_or(first);
    let mut edge = glass.x;
    for n in (0..first).rev() {
        let gap = if n + 1 < first && st.cfg.bar.together(places[n].0, places[n + 1].0) { SEAM } else { GAP };
        places[n].1.x = places[n].1.x.min(edge - gap - places[n].1.w);
        edge = places[n].1.x;
    }
    let mut edge = glass.right();
    for n in last + 1..places.len() {
        let gap = if n > last + 1 && st.cfg.bar.together(places[n].0, places[n - 1].0) { SEAM } else { GAP };
        places[n].1.x = places[n].1.x.max(edge + gap);
        edge = places[n].1.right();
    }
    places.retain(|(i, r)| ours(*i) || r.x >= MARGIN - 0.5 && r.right() <= ctx.w - MARGIN + 0.5);
}

pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = MARGIN + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn downloads_only_take_room_while_there_are_some() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let without = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.put(Island::Downloads);
        assert_eq!(islands(&st, &sh, &mut ctx, None), without);
        let opened = islands(&st, &sh, &mut ctx, Some((Island::Downloads, (300.0, 100.0))));
        assert!(opened.iter().any(|(i, _)| *i == Island::Downloads), "its panel stays when the last one is done");
        st.downloads = vec![smooth_platform::downloads::Download {
            key: "steam:1".into(),
            name: "A Game".into(),
            source: smooth_core::config::DownloadSource::Steam,
            from: "Steam",
            done: 1,
            total: Some(100),
            speed: 1.0,
            state: smooth_platform::downloads::State::Running,
            picture: None,
            can_pause: false,
            disk: false,
            history: vec![],
        }];
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|(i, r)| *i == Island::Downloads && r.w > 100.0));
    }

    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn sections_share_one_glass_and_their_panel_stands_on_it() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            let apart = islands(&st, &sh, &mut ctx, None);
            assert_eq!(joined(&st, &apart), []);
            st.cfg.bar.combine = true;
            st.cfg.bar.gather();
            let mut row = islands(&st, &sh, &mut ctx, None);
            assert_eq!(row.len(), apart.len(), "nobody is lost");
            let of = |row: &[(Island, Rect)], i: Island| row.iter().find(|p| p.0 == i).unwrap().1;
            let [disk, memory, cpu] = [Island::Disk, Island::Memory, Island::Cpu].map(|i| of(&row, i));
            assert_eq!((memory.x - disk.right(), cpu.x - memory.right()), (SEAM, SEAM));
            assert_eq!(of(&apart, Island::Memory).w, memory.w, "none of them is cut");
            let [(0, glass)] = joined(&st, &row)[..] else { panic!("one group") };
            assert_eq!((glass.x, glass.right()), (disk.x, cpu.right()));
            for size in [(360.0, 500.0), (900.0, 400.0), (320.0, 5000.0)] {
                let (all, page) = around(&st, ctx, glass, memory, size);
                assert!(all.y >= 0.0 && all.bottom() <= ctx.h && all.x >= 0.0 && page.w >= size.0.min(ctx.w), "{all:?}");
                assert!(all.contains(glass.x, glass.y) && all.contains(glass.right() - 1.0, glass.bottom() - 1.0), "they are its foot");
                assert!(page.bottom() <= glass.y || page.y >= glass.bottom(), "and nothing covers them");
                make_room(&st, ctx, &mut row, 0, all);
                for (i, r) in &row {
                    let beside = r.right() + GAP <= all.x + 0.1 || r.x >= all.right() + GAP - 0.1;
                    assert!(st.cfg.bar.group_of(*i).is_some() || beside && r.x >= 0.0 && r.right() <= ctx.w, "{i:?} {r:?}");
                }
            }
        }
    }
    #[test]
    fn a_long_group_leaves_everything_its_size_and_place() {
        use Island::*;
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.steam = Some(smooth_platform::steam::Steam { exe: String::new(), online: true });
        st.cfg.bar.order = vec![Cpu, TaskManager, Find, Pill, Status, Ai, Steam, ShowDesktop, Apps];
        st.cfg.bar.combine = true;
        let middle = |v: &[(Island, Rect)]| (v[0].1.x + v[v.len() - 1].1.right()) / 2.0;
        for out in [&[][..], &[Apps], &[Apps, Cpu]] {
            st.cfg.bar.groups = vec![st.cfg.bar.order.iter().copied().filter(|i| !out.contains(i)).collect()];
            st.cfg.bar.gather();
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!((v.len(), ctx.apps), (9, st.tasks_on(0).len()), "nothing and no app is left out");
            let mid = middle(&v);
            assert!((mid - 960.0).abs() < 2.0, "without {out:?} its middle is at {mid}");
            let of = |i: Island| v.iter().find(|p| p.0 == i).unwrap().1;
            let glass = joined(&st, &v)[0].1;
            let (all, page) = around(&st, ctx, glass, of(Steam), (380.0, 400.0));
            assert_eq!((all, all.w, all.h), (page, 380.0, 400.0));
            assert!((all.cx() - of(Steam).cx()).abs() < 1.0 && all.bottom() < glass.y);
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_apps_stay_in_the_middle_whatever_grows_beside_them() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Island::Disk, Island::Network, Island::Memory, Island::Apps, Island::Tray, Island::Status, Island::Pill];
        let middle = |v: &[(Island, Rect)]| v.iter().find(|i| i.0 == Island::Apps).unwrap().1.cx();
        assert!((middle(&islands(&st, &sh, &mut ctx, None)) - 960.0).abs() <= 1.0);
        let ends = |v: &[(Island, Rect)]| (v[0].1.x, v[v.len() - 1].1.right());
        let before = ends(&islands(&st, &sh, &mut ctx, None));
        for i in 0..6 {
            st.cfg.bar.toggle_tray_pin(&format!("app:{i}"));
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = format!("app:{i}");
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.tray.push(icon);
        }
        let v = islands(&st, &sh, &mut ctx, None);
        assert!((middle(&v) - 960.0).abs() <= 1.0, "icons in the background do not push them away");
        assert_eq!(ends(&v).0, before.0, "nor the left side");
        assert!(ends(&v).1 > before.1);
        let v = islands(&st, &sh, &mut ctx, Some((Island::Status, (384.0, 500.0))));
        assert!((middle(&v) - 960.0).abs() <= 1.0, "nor does a panel that has room");
        st.cfg.bar.apps_in_middle = false;
        assert!(middle(&islands(&st, &sh, &mut ctx, None)) < 950.0, "as it was before");
    }
    #[test]
    fn start_can_open_at_the_left_in_the_middle_and_at_the_right() {
        let (ctx, st) = screen(1920.0, 1080.0);
        let at = |x: f32| popover(&st, ctx, rect(x, 0.0, 0.0, 0.0), (640.0, 615.0));
        assert_eq!(at(0.0).x, MARGIN);
        assert_eq!(at(ctx.w / 2.0).cx(), ctx.w / 2.0);
        assert_eq!(at(ctx.w).right(), ctx.w - MARGIN);
    }
    #[test]
    fn nothing_is_left_out_once_the_bar_may_shrink() {
        let sh = shared();
        for w in [1920.0, 1707.0, 1536.0] {
            let (_, mut st) = screen(w, 864.0);
            for n in 0..6 {
                let mut icon = smooth_platform::tray::Icon::default();
                icon.pin_key = format!("app:chat:{n}");
                icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
                st.cfg.bar.toggle_tray_pin(&icon.pin_key);
                st.tray.push(icon);
            }
            st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| !matches!(i, Island::Downloads | Island::Steam)).collect();
            st.voice = Some(smooth_platform::voice::Call { name: "Discord", exe: String::new(), muted: false, talking: false, level: 0, volume: None, since: std::time::Instant::now() });
            let fit = smooth_core::layout::bar_fit(&st.cfg.bar.order, 6, true, w, &|_, _| false);
            assert!(fit < 1.0);
            let wide = w / fit;
            let placed = islands(&st, &sh, &mut screen(wide, 864.0).0, None);
            assert_eq!(placed.len(), st.cfg.bar.order.len(), "on a screen of {w}");
            for pair in placed.windows(2) {
                assert!(pair[0].1.right() < pair[1].1.x, "{:?} over {:?}", pair[0].0, pair[1].0);
            }
            assert!(placed[0].1.x >= 0.0 && placed[placed.len() - 1].1.right() <= wide);
        }
    }
    #[test]
    fn the_apps_are_in_the_middle_however_full_the_bar_is() {
        use Island::*;
        let sh = shared();
        let orders = [
            vec![Memory, Cpu, Disk, Network, Github, ScreenTime, Wallpaper, Pill, Apps, Status, Ai],
            vec![Apps, Memory, Cpu, Disk, Network, Github, ScreenTime, Pill, Status, ShowDesktop],
            vec![Memory, Cpu, Disk, Network, Github, ScreenTime, Pill, Status, Apps],
            Island::ALL.to_vec(),
            smooth_core::config::Bar::default().order,
        ];
        for order in orders {
            for w in [1366.0, 1536.0, 1920.0, 2182.0, 2560.0] {
                let (mut ctx, mut st) = screen(w, 864.0);
                st.cfg.bar.order = order.clone();
                let placed = islands(&st, &sh, &mut ctx, None);
                let apps = placed.iter().find(|p| p.0 == Apps).unwrap().1;
                assert!((apps.cx() - w / 2.0).abs() <= 1.0, "{order:?} on {w}: {}", apps.cx());
                for pair in placed.windows(2) {
                    assert!(pair[0].1.right() < pair[1].1.x, "{:?} over {:?} on {w}", pair[0].0, pair[1].0);
                }
                assert!(placed[0].1.x >= 0.0 && placed[placed.len() - 1].1.right() <= w);
            }
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        st.cfg.bar.order.retain(|i| !matches!(i, Island::ShowDesktop | Island::Find));
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        st.cfg.bar.apps_in_middle = false;
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
            st.cfg.bar.apps_in_middle = true;
            let v = islands(&st, &sh, &mut ctx, None);
            assert!(v[0].1.x >= MARGIN && v[v.len() - 1].1.right() <= w - MARGIN + 0.5, "on the screen with the apps in the middle too");
            st.cfg.bar.apps_in_middle = false;
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
