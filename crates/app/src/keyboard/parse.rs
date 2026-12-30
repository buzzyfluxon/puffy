// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use serde::Serialize;

pub const MOUSE_LEFT: u16 = 0xF001;
pub const MOUSE_RIGHT: u16 = 0xF002;
pub const MOUSE_MIDDLE: u16 = 0xF003;
pub const MOUSE_X1: u16 = 0xF004;
pub const MOUSE_X2: u16 = 0xF005;
pub const WHEEL_UP: u16 = 0xF006;
pub const WHEEL_DOWN: u16 = 0xF007;

pub const PAUSE: u16 = 0xE11D;

pub const CAPS_LOCK: u16 = 0x3A;
pub const NUM_LOCK: u16 = 0x45;
pub const SCROLL_LOCK: u16 = 0x46;
const LOCKS: [u16; 3] = [CAPS_LOCK, NUM_LOCK, SCROLL_LOCK];

pub const KEYS: &[u16] = &[
    0x01, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x57, 0x58, 0xE037, 0x46,
    PAUSE,
    0x29, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
    0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x2B,
    0x3A, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x1C,
    0x2A, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36,
    0x1D, 0xE05B, 0x38, 0x39, 0xE038, 0xE05C, 0xE05D, 0xE01D,
    0xE052, 0xE047, 0xE049, 0xE053, 0xE04F, 0xE051, 0xE048, 0xE04B, 0xE050, 0xE04D,
    0x45, 0xE035, 0x37, 0x4A, 0x47, 0x48, 0x49, 0x4E, 0x4B, 0x4C, 0x4D, 0x4F, 0x50, 0x51, 0xE01C,
    0x52, 0x53,
];

const HEADER: usize = 24;
const TYPE_MOUSE: u32 = 0;
const TYPE_KEYBOARD: u32 = 1;
const ALIGN: usize = 8;

const BREAK: u16 = 1;
const E0: u16 = 2;
const E1: u16 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raw {
    Key {
        make: u16,
        flags: u16,
        vkey: u16,
    },
    Mouse {
        buttons: u16,
        data: u16,
    },
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_ne_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_ne_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

pub fn read_block(block: &[u8]) -> Option<Raw> {
    match u32_at(block, 0)? {
        TYPE_KEYBOARD => Some(Raw::Key {
            make: u16_at(block, HEADER)?,
            flags: u16_at(block, HEADER + 2)?,
            vkey: u16_at(block, HEADER + 6)?,
        }),
        TYPE_MOUSE => Some(Raw::Mouse {
            buttons: u16_at(block, HEADER + 4)?,
            data: u16_at(block, HEADER + 6)?,
        }),
        _ => None,
    }
}

pub fn for_each_block(buffer: &[u8], count: usize, mut each: impl FnMut(Raw)) {
    let mut at = 0;
    for _ in 0..count {
        let Some(rest) = buffer.get(at..) else {
            return;
        };
        let Some(size) = u32_at(rest, 4).map(|size| size as usize) else {
            return;
        };
        if size < HEADER || size > rest.len() {
            return;
        }
        if let Some(raw) = read_block(&rest[..size]) {
            each(raw);
        }
        at += size.next_multiple_of(ALIGN);
    }
}

pub fn key_code(make: u16, flags: u16) -> Option<u16> {
    if make == 0 || make >= 0x80 {
        return None;
    }
    if flags & E1 != 0 {
        return (make == 0x1D).then_some(PAUSE);
    }
    if flags & E0 == 0 {
        return Some(if make == 0x54 { 0xE037 } else { make });
    }
    match make {
        0x2A | 0x36 => None,
        0x46 => Some(PAUSE),
        _ => Some(0xE000 | make),
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Input {
    pub down: Vec<u16>,
    pub tapped: Vec<u16>,
    pub on: Vec<u16>,
}

#[derive(Debug, Default)]
struct Lock {
    code: u16,
    on: bool,
    read: Option<bool>,
    proven: bool,
}

#[derive(Debug, Default)]
pub struct Tracker {
    shown: Vec<u16>,
    down: Vec<u16>,
    tapped: Vec<u16>,
    changed: bool,
    pause: bool,
    locks: Vec<Lock>,
}

impl Tracker {
    pub fn new(mut shown: Vec<u16>) -> Self {
        shown.sort_unstable();
        shown.dedup();
        let locks = LOCKS
            .iter()
            .filter(|code| shown.binary_search(code).is_ok())
            .map(|code| Lock {
                code: *code,
                ..Lock::default()
            })
            .collect();
        Self {
            shown,
            locks,
            ..Self::default()
        }
    }

    pub fn holding(&self) -> bool {
        !self.down.is_empty()
    }

    pub fn locks(&self) -> impl Iterator<Item = u16> {
        self.locks.iter().map(|lock| lock.code)
    }

    pub fn read_lock(&mut self, code: u16, on: bool) {
        let Some(lock) = self.locks.iter_mut().find(|lock| lock.code == code) else {
            return;
        };
        let moved = lock.read.is_some_and(|before| before != on);
        lock.proven |= moved;
        if lock.proven || lock.read.is_none() {
            self.changed |= lock.on != on;
            lock.on = on;
        }
        lock.read = Some(on);
    }

    fn set(&mut self, code: u16, down: bool) {
        if self.shown.binary_search(&code).is_err() {
            return;
        }
        let held = self.down.iter().position(|held| *held == code);
        match (held, down) {
            (None, true) => {
                self.down.push(code);
                if !self.tapped.contains(&code) {
                    self.tapped.push(code);
                }
                self.changed = true;
                if let Some(lock) = self.locks.iter_mut().find(|lock| lock.code == code) {
                    lock.on = !lock.on;
                }
            }
            (Some(at), false) => {
                self.down.swap_remove(at);
                self.changed = true;
            }
            _ => {}
        }
    }

    pub fn apply(&mut self, raw: Raw) {
        match raw {
            Raw::Key { make, flags, vkey } => {
                if std::mem::take(&mut self.pause) && make == 0x45 {
                    return;
                }
                if vkey == 0xFF && make == 0x45 {
                    return;
                }
                let Some(code) = key_code(make, flags) else {
                    return;
                };
                let up = flags & BREAK != 0;
                self.pause = code == PAUSE && flags & E1 != 0;
                self.set(code, !up);
            }
            Raw::Mouse { buttons, data } => {
                if buttons == 0 {
                    return;
                }
                const BUTTONS: [u16; 5] =
                    [MOUSE_LEFT, MOUSE_RIGHT, MOUSE_MIDDLE, MOUSE_X1, MOUSE_X2];
                for (n, code) in BUTTONS.into_iter().enumerate() {
                    if buttons & (1 << (2 * n)) != 0 {
                        self.set(code, true);
                    }
                    if buttons & (2 << (2 * n)) != 0 {
                        self.set(code, false);
                    }
                }
                if buttons & 0x0800 != 0 && data != 0 {
                    let code = if (data as i16) > 0 {
                        WHEEL_UP
                    } else {
                        WHEEL_DOWN
                    };
                    if self.shown.binary_search(&code).is_ok() && !self.tapped.contains(&code) {
                        self.tapped.push(code);
                        self.changed = true;
                    }
                }
            }
        }
    }

    pub fn release_lost(&mut self, is_down: impl Fn(u16) -> bool) {
        let before = self.down.len();
        self.down.retain(|code| is_down(*code));
        self.changed |= self.down.len() != before;
    }

    pub fn take(&mut self) -> Option<Input> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        Some(Input {
            down: self.down.clone(),
            tapped: std::mem::take(&mut self.tapped),
            on: self
                .locks
                .iter()
                .filter(|lock| lock.on)
                .map(|lock| lock.code)
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(make: u16, flags: u16) -> Raw {
        Raw::Key {
            make,
            flags,
            vkey: 0x41,
        }
    }

    fn mouse(buttons: u16, data: u16) -> Raw {
        Raw::Mouse { buttons, data }
    }

    fn block(kind: u32, data: &[u16], data_len: usize) -> Vec<u8> {
        let size = HEADER + data_len;
        let mut bytes = vec![0u8; size.next_multiple_of(ALIGN)];
        bytes[0..4].copy_from_slice(&kind.to_ne_bytes());
        bytes[4..8].copy_from_slice(&(size as u32).to_ne_bytes());
        for (at, word) in data.iter().enumerate() {
            bytes[HEADER + at * 2..HEADER + at * 2 + 2].copy_from_slice(&word.to_ne_bytes());
        }
        bytes
    }

    fn key_block(make: u16, flags: u16) -> Vec<u8> {
        block(TYPE_KEYBOARD, &[make, flags, 0, 0x41], 16)
    }
    fn mouse_block(buttons: u16, data: u16) -> Vec<u8> {
        block(TYPE_MOUSE, &[0, 0, buttons, data], 24)
    }

    #[cfg(windows)]
    #[test]
    fn the_layout_matches_windows() {
        use std::mem::{offset_of, size_of};
        use windows::Win32::UI::Input::{RAWINPUTHEADER, RAWKEYBOARD, RAWMOUSE};
        assert_eq!(size_of::<RAWINPUTHEADER>(), HEADER);
        assert_eq!(offset_of!(RAWKEYBOARD, Flags), 2);
        assert_eq!(offset_of!(RAWKEYBOARD, VKey), 6);
        assert_eq!(offset_of!(RAWMOUSE, Anonymous), 4);
        assert_eq!(size_of::<RAWKEYBOARD>(), 16);
        assert_eq!(size_of::<RAWMOUSE>(), 24);
    }

    #[test]
    fn a_buffer_of_mixed_blocks_is_walked() {
        let mut buffer = key_block(0x11, 0);
        buffer.extend(mouse_block(0x0040, 0));
        buffer.extend(block(TYPE_KEYBOARD, &[0x1E, BREAK, 0, 0x41], 17));
        buffer.extend(key_block(0x1F, 0));
        let mut seen = Vec::new();
        for_each_block(&buffer, 4, |raw| seen.push(raw));
        assert_eq!(
            seen,
            [key(0x11, 0), mouse(0x40, 0), key(0x1E, BREAK), key(0x1F, 0)]
        );
        for_each_block(&buffer[..20], 4, |_| panic!("too short"));
        for_each_block(&[0u8; 64], 9, |_| panic!("size 0"));
    }

    #[test]
    fn scan_codes_with_prefixes() {
        assert_eq!(key_code(0x1D, 0), Some(0x1D), "left Ctrl");
        assert_eq!(key_code(0x1D, E0), Some(0xE01D), "right Ctrl");
        assert_eq!(key_code(0x38, E0 | BREAK), Some(0xE038), "right Alt");
        assert_eq!(key_code(0x1C, E0), Some(0xE01C), "numpad Enter");
        assert_eq!(key_code(0x48, E0), Some(0xE048), "arrow up");
        assert_eq!(key_code(0x48, 0), Some(0x48), "numpad 8");
        assert_eq!(key_code(0x36, 0), Some(0x36), "right Shift");
        assert_eq!(key_code(0x2A, E0), None, "fake Shift");
        assert_eq!(key_code(0x21D, 0), None, "AltGr's Ctrl");
        assert_eq!(key_code(0x1D, E1), Some(PAUSE));
        assert_eq!(key_code(0xFF, 0), None, "overrun");
        for code in KEYS {
            let flags = match code >> 8 {
                0xE0 => E0,
                0xE1 => E1,
                _ => 0,
            };
            assert_eq!(key_code(code & 0xFF, flags), Some(*code));
        }
    }

    #[test]
    fn every_key_is_listed_once() {
        let mut keys = KEYS.to_vec();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), KEYS.len());
        assert_eq!(KEYS.len(), 104);
    }

    #[test]
    fn keys_that_are_not_shown_are_never_sent() {
        let mut tracker = Tracker::new(vec![0x11]);
        tracker.apply(key(0x10, 0));
        tracker.apply(key(0x1E, 0));
        tracker.apply(mouse(0x0001, 0));
        tracker.apply(mouse(0x0800, 120));
        assert_eq!(tracker.take(), None);
        assert!(!tracker.holding());
        tracker.apply(key(0x11, 0));
        let input = tracker.take().unwrap();
        assert_eq!((input.down, input.tapped), (vec![0x11], vec![0x11]));
    }

    #[test]
    fn repeats_say_nothing_and_a_quick_tap_is_kept() {
        let mut tracker = Tracker::new(vec![0x11]);
        tracker.apply(key(0x11, 0));
        assert!(tracker.take().is_some());
        tracker.apply(key(0x11, 0));
        tracker.apply(key(0x11, 0));
        assert_eq!(tracker.take(), None);
        tracker.apply(key(0x11, BREAK));
        assert_eq!(tracker.take().unwrap(), Input::default());
        tracker.apply(key(0x11, 0));
        tracker.apply(key(0x11, BREAK));
        let tap = tracker.take().unwrap();
        assert_eq!((tap.down, tap.tapped), (Vec::<u16>::new(), vec![0x11]));
    }

    #[test]
    fn mouse_buttons_and_wheel() {
        let mut tracker = Tracker::new(vec![MOUSE_X1, MOUSE_X2, WHEEL_UP, WHEEL_DOWN]);
        tracker.apply(mouse(0x0040 | 0x0100, 0));
        assert_eq!(tracker.take().unwrap().down, [MOUSE_X1, MOUSE_X2]);
        tracker.apply(mouse(0x0080 | 0x0200, 0));
        assert_eq!(tracker.take().unwrap().down, Vec::<u16>::new());
        tracker.apply(mouse(0x0800, 120));
        tracker.apply(mouse(0x0800, (-120i16) as u16));
        assert_eq!(tracker.take().unwrap().tapped, [WHEEL_UP, WHEEL_DOWN]);
        tracker.apply(mouse(0, 0));
        assert_eq!(tracker.take(), None);
    }

    #[test]
    fn pause_is_not_num_lock() {
        let mut tracker = Tracker::new(vec![PAUSE, 0x45]);
        tracker.apply(key(0x1D, E1));
        tracker.apply(Raw::Key {
            make: 0x45,
            flags: 0,
            vkey: 0xFF,
        });
        assert_eq!(tracker.take().unwrap().down, [PAUSE]);
        tracker.apply(key(0x1D, E1 | BREAK));
        tracker.apply(Raw::Key {
            make: 0x45,
            flags: BREAK,
            vkey: 0xFF,
        });
        assert_eq!(tracker.take().unwrap().down, Vec::<u16>::new());
    }

    #[test]
    fn a_lock_key_that_is_on_stays_on() {
        let mut tracker = Tracker::new(vec![CAPS_LOCK, NUM_LOCK, 0x11]);
        assert_eq!(tracker.locks().collect::<Vec<_>>(), [CAPS_LOCK, NUM_LOCK]);
        tracker.read_lock(CAPS_LOCK, true);
        tracker.read_lock(NUM_LOCK, false);
        assert_eq!(tracker.take().unwrap().on, [CAPS_LOCK]);
        tracker.apply(key(CAPS_LOCK, BREAK));
        assert_eq!(tracker.take(), None);
        tracker.read_lock(SCROLL_LOCK, true);
        assert_eq!(tracker.take(), None);
        tracker.read_lock(CAPS_LOCK, false);
        assert_eq!(tracker.take().unwrap().on, Vec::<u16>::new());
    }

    #[test]
    fn a_reading_that_never_moves_does_not_undo_a_press() {
        let mut tracker = Tracker::new(vec![CAPS_LOCK]);
        tracker.read_lock(CAPS_LOCK, false);
        tracker.apply(key(CAPS_LOCK, 0));
        assert_eq!(tracker.take().unwrap().on, [CAPS_LOCK]);
        tracker.apply(key(CAPS_LOCK, 0));
        tracker.apply(key(CAPS_LOCK, BREAK));
        tracker.read_lock(CAPS_LOCK, false);
        assert_eq!(tracker.take().unwrap().on, [CAPS_LOCK]);
        tracker.read_lock(CAPS_LOCK, true);
        tracker.apply(key(CAPS_LOCK, 0));
        tracker.read_lock(CAPS_LOCK, true);
        assert_eq!(tracker.take().unwrap().on, [CAPS_LOCK]);
    }

    #[test]
    fn keys_released_out_of_sight_are_let_go() {
        let mut tracker = Tracker::new(vec![0x11, 0x1E]);
        tracker.apply(key(0x11, 0));
        tracker.apply(key(0x1E, 0));
        tracker.take();
        tracker.release_lost(|_| true);
        assert_eq!(tracker.take(), None);
        tracker.release_lost(|code| code == 0x1E);
        assert_eq!(tracker.take().unwrap().down, [0x1E]);
    }

    #[test]
    fn a_flood_of_mouse_moves_is_cheap() {
        let buffer: Vec<u8> = (0..64).flat_map(|_| mouse_block(0, 0)).collect();
        let mut tracker = Tracker::new(vec![MOUSE_LEFT]);
        let rounds = 2_000;
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            for_each_block(std::hint::black_box(&buffer), 64, |raw| tracker.apply(raw));
        }
        let each = started.elapsed().as_nanos() as f64 / f64::from(rounds * 64);
        println!("{each:.1} ns per mouse move");
        assert_eq!(tracker.take(), None);
    }
}
