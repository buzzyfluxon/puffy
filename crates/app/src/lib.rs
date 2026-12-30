// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


pub mod audit;
mod idle;
pub mod ipc;
pub mod jobs;
pub mod keyboard;
pub mod logging;
pub mod overlay;
pub mod settings;
pub mod signin;
mod store;
pub mod telemetry;
pub mod tray;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

pub const PORTABLE_FLAG: &str = "portable.flag";

pub fn portable_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join(PORTABLE_FLAG).is_file().then(|| dir.to_path_buf())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallKind {
    Installed,
    Portable,
    Standalone,
}

pub fn install_kind() -> InstallKind {
    if portable_root().is_some() {
        return InstallKind::Portable;
    }
    let installed = signin::home_dir().is_some_and(|dir| dir.join("uninstall.exe").is_file());
    if installed {
        InstallKind::Installed
    } else {
        InstallKind::Standalone
    }
}

pub fn data_dir(app: &AppHandle) -> PathBuf {
    if let Some(root) = portable_root() {
        return root.join("data");
    }
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("windows-all-in-one-utility"))
}

pub struct AppState {
    telemetry: Mutex<Option<telemetry::Telemetry>>,
}

impl AppState {
    pub fn shutdown(&self) {
        if let Some(telemetry) = self.telemetry.lock().unwrap().take() {
            telemetry.stop();
        }
    }
}

fn apply_staged_update() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let staged = dir.join("windows-all-in-one-utility.update.exe");
    if !staged.exists() {
        return;
    }
    let old = dir.join("windows-all-in-one-utility.old.exe");
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(&exe, &old).is_ok() {
        if std::fs::rename(&staged, &exe).is_ok() {
            let _ = std::fs::remove_file(&old);
            let _ = std::process::Command::new(&exe).spawn();
            std::process::exit(0);
        }
        let _ = std::fs::rename(&old, &exe);
    }
}

fn relaunch_elevated_if_wanted() {
    if core_system::elevation::is_elevated()
        || std::env::args().any(|arg| arg == core_system::autostart::AUTOSTART_ARG)
        || !settings::always_start_as_admin_saved()
        || core_system::elevation::already_running()
    {
        return;
    }
    match core_system::elevation::relaunch_elevated() {
        Ok(()) => std::process::exit(0),
        Err(error) => eprintln!("could not restart elevated: {error}"),
    }
}

fn ignore_webview_overrides() {
    if !core_system::elevation::is_elevated() {
        return;
    }
    for name in [
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
        "WEBVIEW2_USER_DATA_FOLDER",
        "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE",
        "WEBVIEW2_CHANNEL_SEARCH_KIND",
        "WEBVIEW2_RELEASE_CHANNELS",
    ] {
        unsafe { std::env::remove_var(name) };
    }
}

pub fn run() {
    ipc::widgets::help_with_keys_if_asked();
    core_system::elevation::wait_for_relauncher(5_000);
    ignore_webview_overrides();
    signin::before_start();
    relaunch_elevated_if_wanted();
    apply_staged_update();
    let guard = logging::init();

    tauri::Builder::default()
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if argv
                .iter()
                .any(|arg| arg == core_system::autostart::AUTOSTART_ARG)
            {
                return;
            }
            tray::show_main_window(app);
        }))
        .on_window_event(tray::on_window_event)
        .plugin(tauri_plugin_notification::init())
        .plugin(overlay::shortcut_plugin())
        .setup(|app| {
            core_system::elevation::listen_to_ordinary_copies();
            let handle = app.handle().clone();
            let data = data_dir(&handle);
            let first =
                install_kind() == InstallKind::Installed && !data.join("audit.jsonl").exists();

            app.manage(settings::SettingsStore::load(&handle)?);
            app.manage(audit::AuditService::open(&data)?);
            app.manage(jobs::Jobs::new());
            app.manage(ipc::monitor::ProcessState::new());
            app.manage(ipc::maintenance::CleanerState::new());
            app.manage(ipc::maintenance::RemovedStartup::default());
            app.manage(ipc::debloat::DebloatState::new());
            let overlay_store = overlay::OverlayStore::load(&data);
            let overlay_saved = overlay_store.get();
            app.manage(overlay_store);
            let _ = overlay::register_hotkey(&handle, &overlay_saved.hotkey);
            app.manage(keyboard::KeyboardStore::load(&data));
            overlay::sync_hud(&handle);
            app.state::<keyboard::KeyboardStore>().sync(&handle);
            app.manage(ipc::updater::UpdaterState::new());
            app.manage(ipc::files::ScanState::new());
            app.manage(ipc::drivers::DriverState::new(&data));
            app.manage(ipc::programs::ProgramState::default());
            app.manage(ipc::widgets::WidgetState::default());
            ipc::widgets::take_over(&handle, first);
            ipc::widgets::hand_over_keys();
            ipc::widgets::watch_programs(&handle);
            app.manage(ipc::color::ColorState::start(&handle, &data));
            let store = app.state::<settings::SettingsStore>();

            let autostarted =
                std::env::args().any(|arg| arg == core_system::autostart::AUTOSTART_ARG);


            let registered = signin::is_enabled();
            if registered != store.get().start_with_windows {
                let _ = store.update(settings::SettingsPatch {
                    start_with_windows: Some(registered),
                    ..Default::default()
                });
            }
            signin::reconcile(&handle);
            if autostarted
                && store.get().start_minimized
                && let Some(window) = app.get_webview_window("main")
            {
                if store.get().close_to_tray {
                    let _ = window.hide();
                } else {
                    let _ = window.minimize();
                }
            }

            if let Some(window) = app.get_webview_window("main") {
                let saved = store.get();
                ipc::window::apply_backdrop(&window, &saved.backdrop, &saved.mode);
            }

            let quarantine_dir = data_dir(&handle).join("quarantine");
            std::thread::spawn(move || {
                let quarantine = core_cleaner::quarantine::Quarantine::new(quarantine_dir);
                match quarantine.purge_expired(core_cleaner::now_ms()) {
                    Ok(removed) if removed > 0 => {
                        tracing::info!(removed, "expired quarantine entries purged")
                    }
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "quarantine expiry failed"),
                }
            });

            let db_path = data.join("telemetry.sqlite3");
            match tray::create(&handle) {
                Ok(()) => tray::keep_visible(),
                Err(error) => tracing::warn!(%error, "could not create the tray icon"),
            }

            let pinned = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
            app.manage(ipc::system::PowerPlanState::new(pinned.clone()));
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(20));
                    let target = pinned.lock().unwrap().clone();
                    if let Some(guid) = target
                        && core_system::power_plans::active_guid().as_deref() != Some(guid.as_str())
                    {
                        let _ = core_system::power_plans::set_active(&guid);
                    }
                }
            });

            app.manage(AppState {
                telemetry: Mutex::new(Some(telemetry::Telemetry::start(handle, db_path))),
            });
            tracing::info!(version = env!("CARGO_PKG_VERSION"), "application started");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::commands::app_ready,
            ipc::color::display_color_state,
            ipc::color::display_color_preview,
            ipc::color::display_color_commit,
            ipc::color::display_color_keep,
            ipc::color::display_color_revert,
            ipc::color::display_color_enable,
            ipc::color::display_color_reset,
            ipc::color::display_color_preset_save,
            ipc::color::display_color_preset_rename,
            ipc::color::display_color_preset_delete,
            ipc::window::window_apply_backdrop,
            ipc::window::window_wallpaper,
            overlay::overlay_get,
            overlay::overlay_set,
            overlay::overlay_hotkeys,
            overlay::overlay_panel_toggle,
            overlay::overlay_panel_close,
            overlay::overlay_capture,
            keyboard::keyboard_get,
            keyboard::keyboard_set,
            keyboard::keyboard_watch,
            keyboard::keyboard_labels,
            keyboard::keyboard_voice,
            keyboard::keyboard_preview,
            keyboard::keyboard_state,
            overlay::overlay_screen,
            idle::overlay_idle,
            keyboard::keyboard_monitors,
            ipc::commands::get_settings,
            ipc::commands::update_settings,
            ipc::commands::get_history,
            ipc::commands::list_disks,
            ipc::maintenance::clean_plan,
            ipc::maintenance::clean_execute,
            ipc::maintenance::quarantine_list,
            ipc::maintenance::quarantine_restore,
            ipc::maintenance::quarantine_restore_many,
            ipc::maintenance::startup_list,
            ipc::maintenance::startup_set,
            ipc::maintenance::startup_delete,
            ipc::maintenance::startup_restore,
            ipc::maintenance::startup_add,
            ipc::maintenance::startup_reveal,
            ipc::maintenance::audit_list,
            ipc::drivers::drivers_last_scan,
            ipc::drivers::drivers_inventory,
            ipc::drivers::drivers_scan,
            ipc::drivers::drivers_set_ignored,
            ipc::drivers::drivers_install,
            ipc::drivers::drivers_history,
            ipc::drivers::drivers_rollback,
            ipc::drivers::drivers_backups,
            ipc::drivers::drivers_backup_create,
            ipc::drivers::drivers_backup_restore,
            ipc::drivers::drivers_backups_reveal,
            ipc::programs::programs_last,
            ipc::programs::programs_check,
            ipc::programs::programs_update,
            ipc::programs::programs_set_ignored,
            ipc::drivers::game_components,
            ipc::drivers::game_components_install,
            ipc::drivers::drivers_fix,
            ipc::drivers::drivers_restart_device,
            ipc::drivers::drivers_ghosts,
            ipc::drivers::drivers_ghosts_remove,
            ipc::drivers::drivers_display_status,
            ipc::drivers::drivers_export_report,
            ipc::widgets::widgets_introduce,
            ipc::widgets::widgets_status,
            ipc::widgets::widgets_render,
            ipc::widgets::widgets_cards,
            ipc::widgets::widgets_arrange,
            ipc::widgets::widgets_try_island,
            ipc::widgets::widgets_choose_picture,
            ipc::widgets::widgets_start,
            ipc::widgets::widgets_stop,
            ipc::widgets::widgets_configure,
            ipc::widgets::widgets_autostart,
            ipc::widgets::widgets_repair,
            ipc::widgets::widgets_open_settings,
            ipc::widgets::widgets_programs,
            ipc::widgets::widgets_windows_apps,
            ipc::widgets::widgets_forget_program,
            ipc::widgets::widgets_towns,
            ipc::debloat::debloat_list,
            ipc::debloat::debloat_applied,
            ipc::debloat::debloat_status,
            ipc::debloat::debloat_presets,
            ipc::debloat::create_restore_point,
            ipc::debloat::debloat_plan,
            ipc::debloat::debloat_apply,
            ipc::debloat::debloat_revert,
            ipc::updater::updater_check,
            ipc::updater::updater_status,
            ipc::updater::updater_set_channel,
            ipc::updater::updater_signing_configured,
            ipc::updater::updater_download,
            ipc::updater::updater_install,
            ipc::updater::updater_launch,
            ipc::updater::uninstaller_open,
            ipc::updater::updater_info,
            ipc::updater::app_restart,
            ipc::files::scan_directory,
            ipc::files::scan_shallow,
            ipc::files::scan_children,
            ipc::files::scan_cancel,
            ipc::files::delete_to_bin,
            ipc::files::reveal_path,
            ipc::files::analyze_folder,
            ipc::files::find_duplicates,
            ipc::files::delete_many_to_bin,
            ipc::files::file_open,
            ipc::files::file_properties,
            ipc::files::file_rename,
            ipc::files::open_terminal_here,
            ipc::files::shell_context_menu,
            ipc::files::known_folders,
            ipc::monitor::process_list,
            ipc::monitor::process_kill,
            ipc::monitor::process_set_priority,
            ipc::monitor::services_list,
            ipc::monitor::service_control,
            ipc::monitor::service_set_start_type,
            ipc::monitor::service_revert,
            ipc::maintenance::quarantine_purge,
            ipc::maintenance::quarantine_delete,
            ipc::system::visual_effects_get,
            ipc::system::visual_effects_mode,
            ipc::system::visual_effects_restore,
            ipc::system::visual_effect_set,
            ipc::system::power_plans_list,
            ipc::system::power_plan_set,
            ipc::system::power_plan_pin,
            ipc::system::power_plan_pinned,
            ipc::system::power_plan_add_ultimate,
            ipc::system::power_plan_remove,
            ipc::system::power_plans_removed,
            ipc::system::power_plan_restore,
            ipc::system::app_is_elevated,
            ipc::system::app_restart_elevated,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<AppState>().shutdown();
                app.state::<ipc::color::ColorState>().shutdown();
                core_metrics::providers::frames::stop_session();
            }
        });

    drop(guard);
}
