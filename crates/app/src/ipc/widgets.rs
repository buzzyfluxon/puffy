// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use base64::Engine;
use core_model::{AuditOutcome, Privilege};
use core_widgets::PROGRAM;
use core_widgets::desktop::{Desktop, Mode, Status};
use core_widgets::programs::{self, Listed, Program};
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::audit::AuditService;
use crate::jobs;

#[derive(Default)]
pub struct WidgetState {
    busy: Mutex<()>,
    painting: Mutex<()>,
    programs: Mutex<Option<Vec<Program>>>,
    introduce: AtomicBool,
}

const ON_EVENT: &str = "widgets://first-on";

fn program() -> Option<PathBuf> {
    let shipped = crate::signin::home_dir()?.join(PROGRAM);
    if cfg!(debug_assertions) && !shipped.is_file() {
        let built = concat!(
            env!("CARGO_MANIFEST_DIR"),
            r"\..\..\vendor\smooth\target\release\smooth.exe"
        );
        return Some(PathBuf::from(built));
    }
    Some(shipped)
}

fn desktop() -> Result<Desktop, String> {
    let program = program().ok_or("couldn't find the app's folder")?;
    Desktop::new(program).map_err(|error| error.to_string())
}

fn record(app: &AppHandle, operation: &str, detail: &str, result: &Result<(), String>) {
    let audit = app.state::<AuditService>();
    audit.record(
        operation,
        "end",
        Privilege::Standard,
        match result {
            Ok(()) => AuditOutcome::Success,
            Err(_) => AuditOutcome::Failure,
        },
        audit.hash_path(operation),
        "medium",
        match result {
            Ok(()) => detail.to_owned(),
            Err(error) => format!("{detail}: {error}"),
        },
    );
}

async fn change(
    app: AppHandle,
    operation: &'static str,
    detail: String,
    work: impl FnOnce(&Desktop) -> Result<(), core_widgets::WidgetError> + Send + 'static,
) -> Result<Status, String> {
    jobs::blocking(move || {
        let state = app.state::<WidgetState>();
        let _guard = state.busy.lock().unwrap_or_else(|held| held.into_inner());
        let desktop = desktop()?;
        let result = work(&desktop).map_err(|error| error.to_string());
        record(&app, operation, &detail, &result);
        result.map(|()| desktop.status())
    })
    .await
}

pub fn hand_over_keys() {
    if let Ok(desktop) = desktop() {
        desktop.hand_over_keys();
    }
}

pub fn help_with_keys_if_asked() {
    if std::env::args().nth(1).as_deref() == Some(core_widgets::keys::SWITCH) {
        std::process::exit(desktop().map_or(1, Desktop::help_with_keys));
    }
}

pub fn take_over(app: &AppHandle, first: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<WidgetState>();
        let _guard = state.busy.lock().unwrap_or_else(|held| held.into_inner());
        let Ok(desktop) = desktop() else { return };
        let cache = crate::data_dir(&app).join("widgets");
        for (operation, detail, result) in [
            (
                "widgets.replace_download",
                "Removed the downloaded Smooth; the widgets are part of the app now",
                desktop.replace_downloaded(&cache),
            ),
            (
                "widgets.update",
                "Restarted the widgets in their new version",
                desktop.bring_up_to_date(),
            ),
            (
                "widgets.autostart",
                "The widgets are on, so they come back at sign-in",
                desktop.keep_on(),
            ),
        ] {
            match result {
                Ok(false) => {}
                Ok(true) => record(&app, operation, detail, &Ok(())),
                Err(error) => record(&app, operation, detail, &Err(error.to_string())),
            }
        }
        if std::env::args().any(|arg| arg == core_system::autostart::AUTOSTART_ARG) {
            let detail = "Started the widgets after signing in";
            match desktop.come_up() {
                Ok(false) => {}
                Ok(true) => record(&app, "widgets.start", detail, &Ok(())),
                Err(error) => record(&app, "widgets.start", detail, &Err(error.to_string())),
            }
            return;
        }
        if !first {
            return;
        }
        let detail = "Turned the widgets on, as in every new installation";
        match desktop.turn_on_first() {
            Ok(false) => {}
            Ok(true) => {
                record(&app, "widgets.start", detail, &Ok(()));
                state.introduce.store(true, Ordering::SeqCst);
                let _ = app.emit(ON_EVENT, ());
            }
            Err(error) => record(&app, "widgets.start", detail, &Err(error.to_string())),
        }
    });
}

#[tauri::command]
pub fn widgets_introduce(state: tauri::State<'_, WidgetState>) -> bool {
    state.introduce.swap(false, Ordering::SeqCst)
}

#[tauri::command]
pub async fn widgets_status() -> Result<Status, String> {
    jobs::blocking(|| Ok(desktop()?.status())).await
}

#[tauri::command]
pub async fn widgets_render(
    app: AppHandle,
    dark: bool,
    accent: String,
    clock: String,
) -> Result<Value, String> {
    jobs::blocking(move || {
        let state = app.state::<WidgetState>();
        let _guard = state
            .painting
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        let folder = crate::data_dir(&app).join("widget-preview");
        let painted = desktop()?
            .render(&folder, dark, &accent, &clock)
            .map_err(|error| error.to_string())?;
        let encode = base64::engine::general_purpose::STANDARD;
        let images: Map<String, Value> = painted
            .pictures
            .into_iter()
            .map(|(name, png)| {
                let url = format!("data:image/png;base64,{}", encode.encode(png));
                (name, Value::from(url))
            })
            .collect();
        Ok(json!({ "layers": painted.layers, "images": images }))
    })
    .await
}

#[tauri::command]
pub async fn widgets_cards(
    app: AppHandle,
    dark: bool,
    accent: String,
    clock: String,
    cards: Vec<Value>,
) -> Result<Value, String> {
    jobs::blocking(move || {
        let state = app.state::<WidgetState>();
        let _guard = state
            .painting
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        let folder = crate::data_dir(&app).join("widget-cards");
        let painted = desktop()?
            .render_cards(&folder, dark, &accent, &clock, &cards)
            .map_err(|error| error.to_string())?;
        let encode = base64::engine::general_purpose::STANDARD;
        let mut layers = painted.layers;
        for card in layers.as_array_mut().into_iter().flatten() {
            let png = card
                .get("file")
                .and_then(Value::as_str)
                .and_then(|name| painted.pictures.get(name));
            if let (Some(png), Some(card)) = (png.cloned(), card.as_object_mut()) {
                card.remove("file");
                let url = format!("data:image/png;base64,{}", encode.encode(png));
                card.insert("image".to_owned(), Value::from(url));
            }
        }
        Ok(layers)
    })
    .await
}

#[tauri::command]
pub async fn widgets_choose_picture() -> Result<Option<String>, String> {
    jobs::blocking(|| core_widgets::picture::choose().map_err(|error| error.to_string())).await
}

#[tauri::command]
pub async fn widgets_arrange() -> Result<(), String> {
    jobs::blocking(|| desktop()?.arrange().map_err(|error| error.to_string())).await
}

#[tauri::command]
pub async fn widgets_try_island(what: String) -> Result<(), String> {
    jobs::blocking(move || {
        desktop()?
            .try_island(&what)
            .map_err(|error| error.to_string())
    })
    .await
}

#[tauri::command]
pub async fn widgets_start(app: AppHandle, trial: bool) -> Result<Status, String> {
    let (operation, detail, mode) = if trial {
        (
            "widgets.try",
            "Started the widgets beside the taskbar",
            Mode::Trial,
        )
    } else {
        (
            "widgets.start",
            "Started the widgets in place of the taskbar; they come back at sign-in unless that is switched off",
            Mode::Full,
        )
    };
    change(app, operation, detail.to_owned(), move |desktop| {
        desktop.turn_on(mode)
    })
    .await
}

#[tauri::command]
pub async fn widgets_stop(app: AppHandle) -> Result<Status, String> {
    let detail = "Stopped the widgets and restored the taskbar";
    change(app, "widgets.stop", detail.to_owned(), Desktop::turn_off).await
}

#[tauri::command]
pub async fn widgets_repair(app: AppHandle) -> Result<Status, String> {
    let detail = "Replaced a settings file that couldn't be read; the old one is kept";
    change(app, "widgets.repair", detail.to_owned(), Desktop::repair).await
}

#[tauri::command]
pub async fn widgets_configure(
    app: AppHandle,
    patch: Map<String, Value>,
) -> Result<Status, String> {
    let names: Vec<&str> = patch.keys().map(String::as_str).collect();
    let detail = format!("Changed widget settings: {}", names.join(", "));
    let waits = patch.contains_key("desktopIconsAfter");
    let done = change(app.clone(), "widgets.configure", detail, move |desktop| {
        desktop.configure(&patch)
    })
    .await;
    if waits {
        crate::idle::sync(&app);
    }
    done
}

pub fn idle_after() -> u32 {
    desktop().map_or(30, |desktop| desktop.idle_after())
}

#[tauri::command]
pub async fn widgets_autostart(app: AppHandle, enabled: bool) -> Result<Status, String> {
    let detail = format!("Start with Windows: {}", if enabled { "on" } else { "off" });
    change(app, "widgets.autostart", detail, move |desktop| {
        desktop.set_start_with_windows(enabled)
    })
    .await
}

fn programs_path(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("programs.json")
}

fn note_programs(app: &AppHandle) -> Result<Vec<Listed>, String> {
    let state = app.state::<WidgetState>();
    let mut known = state
        .programs
        .lock()
        .unwrap_or_else(|held| held.into_inner());
    let path = programs_path(app);
    if known.is_none() {
        *known = Some(crate::store::read(&path).ok().flatten().unwrap_or_default());
    }
    let known = known.get_or_insert_default();
    let open = programs::open();
    if programs::remember(known, &open) {
        crate::store::write(&path, known).map_err(|error| error.to_string())?;
    }
    Ok(programs::list(known, &open))
}

pub fn watch_programs(app: &AppHandle) {
    const EVERY: std::time::Duration = std::time::Duration::from_secs(20);
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            if let Err(error) = note_programs(&app) {
                tracing::debug!(%error, "could not note the open programs");
            }
            std::thread::sleep(EVERY);
        }
    });
}

#[tauri::command]
pub async fn widgets_programs(app: AppHandle) -> Result<Vec<Listed>, String> {
    jobs::blocking(move || note_programs(&app)).await
}

#[tauri::command]
pub async fn widgets_windows_apps() -> Result<Vec<Listed>, String> {
    jobs::blocking(|| {
        Ok(programs::list(
            &core_widgets::windows_apps::installed(),
            &programs::open(),
        ))
    })
    .await
}

#[tauri::command]
pub async fn widgets_forget_program(app: AppHandle, file: String) -> Result<Vec<Listed>, String> {
    jobs::blocking(move || {
        {
            let state = app.state::<WidgetState>();
            let mut known = state
                .programs
                .lock()
                .unwrap_or_else(|held| held.into_inner());
            if let Some(known) = known.as_mut() {
                known.retain(|program| program.file != file);
                crate::store::write(&programs_path(&app), known)
                    .map_err(|error| error.to_string())?;
            }
        }
        note_programs(&app)
    })
    .await
}

#[tauri::command]
pub async fn widgets_towns(name: String) -> Result<Vec<core_widgets::towns::Town>, String> {
    jobs::blocking(move || core_widgets::towns::find(&name).map_err(|error| error.to_string()))
        .await
}

#[tauri::command]
pub async fn widgets_open_settings() -> Result<(), String> {
    jobs::blocking(|| {
        desktop()?
            .open_settings()
            .map_err(|error| error.to_string())
    })
    .await
}
