// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use core_metrics::providers::DiskProvider;
use core_metrics::providers::disk::SystemDiskProvider;
use core_metrics::providers::smart;
use core_metrics::unix_ms_now;
use core_model::{DiskInfo, HistoryRange};
use core_storage::{HistoryPoint, TelemetryStore};
use serde::Serialize;
use tauri::State;

use crate::audit::AuditService;
use crate::settings::{AppSettings, SettingsPatch, SettingsStore};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyInfo {
    pub version: &'static str,
    pub platform: &'static str,
}

#[tauri::command]
pub fn app_ready() -> ReadyInfo {
    ReadyInfo {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
    }
}

#[tauri::command]
pub fn get_settings(store: State<'_, SettingsStore>) -> AppSettings {
    store.get()
}

#[tauri::command]
pub async fn update_settings(
    store: State<'_, SettingsStore>,
    audit: State<'_, AuditService>,
    patch: SettingsPatch,
) -> Result<AppSettings, String> {
    if patch.start_with_windows.is_some() || patch.always_start_as_admin.is_some() {
        let saved = store.get();
        crate::signin::apply(
            &audit,
            patch.start_with_windows.unwrap_or(saved.start_with_windows),
            patch
                .always_start_as_admin
                .unwrap_or(saved.always_start_as_admin),
        )
        .map_err(|error| format!("Couldn't change how the app starts at sign-in: {error}"))?;
    }
    store.update(patch).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_history(
    app: tauri::AppHandle,
    range: HistoryRange,
) -> Result<Vec<HistoryPoint>, String> {
    let path = crate::data_dir(&app).join("telemetry.sqlite3");
    let store = TelemetryStore::open(&path).map_err(|error| error.to_string())?;
    store
        .history(range, unix_ms_now())
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_disks() -> Vec<DiskInfo> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut disks = SystemDiskProvider::new().list();
        smart::enrich(&mut disks);
        disks
    })
    .await
    .unwrap_or_default()
}
