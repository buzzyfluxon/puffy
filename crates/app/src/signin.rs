// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::PathBuf;

use core_model::{AuditOutcome, Privilege};
use core_system::elevated_start::{ElevatedStart, REMOVE_ARG};
use core_system::{autostart, elevation};
use tauri::Manager;

use crate::audit::AuditService;
use crate::settings::{SettingsPatch, SettingsStore};

pub fn home_dir() -> Option<PathBuf> {
    if let Some(start) = ElevatedStart::current()
        && start.is_running_copy()
        && let Some(home) = start.home()
    {
        return Some(home);
    }
    std::env::current_exe().ok()?.parent().map(PathBuf::from)
}

pub fn is_enabled() -> bool {
    autostart::is_enabled() || ElevatedStart::current().is_some_and(|start| start.is_registered())
}

pub fn apply(audit: &AuditService, at_sign_in: bool, as_admin: bool) -> Result<(), String> {
    let home = home_dir().ok_or("couldn't find the app's folder")?;
    let exe = home.join("windows-all-in-one-utility.exe");
    let task = ElevatedStart::current();
    let registered = task.as_ref().is_some_and(ElevatedStart::is_registered);

    if at_sign_in && as_admin && crate::install_kind() == crate::InstallKind::Installed {
        if registered {
            return autostart::set(false, &exe);
        }
        if elevation::is_elevated()
            && let Some(task) = &task
        {
            let result = task.register(&home);
            record(audit, "signin.elevated.enable", &result);
            result?;
            return autostart::set(false, &exe);
        }
    }
    if registered && let Some(task) = &task {
        let result = task.unregister();
        record(audit, "signin.elevated.disable", &result);
        result?;
    }
    let exe = if exe.is_file() {
        exe
    } else {
        std::env::current_exe().map_err(|error| error.to_string())?
    };
    autostart::set(at_sign_in, &exe)
}

fn record(audit: &AuditService, operation: &str, result: &Result<(), String>) {
    audit.record(
        operation,
        "end",
        Privilege::Elevated,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path("sign-in task"),
        "medium",
        match result {
            Ok(()) => "Sign-in task updated".to_owned(),
            Err(error) => error.clone(),
        },
    );
}

const PUT_BACK_ARG: &str = "--before-uninstall";

fn put_back() -> bool {
    let Some(data) = crate::settings::saved_data_dir() else {
        return true;
    };
    core_color::Engine::new(core_color::System, data)
        .put_all_back()
        .is_ok()
}

pub fn before_start() {
    let Some(start) = ElevatedStart::current() else {
        return;
    };
    if std::env::args().any(|arg| arg == REMOVE_ARG) {
        let result = start.uninstall();
        std::process::exit(i32::from(result.is_err()));
    }
    if std::env::args().any(|arg| arg == PUT_BACK_ARG) {
        std::process::exit(i32::from(!put_back()));
    }
    if elevation::is_elevated()
        && crate::install_kind() == crate::InstallKind::Installed
        && let Some(home) = home_dir()
    {
        let _ = start.refresh(&home);
    }
}

pub fn reconcile(app: &tauri::AppHandle) {
    if !elevation::is_elevated() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let store = app.state::<SettingsStore>();
        let by_windows = std::env::args().any(|arg| arg == autostart::AUTOSTART_ARG);
        if !by_windows
            && let Some(start) = ElevatedStart::current()
            && start.is_registered()
            && !start.task_exists()
        {
            start.forget();
            let _ = store.update(SettingsPatch {
                start_with_windows: Some(autostart::is_enabled()),
                ..Default::default()
            });
        }
        let saved = store.get();
        if saved.start_with_windows
            && saved.always_start_as_admin
            && let Err(error) = apply(&app.state::<AuditService>(), true, true)
        {
            tracing::warn!(%error, "could not set up the elevated sign-in start");
        }
    });
}
