// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


pub mod filter;

#[cfg(windows)]
mod imp;
#[cfg(windows)]
mod keeper;
#[cfg(windows)]
mod win;

use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const HELPER: &str = "UtilityWidgetKeys";
pub const KEEPER: &str = "UtilityWidgetKeysStart";
pub const SWITCH: &str = "--widget-keys";

pub fn start(program: PathBuf, data: PathBuf) {
    #[cfg(windows)]
    if core_system::elevation::is_elevated() {
        let _ = std::thread::Builder::new()
            .name("widget-keys".to_owned())
            .spawn(move || keeper::run(program, data));
    }
    #[cfg(not(windows))]
    drop((program, data));
}

pub fn help(program: PathBuf, data: PathBuf) -> i32 {
    #[cfg(windows)]
    {
        let helped = core_system::elevation::is_elevated() && imp::run(&program, &data).is_some();
        i32::from(!helped)
    }
    #[cfg(not(windows))]
    {
        drop((program, data));
        1
    }
}

const FAILURES: usize = 3;
const WHILE: Duration = Duration::from_secs(600);

#[derive(Debug, Default)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Restarts(Vec<Instant>);

#[cfg_attr(not(windows), allow(dead_code))]
impl Restarts {
    fn failed(&mut self, now: Instant) {
        self.0.push(now);
    }

    fn may_start(&mut self, now: Instant) -> bool {
        self.0.retain(|time| now.duration_since(*time) < WHILE);
        self.0.len() < FAILURES
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Limits {
    patience: u32,
    late: u32,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Limits {
    fn new(timeout: Option<u32>) -> Self {
        let timeout = timeout
            .filter(|time| *time > 0)
            .unwrap_or(300)
            .clamp(50, 1000);
        Self {
            patience: (timeout / 2).min(200),
            late: timeout / 5 * 4,
        }
    }

    fn is_late(self, waited: u32) -> bool {
        (self.late..10_000).contains(&waited)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passed {
    pub key: u8,
    pub down: bool,
    pub again: bool,
    pub injected: bool,
    pub held: filter::Held,
    pub time: u32,
    pub number: u32,
}

impl Passed {
    pub fn pack(self) -> (usize, isize) {
        let flags = [
            self.down,
            self.again,
            self.injected,
            self.held.win,
            self.held.alt,
            self.held.shift,
            self.held.ctrl,
        ];
        let flags = flags
            .into_iter()
            .enumerate()
            .fold(0, |bits, (at, on)| bits | usize::from(on) << (8 + at));
        let times = u64::from(self.number) << 32 | u64::from(self.time);
        (usize::from(self.key) | flags, times as isize)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Answer {
    pub swallow: bool,
    pub mask: bool,
}

impl Answer {
    pub fn from_bits(bits: usize) -> Option<Self> {
        (bits & 1 != 0).then_some(Self {
            swallow: bits & 2 != 0,
            mask: bits & 4 != 0,
        })
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn is_full_screen(
    window: [i32; 4],
    screen: [i32; 4],
    framed: bool,
    popup: bool,
    maximised: bool,
) -> bool {
    let covers = window[0] <= screen[0]
        && window[1] <= screen[1]
        && window[2] >= screen[2]
        && window[3] >= screen[3];
    covers && (!framed || popup && !maximised)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_as_two_numbers() {
        let tab = Passed {
            key: 0x09,
            down: true,
            again: false,
            injected: false,
            held: filter::Held {
                alt: true,
                shift: true,
                ..Default::default()
            },
            time: 0x8000_0001,
            number: 7,
        };
        assert_eq!(tab.pack(), (0x3109, 0x7_8000_0001));
        let all = Passed {
            key: 0xFE,
            down: true,
            again: true,
            injected: true,
            held: filter::Held {
                win: true,
                alt: true,
                shift: true,
                ctrl: true,
            },
            time: u32::MAX,
            number: u32::MAX,
        };
        assert_eq!(all.pack(), (0x7FFE, -1));
    }

    #[test]
    fn a_key_never_waits_longer_than_windows_does() {
        let usual = Limits::new(None);
        assert_eq!((usual.patience, usual.late), (150, 240));
        assert!(!usual.is_late(0) && !usual.is_late(239) && usual.is_late(240));
        assert!(!usual.is_late(u32::MAX - 5), "pressed in the future");
        assert_eq!(Limits::new(Some(0)), usual);
        for timeout in [1, 100, 300, 5000, u32::MAX] {
            let limits = Limits::new(Some(timeout));
            assert!(limits.patience < limits.late && limits.late < 1000);
            assert!(timeout < 50 || limits.late < timeout);
        }
    }

    #[test]
    fn a_helper_that_crashes_is_left_alone_for_a_while() {
        let mut restarts = Restarts::default();
        let start = Instant::now();
        for i in 0..FAILURES as u64 {
            assert!(restarts.may_start(start));
            restarts.failed(start + Duration::from_secs(i));
        }
        assert!(!restarts.may_start(start + Duration::from_secs(60)));
        assert!(restarts.may_start(start + WHILE + Duration::from_secs(1)));
    }

    #[test]
    fn the_answer_of_the_widgets() {
        let answer = |swallow, mask| Some(Answer { swallow, mask });
        assert_eq!(Answer::from_bits(0), None, "nobody there");
        assert_eq!(Answer::from_bits(6), None);
        assert_eq!(Answer::from_bits(1), answer(false, false));
        assert_eq!(Answer::from_bits(3), answer(true, false));
        assert_eq!(Answer::from_bits(5), answer(false, true));
    }

    #[test]
    fn games_and_videos_are_full_screen_and_maximised_windows_are_not() {
        let screen = [0, 0, 1920, 1080];
        let game = |window| is_full_screen(window, screen, false, true, false);
        assert!(game(screen) && game([-2, -2, 1922, 1082]));
        assert!(!game([0, 0, 1920, 1040]) && !game([1, 0, 1920, 1080]));
        let maximised = [-8, -8, 1928, 1088];
        assert!(!is_full_screen(maximised, screen, true, true, true));
        assert!(is_full_screen(screen, screen, true, true, false));
        assert!(!is_full_screen(screen, screen, true, false, false));
    }
}
