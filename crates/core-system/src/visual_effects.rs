// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualEffect {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualEffectsState {
    pub mode: u32,
    pub effects: Vec<VisualEffect>,
    pub restorable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Original {
    mode: Option<u32>,
    effects: BTreeMap<String, Option<u32>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    WindowAnimation,
    ClientAnimation,
    Menus,
    ComboBoxes,
    ListBoxes,
    Tooltips,
    DragFull,
    FontSmoothing,
}

#[derive(Clone, Copy)]
enum Source {
    System(Setting),
    Explorer { value: &'static str },
    ExplorerInverted { value: &'static str },
    Personalize { value: &'static str },
    Dwm { value: &'static str },
}

struct EffectDef {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    source: Source,
}

const DWM: &str = r"Software\Microsoft\Windows\DWM";
const EXPLORER_ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const VISUAL_EFFECTS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

const EFFECTS: &[EffectDef] = &[
    EffectDef {
        id: "animate-windows",
        label: "Animate windows when minimizing and maximizing",
        description: "The classic minimize/maximize animation.",
        source: Source::System(Setting::WindowAnimation),
    },
    EffectDef {
        id: "animate-controls",
        label: "Animate controls and elements inside windows",
        description: "Fades and slides inside dialogs and menus.",
        source: Source::System(Setting::ClientAnimation),
    },
    EffectDef {
        id: "fade-menus",
        label: "Fade or slide menus into view",
        description: "Menus slide or fade in instead of appearing instantly.",
        source: Source::System(Setting::Menus),
    },
    EffectDef {
        id: "slide-combo",
        label: "Slide open combo boxes",
        description: "Drop-down lists slide open.",
        source: Source::System(Setting::ComboBoxes),
    },
    EffectDef {
        id: "smooth-scroll",
        label: "Smooth-scroll list boxes",
        description: "Scrolls lists smoothly instead of jumping.",
        source: Source::System(Setting::ListBoxes),
    },
    EffectDef {
        id: "fade-tooltips",
        label: "Fade or slide ToolTips into view",
        description: "Tooltips fade in.",
        source: Source::System(Setting::Tooltips),
    },
    EffectDef {
        id: "drag-full-windows",
        label: "Show window contents while dragging",
        description: "Windows show their content while you move them.",
        source: Source::System(Setting::DragFull),
    },
    EffectDef {
        id: "font-smoothing",
        label: "Smooth edges of screen fonts",
        description: "ClearType anti-aliasing for text.",
        source: Source::System(Setting::FontSmoothing),
    },
    EffectDef {
        id: "thumbnails",
        label: "Show thumbnails instead of icons",
        description: "Files show a preview thumbnail when possible.",
        source: Source::ExplorerInverted { value: "IconsOnly" },
    },
    EffectDef {
        id: "icon-label-shadows",
        label: "Use drop shadows for icon labels on the desktop",
        description: "Desktop labels get a shadow for readability.",
        source: Source::Explorer {
            value: "ListviewShadow",
        },
    },
    EffectDef {
        id: "peek",
        label: "Enable Peek",
        description: "Preview windows by hovering the taskbar.",
        source: Source::Dwm {
            value: "EnableAeroPeek",
        },
    },
    EffectDef {
        id: "taskbar-animations",
        label: "Animations in the taskbar",
        description: "Taskbar buttons animate when they change.",
        source: Source::Explorer {
            value: "TaskbarAnimations",
        },
    },
    EffectDef {
        id: "transparency",
        label: "Transparency effects",
        description: "Acrylic and translucent surfaces across Windows.",
        source: Source::Personalize {
            value: "EnableTransparency",
        },
    },
];

pub fn read() -> VisualEffectsState {
    #[cfg(windows)]
    {
        registry::read()
    }
    #[cfg(not(windows))]
    {
        VisualEffectsState {
            mode: 0,
            effects: Vec::new(),
            restorable: false,
        }
    }
}

pub fn set_mode(mode: u32) -> Result<VisualEffectsState, String> {
    #[cfg(windows)]
    {
        registry::set_mode(mode)?;
        Ok(read())
    }
    #[cfg(not(windows))]
    {
        let _ = mode;
        Err("visual effects are only supported on Windows".to_owned())
    }
}

pub fn original() -> Original {
    #[cfg(windows)]
    {
        registry::original()
    }
    #[cfg(not(windows))]
    {
        Original {
            mode: None,
            effects: BTreeMap::new(),
        }
    }
}

pub fn restore(original: &Original) -> Result<VisualEffectsState, String> {
    #[cfg(windows)]
    {
        registry::restore(original)?;
        Ok(read())
    }
    #[cfg(not(windows))]
    {
        let _ = original;
        Err("visual effects are only supported on Windows".to_owned())
    }
}

pub fn set_effect(id: &str, enabled: bool) -> Result<VisualEffectsState, String> {
    #[cfg(windows)]
    {
        registry::set_effect(id, enabled)?;
        Ok(read())
    }
    #[cfg(not(windows))]
    {
        let _ = (id, enabled);
        Err("visual effects are only supported on Windows".to_owned())
    }
}

#[cfg(windows)]
mod registry {
    use super::{
        DWM, EFFECTS, EXPLORER_ADVANCED, EffectDef, Original, PERSONALIZE, Setting, Source,
        VISUAL_EFFECTS, VisualEffect, VisualEffectsState,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    fn user() -> RegKey {
        RegKey::predef(HKEY_CURRENT_USER)
    }

    fn read_dword(path: &str, name: &str) -> Option<u32> {
        user()
            .open_subkey(path)
            .ok()?
            .get_value::<u32, _>(name)
            .ok()
    }

    fn write_dword(path: &str, name: &str, value: Option<u32>) -> Result<(), String> {
        let result = match value {
            Some(value) => user()
                .create_subkey(path)
                .and_then(|(key, _)| key.set_value(name, &value)),
            None => match user().open_subkey_with_flags(path, winreg::enums::KEY_WRITE) {
                Ok(key) => key.delete_value(name),
                Err(error) => Err(error),
            },
        };
        match result {
            Err(error) if value.is_some() || error.kind() != std::io::ErrorKind::NotFound => {
                Err(error.to_string())
            }
            _ => Ok(()),
        }
    }


    fn ask(action: u32) -> Option<bool> {
        let mut on = 0i32;
        let ok = unsafe { SystemParametersInfoW(action, 0, (&raw mut on).cast(), 0) };
        (ok != 0).then_some(on != 0)
    }

    fn tell(action: u32, number: u32, pointer: *mut core::ffi::c_void) -> Result<(), String> {
        let ok = unsafe {
            SystemParametersInfoW(
                action,
                number,
                pointer,
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            )
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error().to_string())
        }
    }

    fn animation(enabled: i32) -> ANIMATIONINFO {
        ANIMATIONINFO {
            cbSize: size_of::<ANIMATIONINFO>() as u32,
            iMinAnimate: enabled,
        }
    }

    fn read_setting(setting: Setting) -> Option<bool> {
        let shown = || ask(SPI_GETUIEFFECTS).unwrap_or(true);
        match setting {
            Setting::WindowAnimation => {
                let mut info = animation(0);
                let ok = unsafe {
                    SystemParametersInfoW(SPI_GETANIMATION, info.cbSize, (&raw mut info).cast(), 0)
                };
                (ok != 0).then_some(info.iMinAnimate != 0)
            }
            Setting::DragFull => ask(SPI_GETDRAGFULLWINDOWS),
            Setting::FontSmoothing => ask(SPI_GETFONTSMOOTHING),
            Setting::ClientAnimation => ask(SPI_GETCLIENTAREAANIMATION),
            Setting::Menus => ask(SPI_GETMENUANIMATION).map(|on| on && shown()),
            Setting::ComboBoxes => ask(SPI_GETCOMBOBOXANIMATION).map(|on| on && shown()),
            Setting::ListBoxes => ask(SPI_GETLISTBOXSMOOTHSCROLLING).map(|on| on && shown()),
            Setting::Tooltips => ask(SPI_GETTOOLTIPANIMATION).map(|on| on && shown()),
        }
    }

    fn write_setting(setting: Setting, enabled: bool) -> Result<(), String> {
        let number = u32::from(enabled);
        let yes = std::ptr::without_provenance_mut::<core::ffi::c_void>(number as usize);
        let effects = |actions: &[u32]| {
            if enabled && ask(SPI_GETUIEFFECTS) == Some(false) {
                let on = std::ptr::without_provenance_mut(1);
                tell(SPI_SETUIEFFECTS, 0, on)?;
            }
            actions.iter().try_for_each(|action| tell(*action, 0, yes))
        };
        match setting {
            Setting::WindowAnimation => {
                let mut info = animation(number as i32);
                tell(SPI_SETANIMATION, info.cbSize, (&raw mut info).cast())
            }
            Setting::DragFull => tell(SPI_SETDRAGFULLWINDOWS, number, std::ptr::null_mut()),
            Setting::FontSmoothing => tell(SPI_SETFONTSMOOTHING, number, std::ptr::null_mut()),
            Setting::ClientAnimation => tell(SPI_SETCLIENTAREAANIMATION, 0, yes),
            Setting::Menus => effects(&[SPI_SETMENUANIMATION, SPI_SETMENUFADE]),
            Setting::ComboBoxes => effects(&[SPI_SETCOMBOBOXANIMATION]),
            Setting::ListBoxes => effects(&[SPI_SETLISTBOXSMOOTHSCROLLING]),
            Setting::Tooltips => effects(&[SPI_SETTOOLTIPANIMATION, SPI_SETTOOLTIPFADE]),
        }
    }


    fn raw(effect: &EffectDef) -> Option<u32> {
        match effect.source {
            Source::System(setting) => read_setting(setting).map(u32::from),
            Source::Explorer { value } | Source::ExplorerInverted { value } => {
                read_dword(EXPLORER_ADVANCED, value)
            }
            Source::Personalize { value } => read_dword(PERSONALIZE, value),
            Source::Dwm { value } => read_dword(DWM, value),
        }
    }

    fn write_raw(effect: &EffectDef, value: Option<u32>) -> Result<(), String> {
        match effect.source {
            Source::System(setting) => {
                value.map_or(Ok(()), |value| write_setting(setting, value != 0))
            }
            Source::Explorer { value: name } | Source::ExplorerInverted { value: name } => {
                write_dword(EXPLORER_ADVANCED, name, value)
            }
            Source::Personalize { value: name } => write_dword(PERSONALIZE, name, value),
            Source::Dwm { value: name } => write_dword(DWM, name, value),
        }
    }

    fn is_enabled(effect: &EffectDef) -> bool {
        let raw = raw(effect);
        match effect.source {
            Source::Explorer { .. } => raw == Some(1),
            Source::ExplorerInverted { .. } => raw.unwrap_or(0) == 0,
            Source::System(_) | Source::Personalize { .. } | Source::Dwm { .. } => {
                raw.unwrap_or(1) != 0
            }
        }
    }

    fn write_effect(effect: &EffectDef, enabled: bool) -> Result<(), String> {
        let inverted = matches!(effect.source, Source::ExplorerInverted { .. });
        write_raw(effect, Some(u32::from(enabled != inverted)))
    }

    pub fn read() -> VisualEffectsState {
        VisualEffectsState {
            mode: read_dword(VISUAL_EFFECTS, "VisualFXSetting").unwrap_or(0),
            effects: EFFECTS
                .iter()
                .map(|effect| VisualEffect {
                    id: effect.id,
                    label: effect.label,
                    description: effect.description,
                    enabled: is_enabled(effect),
                })
                .collect(),
            restorable: false,
        }
    }

    pub fn original() -> Original {
        Original {
            mode: read_dword(VISUAL_EFFECTS, "VisualFXSetting"),
            effects: EFFECTS
                .iter()
                .map(|effect| (effect.id.to_owned(), raw(effect)))
                .collect(),
        }
    }

    pub fn restore(original: &Original) -> Result<(), String> {
        let result = all(|effect| match original.effects.get(effect.id) {
            Some(value) => write_raw(effect, *value),
            None => Ok(()),
        });
        write_dword(VISUAL_EFFECTS, "VisualFXSetting", original.mode)?;
        broadcast();
        result
    }

    fn all(change: impl Fn(&EffectDef) -> Result<(), String>) -> Result<(), String> {
        let refused: Vec<&str> = EFFECTS
            .iter()
            .filter(|effect| change(effect).is_err())
            .map(|effect| effect.label)
            .collect();
        if refused.is_empty() {
            Ok(())
        } else {
            Err(format!("Windows refused to change: {}", refused.join(", ")))
        }
    }

    pub fn set_effect(id: &str, enabled: bool) -> Result<(), String> {
        let effect = EFFECTS
            .iter()
            .find(|effect| effect.id == id)
            .ok_or_else(|| format!("unknown visual effect: {id}"))?;
        write_effect(effect, enabled)?;
        write_dword(VISUAL_EFFECTS, "VisualFXSetting", Some(3))?;
        broadcast();
        Ok(())
    }

    pub fn set_mode(mode: u32) -> Result<(), String> {
        let result = match mode {
            0 | 1 => all(|effect| write_effect(effect, true)),
            2 => all(|effect| write_effect(effect, false)),
            _ => Ok(()),
        };
        let mode = mode.min(3);
        write_dword(VISUAL_EFFECTS, "VisualFXSetting", Some(mode))?;
        broadcast();
        result
    }

    fn broadcast() {
        let setting: Vec<u16> = "VisualEffects\0".encode_utf16().collect();
        let mut result = 0usize;
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                setting.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                200,
                &mut result,
            );
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn windows_knows_every_setting() {
            for effect in EFFECTS {
                if let Source::System(setting) = effect.source {
                    assert!(read_setting(setting).is_some(), "{setting:?}");
                }
            }
        }

        #[test]
        fn what_is_noted_covers_every_effect() {
            let original = original();
            assert_eq!(original.effects.len(), EFFECTS.len());
            let text = serde_json::to_string(&original).unwrap();
            assert_eq!(serde_json::from_str::<Original>(&text).unwrap(), original);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_ids_are_unique_and_documented() {
        let mut ids = std::collections::HashSet::new();
        for effect in EFFECTS {
            assert!(ids.insert(effect.id));
            assert!(!effect.label.is_empty());
            assert!(!effect.description.is_empty());
        }
    }

    #[test]
    fn reading_never_panics() {
        let state = read();
        if cfg!(windows) {
            assert_eq!(state.effects.len(), EFFECTS.len());
        }
    }
}
