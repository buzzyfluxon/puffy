// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::{Path, PathBuf};

pub const APP_EXE: &str = "windows-all-in-one-utility.exe";
pub const WIDGETS_EXE: &str = "utility-widgets.exe";
pub const UNINSTALLER_EXE: &str = "utility-uninstaller.exe";
pub const SETUP_UNINSTALLER: &str = "uninstall.exe";
const PORTABLE_FLAG: &str = "portable.flag";
pub const DATA_FOLDER: &str = "data";

const PROGRAMS: [&str; 10] = [
    APP_EXE,
    "windows-all-in-one-utility.old.exe",
    "windows-all-in-one-utility.update.exe",
    "utility-updater.exe",
    "utility-updater.old.exe",
    WIDGETS_EXE,
    "utility-widgets.old.exe",
    UNINSTALLER_EXE,
    "utility-uninstaller.old.exe",
    SETUP_UNINSTALLER,
];
const PAPERS: [&str; 8] = [
    PORTABLE_FLAG,
    "LICENSE.txt",
    "THIRD-PARTY-NOTICES.txt",
    "README.txt",
    "WIDGETS-LICENSE.txt",
    "WIDGETS-README.txt",
    "app.ico",
    "SHA256SUMS",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Installed,
    Portable,
}

pub fn kind_of(folder: &Path) -> Option<Kind> {
    if folder.join(SETUP_UNINSTALLER).is_file() {
        Some(Kind::Installed)
    } else if folder.join(PORTABLE_FLAG).is_file() {
        Some(Kind::Portable)
    } else {
        None
    }
}

pub fn files_in(folder: &Path) -> Vec<PathBuf> {
    PROGRAMS
        .iter()
        .chain(PAPERS.iter().rev())
        .map(|name| folder.join(name))
        .filter(|path| path.is_file())
        .collect()
}

pub fn is_in(folder: &Path, command: &str) -> bool {
    let folder = folder.to_string_lossy().to_lowercase();
    let folder = folder.trim_end_matches('\\');
    let command = command.trim_start().trim_start_matches('"').to_lowercase();
    !folder.is_empty()
        && command
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn folder(name: &str, files: &[&str]) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("utility-uninstaller-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for file in files {
            std::fs::write(folder.join(file), "x").unwrap();
        }
        folder
    }

    #[test]
    fn a_folder_without_the_marks_is_never_touched() {
        let build = folder("build", &[APP_EXE, WIDGETS_EXE]);
        assert_eq!(kind_of(&build), None);
        std::fs::write(build.join(PORTABLE_FLAG), "").unwrap();
        assert_eq!(kind_of(&build), Some(Kind::Portable));
        std::fs::write(build.join(SETUP_UNINSTALLER), "").unwrap();
        assert_eq!(kind_of(&build), Some(Kind::Installed));
        std::fs::remove_dir_all(build).unwrap();
    }

    #[test]
    fn only_files_of_the_app_are_found() {
        let mine = folder(
            "mine",
            &[
                APP_EXE,
                PORTABLE_FLAG,
                "holiday.jpg",
                "other.exe",
                "notes.txt",
            ],
        );
        std::fs::create_dir(mine.join(DATA_FOLDER)).unwrap();
        std::fs::create_dir(mine.join("README.txt")).unwrap();
        let found = files_in(&mine);
        assert_eq!(found, [mine.join(APP_EXE), mine.join(PORTABLE_FLAG)]);
        std::fs::remove_dir_all(mine).unwrap();
    }

    #[test]
    fn knows_its_own_commands_from_those_of_another_copy() {
        let mine = Path::new(r"C:\Tools\Utility");
        assert!(is_in(mine, r#""c:\tools\utility\app.exe" --autostart"#));
        assert!(is_in(mine, r"C:\Tools\Utility\app.exe"));
        assert!(!is_in(mine, r#""C:\Tools\Utility 2\app.exe" --autostart"#));
        assert!(!is_in(mine, r"C:\Users\a\Programs\app.exe"));
        assert!(!is_in(Path::new(""), r"C:\x.exe"));
    }
}
