// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::sync::{Arc, Mutex};

use core_model::{AuditOutcome, Privilege};
use core_system::{elevation, power_plans, visual_effects};
use tauri::{AppHandle, Manager, State};

use crate::audit::AuditService;

pub struct PowerPlanState {
    pinned: Arc<Mutex<Option<String>>>,
}

impl PowerPlanState {
    pub fn new(pinned: Arc<Mutex<Option<String>>>) -> Self {
        Self { pinned }
    }
}


#[tauri::command]
pub fn visual_effects_get(app: AppHandle) -> visual_effects::VisualEffectsState {
    with_original(&app, visual_effects::read())
}

fn original_path(app: &AppHandle) -> std::path::PathBuf {
    crate::data_dir(app).join("visual-effects-original.json")
}

fn with_original(
    app: &AppHandle,
    mut state: visual_effects::VisualEffectsState,
) -> visual_effects::VisualEffectsState {
    state.restorable = original_path(app).is_file();
    state
}

async fn change_effects(
    app: AppHandle,
    detail: String,
    work: impl FnOnce() -> Result<visual_effects::VisualEffectsState, String> + Send + 'static,
) -> Result<visual_effects::VisualEffectsState, String> {
    crate::jobs::blocking(move || {
        let path = original_path(&app);
        let result = if path.is_file() {
            work()
        } else {
            crate::store::write(&path, &visual_effects::original())
                .map_err(|error| format!("couldn't save how it was, so nothing changed: {error}"))
                .and_then(|()| work())
        };
        record_effects(&app, &detail, result.as_ref().err());
        result.map(|state| with_original(&app, state))
    })
    .await
}

fn record_effects(app: &AppHandle, detail: &str, error: Option<&String>) {
    let audit = app.state::<AuditService>();
    audit.record(
        "visual_effects.set",
        "end",
        Privilege::Standard,
        if error.is_none() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path("visual effects"),
        "low",
        error.map_or(detail.to_owned(), |error| format!("{detail}: {error}")),
    );
}

#[tauri::command]
pub async fn visual_effects_restore(
    app: AppHandle,
) -> Result<visual_effects::VisualEffectsState, String> {
    crate::jobs::blocking(move || {
        let path = original_path(&app);
        let original: visual_effects::Original =
            crate::store::read(&path)?.ok_or("Nothing was changed yet.")?;
        let result = visual_effects::restore(&original);
        record_effects(&app, "Restored the original effects", result.as_ref().err());
        let state = result?;
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
        Ok(with_original(&app, state))
    })
    .await
}

#[tauri::command]
pub async fn visual_effects_mode(
    app: AppHandle,
    mode: u32,
) -> Result<visual_effects::VisualEffectsState, String> {
    let name = match mode {
        0 => "let Windows choose",
        1 => "best appearance",
        2 => "best performance",
        _ => "custom",
    };
    let work = move || visual_effects::set_mode(mode);
    change_effects(app, format!("Preset: {name}"), work).await
}

#[tauri::command]
pub async fn visual_effect_set(
    app: AppHandle,
    id: String,
    enabled: bool,
) -> Result<visual_effects::VisualEffectsState, String> {
    let detail = format!("{id}: {}", if enabled { "on" } else { "off" });
    let work = move || visual_effects::set_effect(&id, enabled);
    change_effects(app, detail, work).await
}


#[tauri::command]
pub async fn power_plans_list() -> Vec<power_plans::PowerPlan> {
    tauri::async_runtime::spawn_blocking(power_plans::list)
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn power_plan_set(app: AppHandle, guid: String) -> Result<(), String> {
    activate(app, Some(guid)).await
}

async fn activate(app: AppHandle, guid: Option<String>) -> Result<(), String> {
    crate::jobs::blocking(move || {
        if let Some(guid) = &guid {
            let result = power_plans::set_active(guid);
            let detail = "Switched the power plan".to_owned();
            audit_power(&app, "power.plan_set", guid, &result, detail);
            result?;
        }
        *app.state::<PowerPlanState>().pinned.lock().unwrap() = guid;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn power_plan_pin(app: AppHandle, guid: Option<String>) -> Result<(), String> {
    activate(app, guid).await
}

#[tauri::command]
pub fn power_plan_pinned(state: State<'_, PowerPlanState>) -> Option<String> {
    state.pinned.lock().unwrap().clone()
}

#[tauri::command]
pub async fn power_plan_add_ultimate() -> Result<(), String> {
    crate::jobs::blocking(power_plans::enable_ultimate_performance).await
}

fn power_backup_dir(app: &AppHandle) -> std::path::PathBuf {
    crate::data_dir(app).join("power-plan-backups")
}

fn audit_power(
    app: &AppHandle,
    operation: &str,
    guid: &str,
    result: &Result<(), String>,
    detail: String,
) {
    let audit = app.state::<AuditService>();
    audit.record(
        operation,
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(guid),
        "medium",
        result.clone().err().unwrap_or(detail),
    );
}

#[tauri::command]
pub async fn power_plan_remove(app: AppHandle, guid: String, name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as i64)
            .unwrap_or(0);
        let result = power_plans::remove(&guid, &name, &power_backup_dir(&app), now).map(|_| ());
        if result.is_ok() {
            let state = app.state::<PowerPlanState>();
            let mut pinned = state.pinned.lock().unwrap();
            if pinned.as_deref() == Some(guid.as_str()) {
                *pinned = None;
            }
        }
        audit_power(
            &app,
            "power.plan_remove",
            &guid,
            &result,
            format!("Removed power plan {name} (backed up)"),
        );
        result
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn power_plans_removed(app: AppHandle) -> Vec<power_plans::RemovedPlan> {
    power_plans::removed(&power_backup_dir(&app))
}

#[tauri::command]
pub async fn power_plan_restore(app: AppHandle, guid: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = power_plans::restore(&guid, &power_backup_dir(&app));
        audit_power(
            &app,
            "power.plan_restore",
            &guid,
            &result,
            "Restored a removed power plan".to_owned(),
        );
        result
    })
    .await
    .map_err(|error| error.to_string())?
}


#[tauri::command]
pub fn app_is_elevated() -> bool {
    elevation::is_elevated()
}

#[tauri::command]
pub async fn app_restart_elevated(app: AppHandle) -> Result<(), String> {
    crate::jobs::blocking(elevation::relaunch_elevated).await?;
    app.exit(0);
    Ok(())
}
