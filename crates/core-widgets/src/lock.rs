// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Picture,
    Spotlight,
    Slideshow,
    Managed,
}

fn source_for(managed: bool, spotlight: bool, slideshow: bool) -> Source {
    match (managed, spotlight, slideshow) {
        (true, ..) => Source::Managed,
        (_, true, _) => Source::Spotlight,
        (_, _, true) => Source::Slideshow,
        _ => Source::Picture,
    }
}

#[cfg(windows)]
pub fn source() -> Source {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    const CURRENT: &str = r"Software\Microsoft\Windows\CurrentVersion";
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\Personalization";
    let is_on = |root, key: &str, name: &str| {
        RegKey::predef(root)
            .open_subkey(key)
            .and_then(|key| key.get_value::<u32, _>(name))
            .is_ok_and(|on| on == 1)
    };
    let names_a_file = |key: &str, name: &str| {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(key)
            .and_then(|key| key.get_value::<String, _>(name))
            .is_ok_and(|file| !file.is_empty())
    };
    source_for(
        is_on(HKEY_LOCAL_MACHINE, POLICY, "NoChangingLockScreen")
            || names_a_file(POLICY, "LockScreenImage")
            || names_a_file(
                &format!(r"{CURRENT}\PersonalizationCSP"),
                "LockScreenImagePath",
            ),
        is_on(
            HKEY_CURRENT_USER,
            &format!(r"{CURRENT}\ContentDeliveryManager"),
            "RotatingLockScreenEnabled",
        ),
        is_on(
            HKEY_CURRENT_USER,
            &format!(r"{CURRENT}\Lock Screen"),
            "SlideshowEnabled",
        ),
    )
}

#[cfg(not(windows))]
pub fn source() -> Source {
    source_for(false, false, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_has_the_last_word_is_named() {
        assert_eq!(source_for(false, false, false), Source::Picture);
        assert_eq!(source_for(false, true, true), Source::Spotlight);
        assert_eq!(source_for(false, false, true), Source::Slideshow);
        assert_eq!(source_for(true, true, false), Source::Managed);
    }
}
