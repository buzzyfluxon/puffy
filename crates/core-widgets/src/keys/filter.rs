// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


pub const TAB: u8 = 0x09;
pub const LEFT_WIN: u8 = 0x5B;
pub const RIGHT_WIN: u8 = 0x5C;
const V: u8 = 0x56;
const VOLUME: std::ops::RangeInclusive<u8> = 0xAD..=0xAF;

const WIN_TIME: u32 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wants {
    pub win: bool,
    pub alt_tab: bool,
    pub volume: bool,
    pub clips: bool,
    pub switching: bool,
}

impl Wants {
    pub fn from_bits(bits: isize) -> Self {
        let on = |bit: isize| bits & bit != 0;
        Self {
            win: on(1),
            alt_tab: on(2),
            volume: on(4),
            clips: on(8),
            switching: on(16),
        }
    }

    pub fn any(self) -> bool {
        self.win || self.alt_tab || self.volume || self.clips
    }

    #[must_use]
    pub fn in_full_screen(self) -> Self {
        Self {
            alt_tab: self.alt_tab,
            switching: self.switching && self.alt_tab,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    pub win: bool,
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandOver {
    pub again: bool,
}

#[derive(Debug)]
pub struct Filter {
    win: Option<u32>,
    switched: bool,
    windows_has: bool,
    given: [bool; 256],
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            win: None,
            switched: false,
            windows_has: false,
            given: [false; 256],
        }
    }
}

impl Filter {
    pub fn look(
        &mut self,
        key: u8,
        down: bool,
        held: Held,
        wants: Wants,
        time: u32,
    ) -> Option<HandOver> {
        let hand_over = if down {
            self.pressed(key, held, wants, time)
        } else {
            self.released(key, wants)
        };
        let before = std::mem::replace(&mut self.given[usize::from(key)], down && hand_over);
        hand_over.then_some(HandOver {
            again: down && before,
        })
    }

    pub fn lost(&mut self, key: u8, down: bool) {
        if key == TAB && down {
            (self.switched, self.windows_has) = (false, true);
        }
    }

    pub fn belongs_to_switcher(&self, key: u8, wants: Wants) -> bool {
        self.switched && wants.switching && !is_alt(key)
    }

    fn pressed(&mut self, key: u8, held: Held, wants: Wants, time: u32) -> bool {
        if is_win(key) {
            let wanted = wants.win || wants.clips;
            self.win = wanted.then_some(time);
            return wanted;
        }
        if self.holds_win(held, time) {
            return wants.win || key == V && wants.clips;
        }
        if is_modifier(key) {
            return false;
        }
        self.windows_has &= held.alt;
        if key == TAB && held.alt && wants.alt_tab && !self.windows_has {
            self.switched = true;
            return true;
        }
        self.switched &= held.alt;
        self.switched && wants.switching || wants.volume && VOLUME.contains(&key)
    }

    fn released(&mut self, key: u8, wants: Wants) -> bool {
        let given = self.given[usize::from(key)];
        if is_win(key) {
            self.win = None;
        }
        if is_alt(key) {
            self.windows_has = false;
            return std::mem::take(&mut self.switched) || wants.switching || given;
        }
        given
    }

    fn holds_win(&mut self, held: Held, time: u32) -> bool {
        self.win = self
            .win
            .filter(|since| held.win && time.wrapping_sub(*since) < WIN_TIME);
        self.win.is_some()
    }
}

fn is_win(key: u8) -> bool {
    matches!(key, LEFT_WIN | RIGHT_WIN)
}

pub fn is_alt(key: u8) -> bool {
    matches!(key, 0x12 | 0xA4 | 0xA5)
}

fn is_modifier(key: u8) -> bool {
    matches!(key, 0x10..=0x12 | 0xA0..=0xA5) || is_win(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: u8 = 0xA0;
    const CTRL: u8 = 0xA2;
    const ALT: u8 = 0xA4;
    const ALT_GR: u8 = 0xA5;
    const ALL: Wants = Wants {
        win: true,
        alt_tab: true,
        volume: true,
        clips: true,
        switching: false,
    };
    const OPEN: Wants = Wants {
        switching: true,
        ..ALL
    };

    #[derive(Default)]
    struct Keyboard {
        filter: Filter,
        held: Held,
        time: u32,
    }

    impl Keyboard {
        fn event(&mut self, key: u8, down: bool, wants: Wants) -> Option<HandOver> {
            self.time += 20;
            let answer = self.filter.look(key, down, self.held, wants, self.time);
            match key {
                LEFT_WIN | RIGHT_WIN => self.held.win = down,
                ALT | ALT_GR => self.held.alt = down,
                SHIFT => self.held.shift = down,
                CTRL => self.held.ctrl = down,
                _ => {}
            }
            answer
        }

        fn play(&mut self, wants: Wants, events: &[(u8, bool)]) -> Vec<bool> {
            events
                .iter()
                .map(|(key, down)| self.event(*key, *down, wants).is_some())
                .collect()
        }

        fn tap(&mut self, key: u8, wants: Wants) -> [bool; 2] {
            [true, false].map(|down| self.event(key, down, wants).is_some())
        }
    }

    #[test]
    fn nothing_that_is_typed_is_handed_over() {
        for wants in [ALL, OPEN, Wants::default()] {
            let mut keyboard = Keyboard::default();
            for key in 0..=255u8 {
                if is_modifier(key) || VOLUME.contains(&key) {
                    continue;
                }
                assert_eq!(keyboard.tap(key, wants), [false; 2], "{key:#x}");
                for with in [SHIFT, CTRL] {
                    let events = [(with, true), (key, true), (key, false), (with, false)];
                    let handed = keyboard.play(wants, &events);
                    assert_eq!(handed, [false; 4], "{with:#x} {key:#x}");
                }
            }
        }
    }

    #[test]
    fn keys_with_alt_and_alt_gr_stay_with_the_program() {
        for alt in [ALT, ALT_GR] {
            let mut keyboard = Keyboard::default();
            for key in (0x20..=0x90u8).filter(|key| !is_win(*key)) {
                let events = [(alt, true), (key, true), (key, false), (alt, false)];
                assert_eq!(keyboard.play(ALL, &events), [false; 4], "{key:#x}");
            }
        }
    }

    #[test]
    fn alt_tab_goes_over_from_tab_to_the_release_of_alt() {
        let mut keyboard = Keyboard::default();
        assert_eq!(
            keyboard.play(ALL, &[(ALT, true), (TAB, true)]),
            [false, true]
        );
        let events = [
            (TAB, false),
            (SHIFT, true),
            (TAB, true),
            (TAB, false),
            (SHIFT, false),
            (0x27, true),
            (0x27, false),
            (0x46, true),
            (0x46, false),
            (ALT, false),
        ];
        assert_eq!(
            keyboard.play(OPEN, &events),
            [true, false, true, true, false, true, true, true, true, true]
        );
        for wants in [ALL, OPEN] {
            assert_eq!(keyboard.tap(0x46, wants), [false; 2]);
        }
    }

    #[test]
    fn keys_go_to_the_switcher_only_while_it_is_open() {
        let mut keyboard = Keyboard::default();
        keyboard.play(ALL, &[(ALT, true), (TAB, true), (TAB, false)]);
        assert_eq!(keyboard.tap(0x1B, OPEN), [true; 2]);
        assert_eq!(keyboard.tap(0x46, ALL), [false; 2]);
        let mut keyboard = Keyboard::default();
        let events = [(ALT, true), (0x46, true), (0x46, false)];
        assert_eq!(keyboard.play(OPEN, &events), [false; 3]);
        assert_eq!(keyboard.play(OPEN, &[(ALT, false)]), [true]);
        assert_eq!(keyboard.play(ALL, &[(ALT, true), (ALT, false)]), [false; 2]);
    }

    #[test]
    fn a_release_of_alt_that_was_not_seen_ends_it_too() {
        let mut keyboard = Keyboard::default();
        keyboard.play(ALL, &[(ALT, true), (TAB, true), (TAB, false)]);
        keyboard.held.alt = false;
        assert_eq!(keyboard.tap(0x46, OPEN), [false; 2]);
        keyboard.held.alt = true;
        assert_eq!(keyboard.tap(0x46, OPEN), [false; 2]);
    }

    #[test]
    fn the_windows_key_and_what_is_pressed_with_it() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.tap(LEFT_WIN, ALL), [true; 2]);
        for key in [V, 0x31, 0x45, SHIFT, CTRL] {
            let events = [
                (LEFT_WIN, true),
                (key, true),
                (key, false),
                (LEFT_WIN, false),
            ];
            assert_eq!(keyboard.play(ALL, &events), [true; 4], "{key:#x}");
            assert_eq!(keyboard.tap(key, ALL), [false; 2], "{key:#x} alone");
        }
        let events = [
            (CTRL, true),
            (LEFT_WIN, true),
            (V, true),
            (V, false),
            (LEFT_WIN, false),
            (CTRL, false),
        ];
        assert_eq!(
            keyboard.play(ALL, &events),
            [false, true, true, true, true, false]
        );
    }

    #[test]
    fn a_release_follows_its_press() {
        let mut keyboard = Keyboard::default();
        let events = [
            (LEFT_WIN, true),
            (V, true),
            (LEFT_WIN, false),
            (V, false),
            (V, false),
        ];
        assert_eq!(keyboard.play(ALL, &events), [true, true, true, true, false]);
        let events = [
            (LEFT_WIN, true),
            (V, true),
            (LEFT_WIN, false),
            (V, true),
            (V, false),
        ];
        assert_eq!(
            keyboard.play(ALL, &events),
            [true, true, true, false, false]
        );
    }

    #[test]
    fn says_which_presses_are_repeats() {
        let mut keyboard = Keyboard::default();
        let mut press = |key| keyboard.event(key, true, ALL).map(|key| key.again);
        assert_eq!(press(LEFT_WIN), Some(false));
        assert_eq!((press(V), press(V)), (Some(false), Some(true)));
        keyboard.event(V, false, ALL);
        let again = keyboard.event(V, true, ALL).map(|key| key.again);
        assert_eq!(again, Some(false));
    }

    #[test]
    fn a_release_of_win_that_was_not_seen_gives_nothing_away() {
        let locked = || {
            let mut keyboard = Keyboard::default();
            keyboard.play(ALL, &[(LEFT_WIN, true), (0x4C, true)]);
            keyboard
        };
        let mut keyboard = locked();
        keyboard.held.win = false;
        assert_eq!(keyboard.tap(0x50, ALL), [false; 2]);
        keyboard.held.win = true;
        assert_eq!(keyboard.tap(0x50, ALL), [false; 2], "once is enough");
        let mut keyboard = locked();
        keyboard.time += WIN_TIME;
        assert_eq!(keyboard.tap(0x50, ALL), [false; 2]);
        let mut keyboard = locked();
        let handed = (0..1000).filter(|_| keyboard.tap(0x50, ALL)[0]).count();
        assert!(handed < 130, "{handed} in 5 seconds, then no more");
        assert_eq!(keyboard.tap(0x50, ALL), [false; 2]);
        let mut keyboard = Keyboard::default();
        keyboard.held.win = true;
        assert_eq!(keyboard.tap(0x50, ALL), [false; 2]);
    }

    #[test]
    fn only_what_is_switched_on() {
        let clips = Wants {
            clips: true,
            ..Wants::default()
        };
        let mut keyboard = Keyboard::default();
        let events = [
            (LEFT_WIN, true),
            (0x45, true),
            (0x45, false),
            (SHIFT, true),
            (SHIFT, false),
            (V, true),
            (V, false),
            (LEFT_WIN, false),
        ];
        assert_eq!(
            keyboard.play(clips, &events),
            [true, false, false, false, false, true, true, true]
        );
        let off = Wants::default();
        assert_eq!(keyboard.play(off, &events), [false; 8]);
        let events = [(ALT, true), (TAB, true), (TAB, false), (ALT, false)];
        assert_eq!(keyboard.play(off, &events), [false; 4]);
        for key in VOLUME {
            assert_eq!(keyboard.tap(key, ALL), [true; 2]);
            assert_eq!(keyboard.tap(key, off), [false; 2]);
        }
    }

    #[test]
    fn a_game_in_full_screen_keeps_all_but_the_switcher() {
        let wants = ALL.in_full_screen();
        assert!(wants.any());
        let keys = [
            (LEFT_WIN, true),
            (LEFT_WIN, false),
            (0xAF, true),
            (0xAF, false),
        ];
        assert_eq!(Keyboard::default().play(wants, &keys), [false; 4]);
        let mut board = Keyboard::default();
        assert_eq!(
            board.play(wants, &[(ALT, true), (TAB, true)]),
            [false, true]
        );
        let none = Wants {
            alt_tab: false,
            ..OPEN
        };
        assert!(!none.in_full_screen().any());
    }

    #[test]
    fn a_tab_that_windows_got_is_followed_by_the_next_ones() {
        let mut keyboard = Keyboard::default();
        keyboard.play(ALL, &[(ALT, true), (TAB, true)]);
        assert!(!keyboard.filter.belongs_to_switcher(TAB, ALL));
        keyboard.filter.lost(TAB, true);
        assert!(!keyboard.filter.belongs_to_switcher(TAB, OPEN));
        keyboard.event(TAB, false, ALL);
        assert_eq!(keyboard.tap(TAB, ALL), [false; 2]);
        assert_eq!(keyboard.play(ALL, &[(ALT, false)]), [false]);
        let events = [(ALT, true), (TAB, true), (TAB, false), (ALT, false)];
        assert_eq!(keyboard.play(ALL, &events), [false, true, true, true]);
        keyboard.play(ALL, &[(ALT, true), (TAB, true)]);
        keyboard.filter.lost(TAB, true);
        keyboard.held.alt = false;
        keyboard.tap(0x41, ALL);
        assert_eq!(keyboard.play(ALL, &events), [false, true, true, true]);
    }

    #[test]
    fn keys_of_the_open_switcher_are_known() {
        let mut keyboard = Keyboard::default();
        keyboard.play(ALL, &[(ALT, true), (TAB, true), (TAB, false)]);
        assert!(keyboard.filter.belongs_to_switcher(TAB, OPEN));
        assert!(!keyboard.filter.belongs_to_switcher(TAB, ALL), "not yet");
        assert!(!keyboard.filter.belongs_to_switcher(ALT, OPEN));
    }

    #[test]
    fn a_long_random_play_never_gives_typing_away() {
        let keys = [
            0x41, 0x50, 0x31, V, TAB, 0x1B, 0x0D, SHIFT, CTRL, ALT, ALT_GR, LEFT_WIN,
        ];
        let mut keyboard = Keyboard::default();
        let (mut seed, mut down) = (7u32, [false; 256]);
        for _ in 0..200_000 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let key = keys[(seed >> 16) as usize % keys.len()];
            let wants = if seed >> 30 == 0 { OPEN } else { ALL };
            let pressed = !down[usize::from(key)];
            let held = keyboard.held;
            let handed = keyboard.event(key, pressed, wants).is_some();
            down[usize::from(key)] = pressed;
            keyboard.held.alt = down[usize::from(ALT)] || down[usize::from(ALT_GR)];
            if handed && pressed && !is_win(key) {
                assert!(held.win || held.alt, "{key:#x} was typed");
            }
        }
    }

    #[test]
    fn reads_what_the_widgets_say() {
        assert_eq!(Wants::from_bits(0), Wants::default());
        assert_eq!(Wants::from_bits(15), ALL);
        assert_eq!(Wants::from_bits(31), OPEN);
        assert!(!Wants::from_bits(16).any());
        let alt_tab = Wants {
            alt_tab: true,
            ..Wants::default()
        };
        assert_eq!(Wants::from_bits(2), alt_tab);
    }
}
