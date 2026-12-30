// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


#[cfg(windows)]
mod input;
mod parse;
pub mod screens;
pub mod voice;
#[cfg(windows)]
pub mod watch;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use core_system::displays;
use serde::{Deserialize, Deserializer, Serialize};
use tauri::{AppHandle, Emitter};

use crate::overlay;

pub const SETTINGS_EVENT: &str = "keyboard://settings";
pub const INPUT_EVENT: &str = "keyboard://input";
pub const SCREENS_EVENT: &str = "keyboard://screens";
pub const VOICE_EVENT: &str = "keyboard://voice";

const SIZE_RANGE: std::ops::RangeInclusive<u16> = 50..=250;
const SIDES: &[&str] = &["left", "right"];
const STYLES: &[&str] = &["glass", "outline"];
const COLORS: &[&str] = &["accent", "white", "green", "cyan", "yellow"];
const LEGENDS: &[&str] = &["symbols", "names"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KeyboardSettings {
    pub enabled: bool,
    pub keys: Vec<u16>,
    pub mouse: bool,
    pub side_buttons: bool,
    pub wheel: bool,
    pub x: u8,
    pub y: u8,
    #[serde(deserialize_with = "size")]
    pub size: u16,
    pub same_size: bool,
    #[serde(deserialize_with = "size")]
    pub mouse_size: u16,
    pub mouse_side: String,
    pub separate: bool,
    pub mouse_x: u8,
    pub mouse_y: u8,
    pub monitors: Vec<String>,
    pub follow_mouse: bool,
    pub hide_idle: bool,
    pub voice_dot: bool,
    pub opacity: u8,
    pub style: String,
    pub pressed_color: String,
    pub legends: String,
}

fn size<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u16, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Percent(u16),
        Name(String),
    }
    Ok(match Saved::deserialize(deserializer)? {
        Saved::Percent(percent) => percent,
        Saved::Name(name) => match name.as_str() {
            "small" => 79,
            "large" => 126,
            _ => 100,
        },
    })
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            keys: vec![
                0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x3A, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x2A, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x1D, 0x38, 0x39,
            ],
            mouse: true,
            side_buttons: true,
            wheel: true,
            x: 2,
            y: 96,
            size: 100,
            same_size: true,
            mouse_size: 100,
            mouse_side: "right".to_owned(),
            separate: false,
            mouse_x: 98,
            mouse_y: 96,
            monitors: Vec::new(),
            follow_mouse: false,
            hide_idle: false,
            voice_dot: true,
            opacity: 55,
            style: "glass".to_owned(),
            pressed_color: "accent".to_owned(),
            legends: "symbols".to_owned(),
        }
    }
}

impl KeyboardSettings {
    pub fn validate(&self) -> Result<(), String> {
        let check = |field: &str, value: &str, allowed: &[&str]| {
            if allowed.contains(&value) {
                Ok(())
            } else {
                Err(format!("invalid {field}: {value}"))
            }
        };
        check("mouse side", &self.mouse_side, SIDES)?;
        if !SIZE_RANGE.contains(&self.size) || !SIZE_RANGE.contains(&self.mouse_size) {
            return Err("sizes go from 50 to 250 percent".to_owned());
        }
        if !screens::valid(&self.monitors) {
            return Err("unknown monitor".to_owned());
        }
        check("style", &self.style, STYLES)?;
        check("pressed colour", &self.pressed_color, COLORS)?;
        check("key legends", &self.legends, LEGENDS)?;
        for (at, code) in self.keys.iter().enumerate() {
            if !parse::KEYS.contains(code) {
                return Err(format!("unknown key: {code}"));
            }
            if self.keys[..at].contains(code) {
                return Err(format!("key listed twice: {code}"));
            }
        }
        let percents = [self.x, self.y, self.mouse_x, self.mouse_y, self.opacity];
        if percents.iter().any(|value| *value > 100) {
            return Err("position and opacity are percentages".to_owned());
        }
        Ok(())
    }

    pub fn shown(&self) -> Vec<u16> {
        let mut shown = self.keys.clone();
        if self.mouse {
            shown.extend([parse::MOUSE_LEFT, parse::MOUSE_RIGHT]);
            if self.wheel {
                shown.extend([parse::MOUSE_MIDDLE, parse::WHEEL_UP, parse::WHEEL_DOWN]);
            }
            if self.side_buttons {
                shown.extend([parse::MOUSE_X1, parse::MOUSE_X2]);
            }
        }
        shown
    }
}

#[derive(Default)]
struct Sinks {
    huds: Mutex<Vec<String>>,
    hud: AtomicBool,
    page: AtomicBool,
    last: Mutex<parse::Input>,
    voice: AtomicU8,
}

impl Sinks {
    fn send(&self, app: &AppHandle, input: &parse::Input) {
        *self.last.lock().unwrap() = parse::Input {
            tapped: Vec::new(),
            ..input.clone()
        };
        if self.hud.load(Ordering::Relaxed) {
            self.to_huds(app, INPUT_EVENT, input);
        }
        if self.page.load(Ordering::Relaxed) {
            let _ = app.emit_to("main", INPUT_EVENT, input);
        }
    }

    fn say_voice(&self, app: &AppHandle, state: u8) {
        self.voice.store(state, Ordering::Relaxed);
        self.to_huds(app, VOICE_EVENT, state);
        if self.page.load(Ordering::Relaxed) {
            let _ = app.emit_to("main", VOICE_EVENT, state);
        }
    }

    fn to_huds<S: Serialize + Clone>(&self, app: &AppHandle, event: &str, payload: S) {
        for label in self.huds.lock().unwrap().iter() {
            let _ = app.emit_to(label.as_str(), event, payload.clone());
        }
    }
}

#[derive(Default)]
struct Running {
    shown: Vec<u16>,
    #[cfg(windows)]
    listener: Option<input::Listener>,
    #[cfg(windows)]
    voice: Option<voice::Listener>,
}

pub struct KeyboardStore {
    path: PathBuf,
    current: Mutex<KeyboardSettings>,
    sinks: Arc<Sinks>,
    running: Mutex<Running>,
}

impl KeyboardStore {
    pub fn load(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join("keyboard-overlay.json");
        let current: KeyboardSettings = crate::store::read_settings(&path);
        let current = match current.validate() {
            Ok(()) => current,
            Err(_) => KeyboardSettings::default(),
        };
        Self {
            path,
            current: Mutex::new(current),
            sinks: Arc::default(),
            running: Mutex::default(),
        }
    }

    pub fn get(&self) -> KeyboardSettings {
        self.current.lock().unwrap().clone()
    }

    fn set(&self, settings: KeyboardSettings) -> Result<(), String> {
        settings.validate()?;
        crate::store::write(&self.path, &settings).map_err(|error| error.to_string())?;
        *self.current.lock().unwrap() = settings;
        Ok(())
    }

    pub fn set_huds(&self, labels: Vec<String>) {
        *self.sinks.huds.lock().unwrap() = labels;
    }

    pub fn watched(&self) -> bool {
        self.get().enabled || self.sinks.page.load(Ordering::Relaxed)
    }

    pub fn sync(&self, app: &AppHandle) {
        let mut running = self.running.lock().unwrap();
        let settings = self.get();
        let page = self.sinks.page.load(Ordering::Relaxed);
        self.sinks.hud.store(settings.enabled, Ordering::Relaxed);
        #[cfg(windows)]
        if !(settings.enabled && settings.voice_dot) {
            if running.voice.take().is_some() {
                self.sinks.say_voice(app, 0);
            }
        } else if running.voice.is_none() {
            let (handle, sinks) = (app.clone(), self.sinks.clone());
            running.voice = voice::Listener::start(move |state| sinks.say_voice(&handle, state));
            if running.voice.is_none() {
                tracing::warn!("the voice dot could not listen for the widgets");
            }
        }
        let shown = if settings.enabled || page {
            settings.shown()
        } else {
            Vec::new()
        };
        if shown == running.shown {
            return;
        }
        #[cfg(windows)]
        {
            running.listener = None;
            self.sinks.send(app, &parse::Input::default());
            if !shown.is_empty() {
                let (handle, sinks) = (app.clone(), self.sinks.clone());
                running.listener =
                    input::Listener::start(shown.clone(), move |input| sinks.send(&handle, &input));
                if running.listener.is_none() {
                    tracing::warn!("the keyboard overlay could not listen for input");
                }
            }
        }
        running.shown = shown;
    }
}

#[tauri::command]
pub fn keyboard_get(store: tauri::State<'_, KeyboardStore>) -> KeyboardSettings {
    store.get()
}

#[tauri::command]
pub async fn keyboard_set(
    app: AppHandle,
    store: tauri::State<'_, KeyboardStore>,
    settings: KeyboardSettings,
) -> Result<KeyboardSettings, String> {
    store.set(settings.clone())?;
    overlay::sync_hud(&app);
    store.sync(&app);
    let _ = app.emit(SETTINGS_EVENT, &settings);
    Ok(settings)
}

#[tauri::command]
pub fn keyboard_preview(
    app: AppHandle,
    store: tauri::State<'_, KeyboardStore>,
    settings: KeyboardSettings,
) -> Result<(), String> {
    settings.validate()?;
    store.sinks.to_huds(&app, SETTINGS_EVENT, settings);
    Ok(())
}

#[tauri::command]
pub fn keyboard_state(store: tauri::State<'_, KeyboardStore>) -> parse::Input {
    store.sinks.last.lock().unwrap().clone()
}

#[derive(Serialize)]
pub struct KeyboardMonitor {
    key: String,
    number: u32,
    name: String,
    primary: bool,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    work: [i32; 4],
    dpi: u32,
}

#[tauri::command]
pub async fn keyboard_monitors() -> Vec<KeyboardMonitor> {
    let mut found: Vec<KeyboardMonitor> = displays::list()
        .into_iter()
        .map(|d| KeyboardMonitor {
            key: d.key,
            number: d.number,
            name: d.name,
            primary: d.primary,
            x: d.x,
            y: d.y,
            width: d.width,
            height: d.height,
            work: d.work,
            dpi: d.dpi,
        })
        .collect();
    found.sort_by_key(|monitor| monitor.number);
    found
}

#[tauri::command]
pub fn keyboard_voice(store: tauri::State<'_, KeyboardStore>) -> voice::Voice {
    #[cfg(windows)]
    let widgets = voice::widgets_running();
    #[cfg(not(windows))]
    let widgets = false;
    voice::Voice {
        state: store.sinks.voice.load(Ordering::Relaxed),
        widgets,
    }
}

#[tauri::command]
pub fn keyboard_watch(app: AppHandle, store: tauri::State<'_, KeyboardStore>, active: bool) {
    store.sinks.page.store(active, Ordering::Relaxed);
    store.sync(&app);
    overlay::watch_screens(&app);
}

#[tauri::command]
pub fn keyboard_labels() -> HashMap<u16, String> {
    #[cfg(windows)]
    {
        let mut labels: HashMap<u16, String> = parse::KEYS
            .iter()
            .filter_map(|code| input::key_letter(*code).map(|letter| (*code, letter)))
            .collect();
        if input::has_alt_gr() {
            labels.insert(0xE038, "AltGr".to_owned());
        }
        labels
    }
    #[cfg(not(windows))]
    {
        HashMap::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_and_the_left_half_with_a_mouse() {
        let settings = KeyboardSettings::default();
        assert!(!settings.enabled);
        assert!(settings.validate().is_ok());
        assert_eq!(settings.keys.len(), 27);
        let shown = settings.shown();
        assert!(shown.contains(&parse::MOUSE_X1) && shown.contains(&parse::MOUSE_X2));
    }

    #[test]
    fn bad_values_are_rejected() {
        let bad = [
            KeyboardSettings {
                keys: vec![0x999],
                ..Default::default()
            },
            KeyboardSettings {
                keys: vec![0x11, 0x11],
                ..Default::default()
            },
            KeyboardSettings {
                size: 49,
                ..Default::default()
            },
            KeyboardSettings {
                mouse_size: 251,
                ..Default::default()
            },
            KeyboardSettings {
                mouse_side: "top".to_owned(),
                ..Default::default()
            },
            KeyboardSettings {
                mouse_y: 101,
                ..Default::default()
            },
            KeyboardSettings {
                monitors: vec!["the big one".to_owned()],
                ..Default::default()
            },
            KeyboardSettings {
                x: 101,
                ..Default::default()
            },
            KeyboardSettings {
                pressed_color: "red".to_owned(),
                ..Default::default()
            },
        ];
        assert!(bad.iter().all(|settings| settings.validate().is_err()));
    }

    #[test]
    fn only_what_is_drawn_is_listened_for() {
        let mut settings = KeyboardSettings {
            keys: vec![0x11],
            mouse: false,
            ..Default::default()
        };
        assert_eq!(settings.shown(), [0x11]);
        settings.mouse = true;
        settings.side_buttons = false;
        settings.wheel = false;
        assert_eq!(
            settings.shown(),
            [0x11, parse::MOUSE_LEFT, parse::MOUSE_RIGHT]
        );
    }

    #[test]
    fn the_voice_dot_is_on_unless_switched_off() {
        let older: KeyboardSettings = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(older.voice_dot);
        let off: KeyboardSettings = serde_json::from_str(r#"{"voiceDot":false}"#).unwrap();
        assert!(!off.voice_dot);
    }

    #[test]
    fn the_old_sizes_become_percentages() {
        for (saved, percent) in [("small", 79), ("standard", 100), ("large", 126)] {
            let text = format!(r#"{{"size":"{saved}","x":50}}"#);
            let settings: KeyboardSettings = serde_json::from_str(&text).unwrap();
            assert_eq!((settings.size, settings.x), (percent, 50));
            assert!(settings.same_size && !settings.separate && settings.monitors.is_empty());
            assert!(settings.validate().is_ok());
        }
        let settings: KeyboardSettings = serde_json::from_str(r#"{"size":180}"#).unwrap();
        assert_eq!(settings.size, 180);
        let saved = serde_json::to_value(settings).unwrap();
        assert_eq!(saved["size"], 180);
    }

    #[test]
    fn an_older_or_partial_file_gets_the_defaults() {
        let settings: KeyboardSettings = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(settings.enabled && settings.mouse);
        assert_eq!(settings.keys, KeyboardSettings::default().keys);
    }
}
