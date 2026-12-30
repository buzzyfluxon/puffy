// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::sync::{Arc, Mutex};

use super::*;
use crate::grade::identity;

const FIRST: &str = "DISPLAY#AAA0001#1&1&0&UID1";
const SECOND: &str = "DISPLAY#BBB0002#1&1&0&UID2";

#[derive(Default)]
struct World {
    displays: Vec<Display>,
    ramps: HashMap<String, Ramp>,
    drivers: HashMap<String, (i32, i32)>,
    writes: usize,
    looks: usize,
    refuse: bool,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<World>>);

impl Fake {
    fn new() -> Self {
        let fake = Self::default();
        for (number, key) in [(1, FIRST), (2, SECOND)] {
            fake.plug(number, key);
        }
        fake
    }

    fn plug(&self, number: u32, key: &str) {
        let device = format!(r"\\.\DISPLAY{number}");
        let mut world = self.0.lock().unwrap();
        world.ramps.insert(device.clone(), identity());
        world.drivers.insert(device.clone(), (160, 0));
        world.displays.push(Display {
            key: key.to_owned(),
            device,
            number,
            name: format!("Screen {number}"),
            adapter: "NVIDIA GeForce".to_owned(),
            primary: number == 1,
            advanced_color: false,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            work: [0, 0, 1920, 1032],
            dpi: 96,
            handle: 0,
        });
    }

    fn ramp(&self, number: u32) -> Ramp {
        self.0.lock().unwrap().ramps[&format!(r"\\.\DISPLAY{number}")]
    }

    fn driver(&self, number: u32) -> (i32, i32) {
        self.0.lock().unwrap().drivers[&format!(r"\\.\DISPLAY{number}")]
    }

    fn looks(&self) -> usize {
        self.0.lock().unwrap().looks
    }

    fn writes(&self) -> usize {
        self.0.lock().unwrap().writes
    }
}

impl Hardware for Fake {
    fn displays(&mut self) -> Vec<Display> {
        let mut world = self.0.lock().unwrap();
        world.looks += 1;
        world.displays.clone()
    }

    fn read_ramp(&mut self, device: &str) -> Result<Ramp, String> {
        self.0
            .lock()
            .unwrap()
            .ramps
            .get(device)
            .copied()
            .ok_or_else(|| "gone".to_owned())
    }

    fn write_ramp(&mut self, device: &str, ramp: &Ramp) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        if world.refuse {
            return Err("refused".to_owned());
        }
        world.writes += 1;
        world.ramps.insert(device.to_owned(), *ramp);
        Ok(())
    }

    fn read_driver(&mut self, display: &Display) -> Result<Driver, String> {
        let (vibrance, hue) = self.0.lock().unwrap().drivers[&display.device];
        Ok(Driver {
            vibrance: Some(Control {
                current: vibrance,
                default: 100,
                min: 0,
                max: 200,
            }),
            hue: Some(Control {
                current: hue,
                default: 0,
                min: 0,
                max: 359,
            }),
        })
    }

    fn write_vibrance(&mut self, display: &Display, value: i32) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.drivers.get_mut(&display.device).unwrap().0 = value;
        Ok(())
    }

    fn write_hue(&mut self, display: &Display, value: i32) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.drivers.get_mut(&display.device).unwrap().1 = value;
        Ok(())
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("core-color-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn keys(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| (*k).to_owned()).collect()
}

fn mild() -> Grade {
    Grade {
        brightness: 105,
        ..Grade::default()
    }
}

fn setup(name: &str) -> (Folder, Fake, Engine<Fake>) {
    let folder = Folder::new(name);
    let fake = Fake::new();
    let engine = Engine::new(fake.clone(), folder.0.clone());
    (folder, fake, engine)
}

#[test]
fn a_grade_changes_only_its_monitor_and_reset_puts_the_exact_original_back() {
    let (folder, fake, mut engine) = setup("reset");
    let mut calibrated = identity();
    calibrated[1][100] += 7;
    fake.0
        .lock()
        .unwrap()
        .ramps
        .insert(r"\\.\DISPLAY1".to_owned(), calibrated);
    let grade = Grade {
        vibrance: Some(60),
        hue: Some(-20),
        ..mild()
    };
    assert!(
        !engine
            .commit(&keys(&[FIRST]), grade, Instant::now())
            .unwrap()
    );
    assert_ne!(fake.ramp(1), calibrated);
    assert_eq!(fake.ramp(2), identity());
    assert_eq!(fake.driver(1), (120, 340));
    assert_eq!(fake.driver(2), (160, 0));
    assert!(folder.0.join(ORIGINALS).is_file());
    engine.reset(&keys(&[FIRST])).unwrap();
    assert_eq!(fake.ramp(1), calibrated);
    assert_eq!(fake.driver(1), (160, 0));
}

#[test]
fn another_run_of_the_app_keeps_the_grade_and_the_way_back() {
    let (folder, fake, mut engine) = setup("restart");
    engine
        .commit(&keys(&[FIRST]), mild(), Instant::now())
        .unwrap();
    let graded = fake.ramp(1);
    drop(engine);
    fake.0
        .lock()
        .unwrap()
        .ramps
        .insert(r"\\.\DISPLAY1".to_owned(), identity());
    let mut engine = Engine::new(fake.clone(), folder.0.clone());
    assert_eq!(engine.next_wake(Instant::now()), Some(WATCH_EVERY));
    engine.tick(Instant::now());
    assert_eq!(fake.ramp(1), graded);
    engine.enable(&keys(&[FIRST]), false).unwrap();
    assert_eq!(fake.ramp(1), identity());
    assert_eq!(engine.next_wake(Instant::now()), None);
}

#[test]
fn what_a_game_or_the_driver_drops_is_put_back() {
    let (_folder, fake, mut engine) = setup("drift");
    let grade = Grade {
        vibrance: Some(70),
        ..mild()
    };
    engine
        .commit(&keys(&[FIRST]), grade, Instant::now())
        .unwrap();
    let graded = fake.ramp(1);
    engine.tick(Instant::now());
    let writes = fake.writes();
    engine.tick(Instant::now());
    assert_eq!(fake.writes(), writes, "nothing to do, nothing written");
    fake.0
        .lock()
        .unwrap()
        .ramps
        .insert(r"\\.\DISPLAY1".to_owned(), identity());
    engine.tick(Instant::now());
    assert_eq!(fake.ramp(1), graded);
    fake.0
        .lock()
        .unwrap()
        .drivers
        .insert(r"\\.\DISPLAY1".to_owned(), (100, 0));
    engine.tick(Instant::now());
    assert_eq!(fake.driver(1).0, 140);
}

#[test]
fn a_strong_change_goes_back_unless_it_is_kept() {
    let (_folder, fake, mut engine) = setup("confirm");
    let now = Instant::now();
    engine.commit(&keys(&[FIRST]), mild(), now).unwrap();
    let before = fake.ramp(1);
    let dark = Grade {
        brightness: 50,
        ..Grade::default()
    };
    assert!(engine.commit(&keys(&[FIRST]), dark, now).unwrap());
    assert_ne!(fake.ramp(1), before);
    assert_eq!(engine.state(now).confirm.unwrap().seconds, CONFIRM_SECONDS);
    engine.tick(now + Duration::from_secs(CONFIRM_SECONDS - 1));
    assert_ne!(fake.ramp(1), before);
    assert!(engine.tick(now + Duration::from_secs(CONFIRM_SECONDS)));
    assert_eq!(fake.ramp(1), before);
    assert!(engine.state(now).confirm.is_none());

    assert!(engine.commit(&keys(&[FIRST]), dark, now).unwrap());
    assert_eq!(engine.keep().unwrap(), keys(&[FIRST]));
    engine.tick(now + Duration::from_secs(60));
    assert_ne!(fake.ramp(1), before);
    assert_eq!(engine.state(now).monitors[0].grade, dark);
}

fn the_question_stays(name: &str, other: impl FnOnce(&mut Engine<Fake>, Instant)) {
    let (folder, fake, mut engine) = setup(name);
    let now = Instant::now();
    let dark = Grade {
        brightness: 50,
        ..Grade::default()
    };
    assert!(engine.commit(&keys(&[FIRST]), dark, now).unwrap());
    other(&mut engine, now);
    assert_eq!(engine.state(now).confirm.unwrap().keys, keys(&[FIRST]));
    assert!(engine.tick(now + Duration::from_secs(CONFIRM_SECONDS)));
    assert_eq!(fake.ramp(1), identity());
    let mut again = Engine::new(fake, folder.0.clone());
    assert!(!again.state(now).monitors[0].on, "it was never kept");
}

#[test]
fn a_mild_change_of_another_monitor_leaves_the_question_open() {
    the_question_stays("other-commit", |engine, now| {
        assert!(!engine.commit(&keys(&[SECOND]), mild(), now).unwrap());
    });
}

#[test]
fn switching_another_monitor_leaves_the_question_open() {
    the_question_stays("other-enable", |engine, _| {
        engine.enable(&keys(&[SECOND]), false).unwrap();
    });
}

#[test]
fn resetting_another_monitor_leaves_the_question_open() {
    the_question_stays("other-reset", |engine, _| {
        engine.reset(&keys(&[SECOND])).unwrap();
    });
}

#[test]
fn the_question_is_dropped_once_none_of_its_monitors_is_left() {
    let (_folder, _fake, mut engine) = setup("answered");
    let now = Instant::now();
    let dark = Grade {
        brightness: 50,
        ..Grade::default()
    };
    assert!(engine.commit(&keys(&[FIRST, SECOND]), dark, now).unwrap());
    engine.reset(&keys(&[FIRST])).unwrap();
    assert_eq!(engine.state(now).confirm.unwrap().keys, keys(&[SECOND]));
    engine.enable(&keys(&[SECOND]), false).unwrap();
    assert!(engine.state(now).confirm.is_none());
}

#[test]
fn a_slider_still_held_goes_back_and_with_nothing_tried_nothing_is_read() {
    let (_folder, fake, mut engine) = setup("shutdown");
    engine
        .commit(&keys(&[FIRST]), mild(), Instant::now())
        .unwrap();
    let kept = fake.ramp(1);
    let looks = fake.looks();
    assert!(engine.revert().is_empty());
    assert_eq!(fake.looks(), looks);
    let held = Grade {
        brightness: 130,
        ..Grade::default()
    };
    engine.preview(&keys(&[FIRST, SECOND]), held).unwrap();
    assert!(!engine.confirming());
    engine.revert();
    assert_eq!((fake.ramp(1), fake.ramp(2)), (kept, identity()));
}

#[test]
fn a_tried_grade_is_not_kept_and_revert_undoes_it() {
    let (folder, fake, mut engine) = setup("preview");
    engine.preview(&keys(&[FIRST, SECOND]), mild()).unwrap();
    assert_ne!(fake.ramp(2), identity());
    engine.revert();
    assert_eq!((fake.ramp(1), fake.ramp(2)), (identity(), identity()));
    let other = Engine::new(fake, folder.0.clone());
    assert_eq!(other.next_wake(Instant::now()), None);
}

#[test]
fn a_neutral_grade_holds_nothing() {
    let (_folder, fake, mut engine) = setup("neutral");
    engine
        .commit(&keys(&[FIRST]), Grade::default(), Instant::now())
        .unwrap();
    assert_eq!(fake.writes(), 0);
    assert_eq!(engine.next_wake(Instant::now()), None);
}

#[test]
fn with_hdr_the_ramp_is_left_alone() {
    let (_folder, fake, mut engine) = setup("hdr");
    fake.0.lock().unwrap().displays[0].advanced_color = true;
    let grade = Grade {
        vibrance: Some(70),
        ..mild()
    };
    engine
        .commit(&keys(&[FIRST]), grade, Instant::now())
        .unwrap();
    assert_eq!(fake.writes(), 0);
    assert_eq!(fake.driver(1).0, 140);
    assert!(engine.state(Instant::now()).monitors[0].advanced_color);
}

#[test]
fn a_monitor_that_comes_back_gets_its_grade_again() {
    let (_folder, fake, mut engine) = setup("replug");
    engine
        .commit(&keys(&[SECOND]), mild(), Instant::now())
        .unwrap();
    let graded = fake.ramp(2);
    engine.tick(Instant::now());
    let display = fake.0.lock().unwrap().displays.pop().unwrap();
    assert!(engine.tick(Instant::now()));
    let mut world = fake.0.lock().unwrap();
    world.ramps.insert(display.device.clone(), identity());
    world.displays.push(display);
    drop(world);
    engine.tick(Instant::now());
    assert_eq!(fake.ramp(2), graded);
}

#[test]
fn a_refused_ramp_is_reported_and_nothing_is_kept() {
    let (folder, fake, mut engine) = setup("refused");
    fake.0.lock().unwrap().refuse = true;
    assert!(
        engine
            .commit(&keys(&[FIRST]), mild(), Instant::now())
            .is_err()
    );
    assert!(!folder.0.join(GRADES).is_file());
}

#[test]
fn a_damaged_way_back_stops_all_changes() {
    let folder = Folder::new("damaged");
    std::fs::write(folder.0.join(ORIGINALS), "{ not json").unwrap();
    let fake = Fake::new();
    let mut engine = Engine::new(fake.clone(), folder.0.clone());
    assert!(
        engine
            .commit(&keys(&[FIRST]), mild(), Instant::now())
            .is_err()
    );
    assert_eq!(fake.writes(), 0);
    assert!(engine.state(Instant::now()).monitors[0].error.is_some());
}

#[test]
fn presets_are_saved_renamed_and_deleted() {
    let (folder, _fake, mut engine) = setup("presets");
    engine.save_preset("  Night ", mild()).unwrap();
    engine.save_preset("Day", Grade::default()).unwrap();
    assert!(engine.save_preset("  ", mild()).is_err());
    assert!(engine.rename_preset("Night", "Day").is_err());
    engine.rename_preset("Night", "Evening").unwrap();
    engine.delete_preset("Day").unwrap();
    let mut again = Engine::new(Fake::new(), folder.0.clone());
    let presets = again.state(Instant::now()).presets;
    assert_eq!(presets.len(), 1);
    assert_eq!(presets[0].name, "Evening");
    assert_eq!(presets[0].grade, mild());
}

#[test]
fn driver_numbers_translate_both_ways() {
    let amd = Control {
        current: 100,
        default: 100,
        min: 0,
        max: 200,
    };
    assert_eq!((percent_of(amd, 100), raw_of(amd, 50)), (50, 100));
    assert_eq!((percent_of(amd, 200), raw_of(amd, 0)), (100, 0));
    let nvidia = Control {
        current: 80,
        default: 50,
        min: 0,
        max: 100,
    };
    assert_eq!((percent_of(nvidia, 80), raw_of(nvidia, 80)), (80, 80));
    let hue = Control {
        current: 0,
        default: 0,
        min: 0,
        max: 359,
    };
    assert_eq!((degrees_of(hue, 350), raw_degrees(hue, -10)), (-10, 350));
}
