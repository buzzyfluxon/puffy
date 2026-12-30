// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use core_system::displays::{self, Display};
use serde::Serialize;

pub const ALL: &str = "all";
pub const FIRST: &str = "overlay";

pub fn valid(chosen: &[String]) -> bool {
    chosen.len() <= 32 && chosen.iter().all(|key| key == ALL || displays::is_key(key))
}

pub fn targets<'a>(chosen: &[String], displays: &'a [Display]) -> Vec<&'a Display> {
    let found: Vec<&Display> = displays
        .iter()
        .filter(|display| chosen.iter().any(|key| key == ALL || *key == display.key))
        .collect();
    if !found.is_empty() {
        return found;
    }
    displays.iter().filter(|d| d.primary).take(1).collect()
}

#[derive(Debug, Clone, Copy)]
pub struct Choice<'a> {
    pub monitors: &'a [String],
    pub follow: bool,
}

fn places<'a>(choice: Choice, displays: &'a [Display], pointer: Option<isize>) -> Vec<&'a Display> {
    let under = choice
        .follow
        .then(|| displays.iter().find(|d| Some(d.handle) == pointer))
        .flatten();
    match under {
        Some(display) => vec![display],
        None => targets(choice.monitors, displays),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    pub key: String,
    pub rect: Option<[i32; 4]>,
    pub shows: HudScreen,
}

pub fn plan(
    statistics: Option<Choice>,
    keys: Option<Choice>,
    displays: &[Display],
    pointer: Option<isize>,
) -> Vec<Screen> {
    if displays.is_empty() {
        let shows = HudScreen {
            stats: statistics.is_some(),
            keys: keys.is_some(),
            area: WHOLE,
        };
        let screen = Screen {
            key: String::new(),
            rect: None,
            shows,
        };
        return (shows.stats || shows.keys)
            .then_some(screen)
            .into_iter()
            .collect();
    }
    let on = |choice: Option<Choice>| choice.map(|c| places(c, displays, pointer));
    let (stats, keys) = (on(statistics), on(keys));
    let has =
        |found: &Option<Vec<&Display>>, key: &str| found.iter().flatten().any(|d| d.key == key);
    let mut plan: Vec<(bool, Screen)> = displays
        .iter()
        .filter_map(|d| {
            let shows = HudScreen {
                stats: has(&stats, &d.key),
                keys: has(&keys, &d.key),
                area: area(d),
            };
            (shows.stats || shows.keys).then(|| {
                let screen = Screen {
                    key: d.key.clone(),
                    rect: Some([d.x, d.y, d.width, d.height]),
                    shows,
                };
                (d.primary, screen)
            })
        })
        .collect();
    plan.sort_by_key(|(primary, _)| !primary);
    plan.into_iter().map(|(_, screen)| screen).collect()
}

pub fn assign(held: &[(String, String)], wanted: &[Screen]) -> Vec<(String, Option<usize>)> {
    let mut taken: Vec<Option<usize>> = vec![None; held.len()];
    let mut placed = vec![false; wanted.len()];
    for (at, (_, key)) in held.iter().enumerate() {
        if let Some(index) = wanted.iter().position(|screen| screen.key == *key)
            && !placed[index]
        {
            taken[at] = Some(index);
            placed[index] = true;
        }
    }
    let mut new = Vec::new();
    for (index, _) in placed.iter().enumerate().filter(|(_, placed)| !**placed) {
        if let Some(free) = taken.iter().position(Option::is_none) {
            taken[free] = Some(index);
            continue;
        }
        let used = |label: &str| {
            held.iter().any(|(l, _)| l == label) || new.iter().any(|(l, _)| l == label)
        };
        let label = std::iter::once(FIRST.to_owned())
            .chain((2..).map(|n| format!("{FIRST}-{n}")))
            .find(|label| !used(label))
            .unwrap_or_default();
        new.push((label, Some(index)));
    }
    held.iter()
        .map(|(label, _)| label.clone())
        .zip(taken)
        .chain(new)
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

pub const WHOLE: Area = Area {
    left: 0.0,
    top: 0.0,
    width: 1.0,
    height: 1.0,
};

pub fn area(display: &Display) -> Area {
    let (width, height) = (f64::from(display.width), f64::from(display.height));
    if width <= 0.0 || height <= 0.0 {
        return WHOLE;
    }
    let part = |value: i32, of: f64| (f64::from(value) / of).clamp(0.0, 1.0);
    let [left, top, free_width, free_height] = display.work;
    if free_width <= 0 || free_height <= 0 {
        return WHOLE;
    }
    Area {
        left: part(left - display.x, width),
        top: part(top - display.y, height),
        width: part(free_width, width),
        height: part(free_height, height),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct HudScreen {
    pub stats: bool,
    pub keys: bool,
    pub area: Area,
}

pub const NOTHING: HudScreen = HudScreen {
    stats: false,
    keys: false,
    area: WHOLE,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn display(number: u32, x: i32, primary: bool) -> Display {
        Display {
            key: format!("DISPLAY#M{number}"),
            device: format!(r"\\.\DISPLAY{number}"),
            number,
            name: String::new(),
            adapter: String::new(),
            primary,
            advanced_color: false,
            x,
            y: 0,
            width: 1920,
            height: 1080,
            work: [x, 0, 1920, 1032],
            dpi: 96,
            handle: 0,
        }
    }

    fn desk() -> Vec<Display> {
        vec![
            display(1, 0, true),
            display(2, 1920, false),
            display(3, -1920, false),
        ]
    }

    fn numbers(chosen: &[&str], displays: &[Display]) -> Vec<u32> {
        let chosen: Vec<String> = chosen.iter().map(|s| (*s).to_owned()).collect();
        targets(&chosen, displays)
            .iter()
            .map(|d| d.number)
            .collect()
    }

    #[test]
    fn the_main_one_unless_others_are_chosen_and_there() {
        let desk = desk();
        assert_eq!(numbers(&[], &desk), [1]);
        assert_eq!(numbers(&["DISPLAY#M2"], &desk), [2]);
        assert_eq!(numbers(&["DISPLAY#M3", "DISPLAY#M2"], &desk), [2, 3]);
        assert_eq!(numbers(&[ALL], &desk), [1, 2, 3]);
        assert_eq!(numbers(&["DISPLAY#GONE"], &desk), [1]);
        assert_eq!(numbers(&["DISPLAY#GONE", "DISPLAY#M2"], &desk), [2]);
        assert!(numbers(&[], &[]).is_empty());
    }

    const MAIN: Option<Choice> = Some(Choice {
        monitors: &[],
        follow: false,
    });

    fn summary(plan: &[Screen]) -> Vec<(&str, bool, bool)> {
        plan.iter()
            .map(|s| (s.key.as_str(), s.shows.stats, s.shows.keys))
            .collect()
    }

    #[test]
    fn statistics_and_keys_each_have_their_own_choice() {
        let desk = desk();
        let second = ["DISPLAY#M2".to_owned()];
        let second = Some(Choice {
            monitors: &second,
            follow: false,
        });
        assert!(plan(None, None, &desk, None).is_empty());
        assert_eq!(
            summary(&plan(MAIN, MAIN, &desk, None)),
            [("DISPLAY#M1", true, true)]
        );
        assert_eq!(
            summary(&plan(second, MAIN, &desk, None)),
            [("DISPLAY#M1", false, true), ("DISPLAY#M2", true, false)]
        );
        assert_eq!(
            plan(second, None, &desk, None)[0].rect,
            Some([1920, 0, 1920, 1080])
        );
        assert_eq!(plan(None, MAIN, &[], None)[0].rect, None);
        assert!(plan(None, None, &[], None).is_empty());
    }

    #[test]
    fn following_the_pointer_wins_over_the_choice() {
        let mut desk = desk();
        for (at, d) in desk.iter_mut().enumerate() {
            d.handle = 10 + at as isize;
        }
        let all = [ALL.to_owned()];
        let follow = Some(Choice {
            monitors: &all,
            follow: true,
        });
        assert_eq!(
            summary(&plan(follow, None, &desk, Some(12))),
            [("DISPLAY#M3", true, false)]
        );
        assert_eq!(plan(follow, None, &desk, None).len(), 3);
        assert_eq!(plan(follow, None, &desk, Some(99)).len(), 3);
    }

    #[test]
    fn a_window_moves_rather_than_opening_another() {
        let desk = desk();
        let second = ["DISPLAY#M2".to_owned()];
        let second = Some(Choice {
            monitors: &second,
            follow: false,
        });
        let held = |list: &[(&str, &str)]| {
            list.iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect::<Vec<_>>()
        };
        let labels = |held: &[(String, String)], wanted: &[Screen]| assign(held, wanted);
        let window = |label: &str, at: Option<usize>| (label.to_owned(), at);
        let there = plan(second, None, &desk, None);
        assert_eq!(labels(&[], &there), [window("overlay", Some(0))]);
        assert_eq!(
            labels(&held(&[("overlay", "DISPLAY#M1")]), &there),
            [window("overlay", Some(0))]
        );
        let both = plan(MAIN, second, &desk, None);
        assert_eq!(
            labels(&held(&[("overlay", "DISPLAY#M2")]), &both),
            [window("overlay", Some(1)), window("overlay-2", Some(0))]
        );
        assert_eq!(
            labels(
                &held(&[("overlay", "DISPLAY#M1"), ("overlay-2", "DISPLAY#M2")]),
                &there
            ),
            [window("overlay", None), window("overlay-2", Some(0))]
        );
    }

    #[test]
    fn the_keys_stay_out_of_the_taskbar() {
        let mut left = display(3, -1920, false);
        left.work = [-1860, 40, 1860, 1040];
        let area = area(&left);
        assert!((area.left - 60.0 / 1920.0).abs() < 1e-9);
        assert!((area.top - 40.0 / 1080.0).abs() < 1e-9);
        assert!((area.height - 1040.0 / 1080.0).abs() < 1e-9);
        left.work = [0, 0, 0, 0];
        assert_eq!(super::area(&left), WHOLE);
    }
}
