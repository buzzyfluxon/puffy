// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::settings::{SettingsPatch, SettingsStore};

const MENU_OPEN: &str = "tray-open";
const MENU_CLOSE_TO_TRAY: &str = "tray-close-to-tray";
const MENU_QUIT: &str = "tray-quit";

static HINT_SHOWN: AtomicBool = AtomicBool::new(false);

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn close_to_tray(app: &AppHandle) -> bool {
    app.try_state::<SettingsStore>()
        .is_some_and(|store| store.get().close_to_tray)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(
        app,
        MENU_OPEN,
        "Open Puffy",
        true,
        None::<&str>,
    )?;
    let toggle = CheckMenuItem::with_id(
        app,
        MENU_CLOSE_TO_TRAY,
        "Close to tray",
        true,
        close_to_tray(app),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &separator,
            &toggle,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Puffy")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            MENU_OPEN => show_main_window(app),
            MENU_CLOSE_TO_TRAY => {
                if let Some(store) = app.try_state::<SettingsStore>() {
                    let next = !store.get().close_to_tray;
                    let _ = store.update(SettingsPatch {
                        close_to_tray: Some(next),
                        ..Default::default()
                    });
                    let _ = toggle.set_checked(next);
                }
            }
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn keep_visible() {
    std::thread::spawn(|| {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        for _ in 0..10 {
            std::thread::sleep(std::time::Duration::from_millis(1_500));
            match core_system::tray_visibility::promote_once(&exe) {
                Ok(core_system::tray_visibility::Promotion::NotRegistered) => continue,
                Ok(core_system::tray_visibility::Promotion::Promoted) => {
                    tracing::info!("tray icon shown on the taskbar");
                    return;
                }
                Ok(core_system::tray_visibility::Promotion::UserChoiceKept) => return,
                Err(error) => {
                    tracing::warn!(%error, "could not update tray icon visibility");
                    return;
                }
            }
        }
    });
}

pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    if window.label() != "main" {
        return;
    }
    let app = window.app_handle();
    if !close_to_tray(app) {
        app.exit(0);
        return;
    }
    api.prevent_close();
    let _ = window.hide();
    if !HINT_SHOWN.swap(true, Ordering::Relaxed) {
        let _ = app
            .notification()
            .builder()
            .title("Still running in the background")
            .body("Puffy is in the notification area. Turn off Close to tray in Settings to quit when you close the window.")
            .show();
    }
}
