// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use core_system::displays::Display;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::grade::{Grade, Ramp, compose, ramp};
use crate::hardware::{Control, Driver, Hardware};

pub const CONFIRM_SECONDS: u64 = 12;
pub const WATCH_EVERY: Duration = Duration::from_secs(5);

const GRADES: &str = "display-colours.json";
const ORIGINALS: &str = "display-colours-original.json";
const MOST_PRESETS: usize = 30;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    on: bool,
    grade: Grade,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub grade: Grade,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    monitors: BTreeMap<String, Kept>,
    presets: Vec<Preset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Original {
    ramp: Vec<u16>,
    vibrance: Option<i32>,
    hue: Option<i32>,
}

impl Original {
    fn ramp(&self) -> Option<Ramp> {
        (self.ramp.len() == 768).then(|| {
            std::array::from_fn(|channel| {
                std::array::from_fn(|level| self.ramp[channel * 256 + level])
            })
        })
    }
}

#[derive(Debug)]
struct Live {
    ramp: Option<Ramp>,
    advanced_color: bool,
    vibrance: Option<i32>,
    hue: Option<i32>,
}

#[derive(Debug)]
struct Pending {
    keys: Vec<String>,
    until: Instant,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub was: i32,
    pub default: i32,
    pub min: i32,
    pub max: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorState {
    pub key: String,
    pub number: u32,
    pub name: String,
    pub adapter: String,
    pub primary: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub on: bool,
    pub grade: Grade,
    pub advanced_color: bool,
    pub vibrance: Option<Level>,
    pub hue: Option<Level>,
    pub driver_note: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Confirm {
    pub seconds: u64,
    pub keys: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub monitors: Vec<MonitorState>,
    pub presets: Vec<Preset>,
    pub confirm: Option<Confirm>,
}

fn percent_of(control: Control, raw: i32) -> i32 {
    let Control {
        default, min, max, ..
    } = control;
    let (from, to, raw_from, raw_to) = if raw <= default {
        (0, 50, min, default)
    } else {
        (50, 100, default, max)
    };
    if raw_to == raw_from {
        return 50;
    }
    let part = f64::from(raw - raw_from) / f64::from(raw_to - raw_from);
    (f64::from(from) + part * f64::from(to - from)).round() as i32
}

fn raw_of(control: Control, percent: i32) -> i32 {
    let Control {
        default, min, max, ..
    } = control;
    let (from, to, part) = if percent <= 50 {
        (min, default, f64::from(percent) / 50.0)
    } else {
        (default, max, f64::from(percent - 50) / 50.0)
    };
    (f64::from(from) + part * f64::from(to - from)).round() as i32
}

fn degrees_of(control: Control, raw: i32) -> i32 {
    if control.max > 180 && raw > 180 {
        raw - 360
    } else {
        raw
    }
}

fn raw_degrees(control: Control, degrees: i32) -> i32 {
    if control.max > 180 {
        degrees.rem_euclid(360)
    } else {
        degrees.clamp(control.min, control.max)
    }
}

fn read<T: DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    let text = match std::fs::read(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(error.to_string()),
    };
    serde_json::from_slice(&text).map_err(|error| {
        let _ = std::fs::copy(path, path.with_extension("json.bad"));
        error.to_string()
    })
}

fn write(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let attempt = || -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let temp = path.with_extension("json.tmp");
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)
    };
    attempt().map_err(|error| format!("couldn't save the display colours: {error}"))
}

fn distance(a: &Ramp, b: &Ramp) -> f64 {
    let most = a
        .iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0);
    f64::from(most) / 65535.0
}

pub struct Engine<H: Hardware> {
    hardware: H,
    folder: PathBuf,
    saved: Saved,
    originals: Result<BTreeMap<String, Original>, String>,
    live: HashMap<String, Live>,
    preview: HashMap<String, Grade>,
    errors: HashMap<String, String>,
    pending: Option<Pending>,
    seen: Vec<String>,
}

impl<H: Hardware> Engine<H> {
    pub fn new(hardware: H, folder: PathBuf) -> Self {
        let saved = read(&folder.join(GRADES)).unwrap_or_default();
        let originals = read(&folder.join(ORIGINALS)).map_err(|error| {
            format!(
                "The saved original colours are damaged ({error}), so nothing is changed. Delete {ORIGINALS} in the app's data folder after restarting the PC."
            )
        });
        Self {
            hardware,
            folder,
            saved,
            originals,
            live: HashMap::new(),
            preview: HashMap::new(),
            errors: HashMap::new(),
            pending: None,
            seen: Vec::new(),
        }
    }

    fn save(&self) -> Result<(), String> {
        write(&self.folder.join(GRADES), &self.saved)
    }

    fn save_originals(&self) -> Result<(), String> {
        write(&self.folder.join(ORIGINALS), self.originals.as_ref()?)
    }

    fn connected(&mut self, keys: &[String]) -> Vec<Display> {
        let mut displays = self.hardware.displays();
        displays.retain(|display| keys.contains(&display.key));
        displays
    }

    fn kept(&self, key: &str) -> Kept {
        self.saved.monitors.get(key).copied().unwrap_or_default()
    }

    fn wanted(&self, key: &str) -> Option<Grade> {
        let grade = self.preview.get(key).copied().or_else(|| {
            let kept = self.kept(key);
            kept.on.then_some(kept.grade)
        })?;
        (grade != Grade::default()).then_some(grade)
    }

    fn has_original(&self, key: &str) -> bool {
        self.originals
            .as_ref()
            .is_ok_and(|originals| originals.contains_key(key))
    }

    fn original(&mut self, display: &Display) -> Result<Original, String> {
        if let Some(found) = self.originals.as_ref()?.get(&display.key) {
            return Ok(found.clone());
        }
        let ramp = self.hardware.read_ramp(&display.device)?;
        let original = Original {
            ramp: ramp.iter().flatten().copied().collect(),
            vibrance: None,
            hue: None,
        };
        self.remember(&display.key, original.clone())?;
        Ok(original)
    }

    fn remember(&mut self, key: &str, original: Original) -> Result<(), String> {
        let originals = self.originals.as_mut().map_err(|error| error.clone())?;
        let before = originals.insert(key.to_owned(), original);
        self.save_originals().inspect_err(|_| {
            if let Ok(originals) = self.originals.as_mut() {
                match before {
                    Some(before) => originals.insert(key.to_owned(), before),
                    None => originals.remove(key),
                };
            }
        })
    }

    fn apply(&mut self, display: &Display, grade: Grade) -> Result<(), String> {
        let mut original = self.original(display)?;
        let before = original
            .ramp()
            .ok_or("The saved original colours of this monitor are damaged.")?;
        let mut live = Live {
            ramp: None,
            advanced_color: display.advanced_color,
            vibrance: None,
            hue: None,
        };
        if !display.advanced_color {
            let wanted = compose(&before, &ramp(&grade));
            self.hardware.write_ramp(&display.device, &wanted)?;
            live.ramp = Some(self.hardware.read_ramp(&display.device).unwrap_or(wanted));
        }

        let uses_driver = grade.vibrance.is_some()
            || grade.hue.is_some()
            || original.vibrance.is_some()
            || original.hue.is_some();
        if uses_driver {
            match self.hardware.read_driver(display) {
                Ok(driver) => {
                    let vibrance = driver.vibrance.map(|control| {
                        let target = grade.vibrance.map(|percent| raw_of(control, percent));
                        (control, target)
                    });
                    if let Some((control, target)) = vibrance
                        && (target.is_some() || original.vibrance.is_some())
                    {
                        let was = match original.vibrance {
                            Some(was) => was,
                            None => {
                                original.vibrance = Some(control.current);
                                self.remember(&display.key, original.clone())?;
                                control.current
                            }
                        };
                        let value = target.unwrap_or(was);
                        if value != control.current {
                            self.hardware.write_vibrance(display, value)?;
                        }
                        live.vibrance = Some(value);
                    }
                    let hue = driver.hue.map(|control| {
                        let target = grade.hue.map(|degrees| raw_degrees(control, degrees));
                        (control, target)
                    });
                    if let Some((control, target)) = hue
                        && (target.is_some() || original.hue.is_some())
                    {
                        let was = match original.hue {
                            Some(was) => was,
                            None => {
                                original.hue = Some(control.current);
                                self.remember(&display.key, original.clone())?;
                                control.current
                            }
                        };
                        let value = target.unwrap_or(was);
                        if value != control.current {
                            self.hardware.write_hue(display, value)?;
                        }
                        live.hue = Some(value);
                    }
                }
                Err(error) => {
                    if original.vibrance.is_some() || original.hue.is_some() {
                        return Err(error);
                    }
                }
            }
        }
        self.live.insert(display.key.clone(), live);
        Ok(())
    }

    fn restore(&mut self, display: &Display) -> Result<(), String> {
        self.live.remove(&display.key);
        let Some(original) = self.originals.as_ref()?.get(&display.key).cloned() else {
            return Ok(());
        };
        if !display.advanced_color
            && let Some(ramp) = original.ramp()
        {
            self.hardware.write_ramp(&display.device, &ramp)?;
        }
        if let Some(value) = original.vibrance {
            self.hardware.write_vibrance(display, value)?;
        }
        if let Some(value) = original.hue {
            self.hardware.write_hue(display, value)?;
        }
        if let Ok(originals) = self.originals.as_mut() {
            originals.remove(&display.key);
        }
        self.save_originals()
    }

    pub fn put_all_back(&mut self) -> Result<(), String> {
        let displays = self.hardware.displays();
        let results: Vec<_> = displays
            .iter()
            .map(|display| self.restore(display))
            .collect();
        results.into_iter().collect()
    }

    fn sync(&mut self, display: &Display) -> Result<(), String> {
        let result = match self.wanted(&display.key) {
            Some(grade) => self.apply(display, grade),
            None => self.restore(display),
        };
        match &result {
            Ok(()) => self.errors.remove(&display.key),
            Err(error) => self.errors.insert(display.key.clone(), error.clone()),
        };
        result
    }

    fn sync_keys(&mut self, keys: &[String]) -> Result<(), String> {
        let displays = self.connected(keys);
        let results: Vec<_> = displays.iter().map(|display| self.sync(display)).collect();
        if results.iter().any(Result::is_ok) {
            return Ok(());
        }
        match results.into_iter().next() {
            Some(result) => result,
            None => Err("That monitor isn't connected any more.".to_owned()),
        }
    }

    pub fn preview(&mut self, keys: &[String], grade: Grade) -> Result<(), String> {
        for key in keys {
            self.preview.insert(key.clone(), grade.clamped());
        }
        self.sync_keys(keys)
    }

    fn strong(&self, key: &str, grade: &Grade) -> bool {
        let kept = self.kept(key);
        let before = if kept.on {
            kept.grade
        } else {
            Grade::default()
        };
        let vibrance = |grade: &Grade| grade.vibrance.or(before.vibrance).unwrap_or(50);
        let hue = |grade: &Grade| grade.hue.unwrap_or(0);
        distance(&ramp(&before), &ramp(grade)) > 0.22
            || vibrance(&before).abs_diff(vibrance(grade)) > 30
            || hue(&before).abs_diff(hue(grade)) > 45
    }

    pub fn commit(&mut self, keys: &[String], grade: Grade, now: Instant) -> Result<bool, String> {
        let grade = grade.clamped();
        let strong = keys.iter().any(|key| self.strong(key, &grade));
        if let Err(error) = self.preview(keys, grade) {
            for key in keys {
                self.preview.remove(key);
            }
            let _ = self.sync_keys(keys);
            return Err(error);
        }
        if strong {
            let mut all = self.pending.take().map(|p| p.keys).unwrap_or_default();
            all.extend(
                keys.iter()
                    .filter(|key| !all.contains(key))
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            self.pending = Some(Pending {
                keys: all,
                until: now + Duration::from_secs(CONFIRM_SECONDS),
            });
        } else {
            self.settle(keys)?;
            self.answered(keys);
        }
        Ok(strong)
    }

    pub fn confirming(&self) -> bool {
        self.pending.is_some()
    }

    fn answered(&mut self, keys: &[String]) {
        if let Some(pending) = &mut self.pending {
            pending.keys.retain(|key| !keys.contains(key));
            if pending.keys.is_empty() {
                self.pending = None;
            }
        }
    }

    fn settle(&mut self, keys: &[String]) -> Result<(), String> {
        for key in keys {
            if let Some(grade) = self.preview.remove(key) {
                self.saved
                    .monitors
                    .insert(key.clone(), Kept { on: true, grade });
            }
        }
        self.save()
    }

    pub fn keep(&mut self) -> Result<Vec<String>, String> {
        let Some(pending) = self.pending.take() else {
            return Ok(Vec::new());
        };
        self.settle(&pending.keys)?;
        Ok(pending.keys)
    }

    pub fn revert(&mut self) -> Vec<String> {
        let mut keys = self.pending.take().map(|p| p.keys).unwrap_or_default();
        for key in self.preview.keys() {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
        if keys.is_empty() {
            return keys;
        }
        self.preview.clear();
        let displays = self.connected(&keys);
        for display in displays {
            let _ = self.sync(&display);
        }
        keys
    }

    pub fn enable(&mut self, keys: &[String], on: bool) -> Result<(), String> {
        for key in keys {
            self.preview.remove(key);
            self.saved.monitors.entry(key.clone()).or_default().on = on;
        }
        self.answered(keys);
        self.save()?;
        self.sync_keys(keys)
    }

    pub fn reset(&mut self, keys: &[String]) -> Result<(), String> {
        for key in keys {
            self.preview.remove(key);
            self.saved.monitors.remove(key);
        }
        self.answered(keys);
        self.save()?;
        self.sync_keys(keys)
    }

    pub fn save_preset(&mut self, name: &str, grade: Grade) -> Result<(), String> {
        let name = clean_name(name)?;
        let grade = grade.clamped();
        let presets = &mut self.saved.presets;
        if let Some(preset) = presets.iter_mut().find(|p| p.name == name) {
            preset.grade = grade;
        } else if presets.len() >= MOST_PRESETS {
            return Err("Delete a preset first: there are 30 already.".to_owned());
        } else {
            presets.push(Preset { name, grade });
        }
        self.save()
    }

    pub fn rename_preset(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = clean_name(to)?;
        if from != to && self.saved.presets.iter().any(|p| p.name == to) {
            return Err("There is a preset of that name already.".to_owned());
        }
        let preset = self
            .saved
            .presets
            .iter_mut()
            .find(|p| p.name == from)
            .ok_or("That preset is gone.")?;
        preset.name = to;
        self.save()
    }

    pub fn delete_preset(&mut self, name: &str) -> Result<(), String> {
        self.saved.presets.retain(|p| p.name != name);
        self.save()
    }

    pub fn next_wake(&self, now: Instant) -> Option<Duration> {
        let holds = self
            .saved
            .monitors
            .keys()
            .any(|key| self.wanted(key).is_some())
            || !self.preview.is_empty()
            || self.originals.as_ref().is_ok_and(|o| !o.is_empty());
        if let Some(pending) = &self.pending {
            return Some(
                pending
                    .until
                    .saturating_duration_since(now)
                    .min(WATCH_EVERY),
            );
        }
        holds.then_some(WATCH_EVERY)
    }

    fn drifted(&mut self, display: &Display) -> bool {
        let Some(live) = self.live.get(&display.key) else {
            return true;
        };
        if live.advanced_color != display.advanced_color {
            return true;
        }
        let (expected, vibrance, hue) = (live.ramp, live.vibrance, live.hue);
        if let Some(expected) = expected
            && self
                .hardware
                .read_ramp(&display.device)
                .is_ok_and(|found| found != expected)
        {
            return true;
        }
        if vibrance.is_none() && hue.is_none() {
            return false;
        }
        let differs = |found: Option<Control>, expected: Option<i32>| {
            found.zip(expected).is_some_and(|(c, v)| c.current != v)
        };
        self.hardware
            .read_driver(display)
            .is_ok_and(|driver: Driver| {
                differs(driver.vibrance, vibrance) || differs(driver.hue, hue)
            })
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        let mut news = false;
        if self.pending.as_ref().is_some_and(|p| now >= p.until) {
            self.revert();
            news = true;
        }
        if self.next_wake(now).is_none() {
            return news;
        }
        let displays = self.hardware.displays();
        let keys: Vec<String> = displays.iter().map(|d| d.key.clone()).collect();
        if keys != self.seen {
            news = true;
            self.live.retain(|key, _| keys.contains(key));
            self.seen = keys;
        }
        for display in &displays {
            let due = match self.wanted(&display.key) {
                Some(_) => self.drifted(display),
                None => self.has_original(&display.key),
            };
            if due {
                let before = self.errors.get(&display.key).cloned();
                let _ = self.sync(display);
                news |= before != self.errors.get(&display.key).cloned();
            }
        }
        news
    }

    pub fn state(&mut self, now: Instant) -> State {
        let displays = self.hardware.displays();
        let monitors = displays
            .into_iter()
            .map(|display| self.monitor(display))
            .collect();
        State {
            monitors,
            presets: self.saved.presets.clone(),
            confirm: self.pending.as_ref().map(|pending| Confirm {
                seconds: pending
                    .until
                    .saturating_duration_since(now)
                    .as_secs_f64()
                    .ceil() as u64,
                keys: pending.keys.clone(),
            }),
        }
    }

    fn monitor(&mut self, display: Display) -> MonitorState {
        let kept = self.kept(&display.key);
        let grade = self
            .preview
            .get(&display.key)
            .copied()
            .unwrap_or(kept.grade);
        let original = self
            .originals
            .as_ref()
            .ok()
            .and_then(|all| all.get(&display.key));
        let (was_vibrance, was_hue) = original.map_or((None, None), |o| (o.vibrance, o.hue));
        let (driver, driver_note) = match self.hardware.read_driver(&display) {
            Ok(driver) => (driver, None),
            Err(why) => (Driver::default(), Some(why)),
        };
        let vibrance = driver.vibrance.map(|control| Level {
            was: percent_of(control, was_vibrance.unwrap_or(control.current)),
            default: 50,
            min: 0,
            max: 100,
        });
        let hue = driver.hue.map(|control| {
            let round = control.max > 180;
            Level {
                was: degrees_of(control, was_hue.unwrap_or(control.current)),
                default: degrees_of(control, control.default),
                min: if round { -180 } else { control.min },
                max: if round { 180 } else { control.max },
            }
        });
        let error = self
            .originals
            .as_ref()
            .err()
            .cloned()
            .or_else(|| self.errors.get(&display.key).cloned());
        MonitorState {
            on: kept.on || self.preview.contains_key(&display.key),
            grade,
            key: display.key,
            number: display.number,
            name: display.name,
            adapter: display.adapter,
            primary: display.primary,
            x: display.x,
            y: display.y,
            width: display.width,
            height: display.height,
            advanced_color: display.advanced_color,
            vibrance,
            hue,
            driver_note,
            error,
        }
    }
}

fn clean_name(name: &str) -> Result<String, String> {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
    match name.chars().count() {
        0 => Err("Give the preset a name.".to_owned()),
        1..=40 => Ok(name),
        _ => Err("The name can be 40 letters long.".to_owned()),
    }
}

#[cfg(test)]
mod tests;
