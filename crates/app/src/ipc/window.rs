// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use core_system::os;
use tauri::State;
use tauri::Theme;
use tauri::WebviewWindow;
use tauri::window::{Effect, EffectsBuilder};

use crate::settings::SettingsStore;

pub fn apply_backdrop(window: &WebviewWindow, backdrop: &str, mode: &str) -> &'static str {
    let theme = match mode {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    };
    if let Err(error) = window.set_theme(theme) {
        tracing::debug!(%error, "could not set the window theme");
    }
    let applied = os::supported_backdrop(backdrop, os::windows_build());
    let effects = (applied == "mica").then(|| {
        EffectsBuilder::new()
            .effect(match mode {
                "light" => Effect::MicaLight,
                "dark" => Effect::MicaDark,
                _ => Effect::Mica,
            })
            .build()
    });
    if let Err(error) = window.set_effects(effects) {
        tracing::warn!(%error, backdrop = applied, "could not apply window backdrop");
        return "none";
    }
    applied
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wallpaper {
    image: Option<String>,
    color: Option<String>,
}

#[tauri::command]
pub async fn window_wallpaper() -> Wallpaper {
    tauri::async_runtime::spawn_blocking(read_wallpaper)
        .await
        .unwrap_or(Wallpaper {
            image: None,
            color: None,
        })
}

fn read_wallpaper() -> Wallpaper {
    use base64::Engine as _;
    let transcoded = std::env::var_os("APPDATA").map(|appdata| {
        std::path::PathBuf::from(appdata).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")
    });
    let registry =
        desktop_value(r"Control Panel\Desktop", "WallPaper").map(std::path::PathBuf::from);
    let image = [transcoded, registry]
        .into_iter()
        .flatten()
        .filter(|path| {
            std::fs::metadata(path)
                .is_ok_and(|meta| meta.is_file() && meta.len() > 0 && meta.len() < 40 * 1024 * 1024)
        })
        .find_map(|path| std::fs::read(path).ok())
        .and_then(|bytes| {
            let mime = image_mime(&bytes)?;
            let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
            Some(format!("data:{mime};base64,{encoded}"))
        });
    let color = desktop_value(r"Control Panel\Colors", "Background").and_then(|value| {
        let parts: Vec<u8> = value
            .split_whitespace()
            .filter_map(|part| part.parse().ok())
            .collect();
        (parts.len() == 3).then(|| format!("rgb({}, {}, {})", parts[0], parts[1], parts[2]))
    });
    Wallpaper { image, color }
}

fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

fn desktop_value(key: &str, name: &str) -> Option<String> {
    os::current_user_string(key, name)
}

#[tauri::command]
pub fn window_apply_backdrop(
    window: WebviewWindow,
    store: State<'_, SettingsStore>,
    resolved_mode: String,
    backdrop: Option<String>,
    mode: Option<String>,
) -> &'static str {
    let settings = store.get();
    let backdrop = backdrop.unwrap_or(settings.backdrop);
    let mode = mode.unwrap_or(settings.mode);
    let mode = if mode == "system" {
        "system"
    } else {
        resolved_mode.as_str()
    };
    apply_backdrop(&window, &backdrop, mode)
}

pub fn set_memory_target(app: &tauri::AppHandle, normal: bool) {
    use tauri::Manager;
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let result = window.with_webview(move |webview| {
        #[cfg(windows)]
        {
            use webview2_com::Microsoft::Web::WebView2::Win32::{
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
            };
            use windows::core::Interface;
            let level = if normal {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            };
            let result = unsafe {
                webview
                    .controller()
                    .CoreWebView2()
                    .and_then(|core| core.cast::<ICoreWebView2_19>())
                    .and_then(|core| core.SetMemoryUsageTargetLevel(level))
            };
            if let Err(error) = result {
                tracing::debug!(%error, "the memory target could not be set");
            }
        }
        #[cfg(not(windows))]
        let _ = webview;
    });
    if let Err(error) = result {
        tracing::debug!(%error, "no webview to set a memory target for");
    }
}

#[cfg(test)]
mod tests {
    use super::image_mime;

    #[test]
    fn sniffs_wallpaper_types() {
        assert_eq!(image_mime(&[0xFF, 0xD8, 0xFF]), Some("image/jpeg"));
        assert_eq!(image_mime(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(image_mime(b"RIFF\0\0\0\0WEBPVP8"), Some("image/webp"));
        assert_eq!(image_mime(b"hello"), None);
    }
}
