// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg(windows)]

mod dialog;
mod rules;
mod steps;
mod system;

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;

use dialog::{Answer, Icon};
use rules::{APP_EXE, UNINSTALLER_EXE};

const FROM: &str = "--from";
const WAIT: &str = "--wait-pid";
const SILENT: &str = "/S";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let after = |name: &str| {
        let at = arguments.iter().position(|argument| argument == name)?;
        arguments.get(at + 1).cloned()
    };
    if let Some(folder) = after(steps::CLOSE) {
        let folder = PathBuf::from(folder);
        let ended = rules::kind_of(&folder).is_some() && steps::end_all(&folder);
        std::process::exit(i32::from(!ended));
    }
    let silent = arguments.iter().any(|argument| argument == SILENT);
    let Some(folder) = after(FROM).map(PathBuf::from) else {
        let started = own_folder().is_some_and(|folder| start_copy(&folder, silent));
        if !started {
            dialog::tell(
                &Icon::of(Path::new("")),
                "The uninstaller couldn't start",
                "Windows didn't let it copy itself to the temp folder. Nothing was changed. Close the app and delete its folder yourself, or uninstall it in Windows under Settings > Apps.",
            );
        }
        return;
    };
    if let Some(pid) = after(WAIT).and_then(|pid| pid.parse().ok()) {
        system::wait_for(pid);
    }
    let done = uninstall(&folder, silent);
    leave();
    std::process::exit(i32::from(!done));
}

fn own_folder() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(Path::to_path_buf)
}

fn start_copy(folder: &Path, silent: bool) -> bool {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let temp = std::env::temp_dir().join(format!("{TEMP_NAME}{}-{since}", std::process::id()));
    if std::fs::create_dir(&temp).is_err() {
        return false;
    }
    let copy = temp.join(UNINSTALLER_EXE);
    let copied = std::env::current_exe().and_then(|me| std::fs::copy(me, &copy));
    if copied.is_err() {
        let _ = std::fs::remove_dir_all(&temp);
        return false;
    }
    let mut command = std::process::Command::new(&copy);
    command
        .arg(FROM)
        .arg(folder)
        .args([WAIT, &std::process::id().to_string()])
        .current_dir(&temp);
    if silent {
        command.arg(SILENT);
    }
    command.spawn().is_ok()
}

const TEMP_NAME: &str = "utility-uninstall-";

fn leave() {
    let Some(folder) = own_folder() else { return };
    let Some(name) = folder.file_name().map(|name| name.to_string_lossy()) else {
        return;
    };
    let ours = name.strip_prefix(TEMP_NAME).is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == '-')
    });
    let (Some(parent), true) = (folder.parent(), ours) else {
        return;
    };
    let _ = std::env::set_current_dir(parent);
    let _ = core_system::os::hidden_command("cmd.exe")
        .args(["/D", "/C"])
        .arg(format!("ping -n 3 127.0.0.1 >nul & rd /S /Q {name}"))
        .current_dir(parent)
        .spawn();
}

fn uninstall(folder: &Path, silent: bool) -> bool {
    let app = folder.join(APP_EXE);
    let icon = Icon::of(&app);
    let Some(kind) = rules::kind_of(folder) else {
        if !silent {
            dialog::tell(
                &icon,
                "The app isn't in this folder",
                &format!(
                    "Nothing was changed. {UNINSTALLER_EXE} has to lie next to the installed or the portable app.\n\n{}",
                    folder.display()
                ),
            );
        }
        return false;
    };
    if silent {
        return steps::remove(folder, kind, false, &|_| {})
            .is_ok_and(|report| report.notes.is_empty());
    }
    let with_data = match dialog::ask(&icon, folder, kind == rules::Kind::Portable) {
        Answer::Remove { with_data } => with_data,
        Answer::Open => {
            let _ = std::process::Command::new(&app).current_dir(folder).spawn();
            return false;
        }
        Answer::Cancel => return false,
    };
    let (step, steps) = channel();
    let folder = folder.to_path_buf();
    let work = std::thread::spawn(move || {
        let result = steps::remove(&folder, kind, with_data, &|text| {
            let _ = step.send(text.to_owned());
        });
        (result, folder.exists())
    });
    dialog::progress(&icon, &steps);
    let Ok((result, folder_left)) = work.join() else {
        return false;
    };
    match result {
        Err(reason) => {
            dialog::tell(&icon, "The app wasn't uninstalled", &reason);
            false
        }
        Ok(report) => {
            let mut text = vec![
                match (with_data, kind) {
                    (true, _) => "Its settings are in the Recycle Bin.",
                    (false, rules::Kind::Portable) => "Your settings are still in its data folder.",
                    (false, _) => "Your settings are still there, in case you install it again.",
                }
                .to_owned(),
            ];
            if folder_left && report.notes.is_empty() && !with_data {
                text.push("Its folder stays, because something is still in it.".to_owned());
            }
            text.extend(report.notes);
            dialog::tell(
                &icon,
                "Puffy is uninstalled",
                &text.join("\n\n"),
            );
            true
        }
    }
}
