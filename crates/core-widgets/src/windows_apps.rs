// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use crate::programs::Program;

const PACKAGES: &[(&str, &str)] = &[
    ("Microsoft.ScreenSketch", "Snipping Tool"),
    ("Microsoft.Paint", "Paint"),
    ("Microsoft.Windows.Photos", "Photos"),
    ("Microsoft.WindowsStore", "Microsoft Store"),
    ("Microsoft.WindowsAlarms", "Clock"),
    ("Microsoft.WindowsCamera", "Camera"),
    ("Microsoft.ZuneMusic", "Media Player"),
    ("Microsoft.ZuneVideo", "Movies & TV"),
    ("Microsoft.WindowsSoundRecorder", "Sound Recorder"),
    ("Microsoft.MicrosoftStickyNotes", "Sticky Notes"),
    ("Microsoft.BingWeather", "Weather"),
    ("Microsoft.BingNews", "News"),
    ("Microsoft.YourPhone", "Phone Link"),
    ("Microsoft.GamingApp", "Xbox"),
    ("Microsoft.Todos", "Microsoft To Do"),
    ("Microsoft.OutlookForWindows", "Outlook"),
    ("microsoft.windowscommunicationsapps", "Mail and Calendar"),
    ("MSTeams", "Microsoft Teams"),
    ("Microsoft.Copilot", "Copilot"),
    ("Microsoft.MicrosoftOfficeHub", "Microsoft 365"),
    ("Microsoft.SecHealthUI", "Windows Security"),
    ("Microsoft.WindowsMaps", "Maps"),
    ("Microsoft.WindowsFeedbackHub", "Feedback Hub"),
    ("Microsoft.GetHelp", "Get Help"),
    ("Microsoft.Getstarted", "Tips"),
    ("MicrosoftCorporationII.QuickAssist", "Quick Assist"),
    ("Microsoft.PowerAutomateDesktop", "Power Automate"),
    ("Clipchamp.Clipchamp", "Clipchamp"),
];

const CLASSIC: &[(&str, &str, &str)] = &[
    (
        "ProgramFiles(x86)",
        r"Microsoft\Edge\Application\msedge.exe",
        "Microsoft Edge",
    ),
    (
        "ProgramFiles",
        r"Windows Media Player\wmplayer.exe",
        "Windows Media Player Legacy",
    ),
    (
        "ProgramFiles",
        r"Windows NT\Accessories\wordpad.exe",
        "WordPad",
    ),
    ("SystemRoot", r"System32\mspaint.exe", "Paint"),
    (
        "SystemRoot",
        r"System32\SnippingTool.exe",
        "Snipping Tool (classic)",
    ),
    ("SystemRoot", r"System32\charmap.exe", "Character Map"),
    ("SystemRoot", r"System32\SndVol.exe", "Volume Mixer"),
    (
        "SystemRoot",
        r"System32\mstsc.exe",
        "Remote Desktop Connection",
    ),
    (
        "SystemRoot",
        r"System32\dxdiag.exe",
        "DirectX Diagnostic Tool",
    ),
];

fn file_in(manifest: &str) -> Option<String> {
    let app = manifest.split("<Application ").nth(1)?;
    let app = app.split('>').next()?;
    let path = app.split("Executable=\"").nth(1)?.split('"').next()?;
    let file = path.rsplit(['\\', '/']).next()?.to_lowercase();
    crate::options::is_program(&file).then_some(file)
}

pub fn installed() -> Vec<Program> {
    let mut all: Vec<Program> = Vec::new();
    let classic = CLASSIC.iter().filter_map(|(variable, place, name)| {
        let path = std::path::PathBuf::from(std::env::var_os(variable)?).join(place);
        let file = path.file_name()?.to_string_lossy().to_lowercase();
        path.exists().then_some((file, *name))
    });
    for (file, name) in imp::packages().into_iter().chain(classic) {
        if !all.iter().any(|program| program.file == file) {
            all.push(Program {
                file,
                name: name.to_owned(),
            });
        }
    }
    all.sort_by_key(|program| program.name.to_lowercase());
    all
}

#[cfg(windows)]
mod imp {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    pub fn packages() -> Vec<(String, &'static str)> {
        let Ok(list) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages",
        ) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for package in list.enum_keys().flatten() {
            let Some(own) = package.split('_').next() else {
                continue;
            };
            let Some((_, name)) = super::PACKAGES
                .iter()
                .find(|(known, _)| known.eq_ignore_ascii_case(own))
            else {
                continue;
            };
            let file = list
                .open_subkey(&package)
                .and_then(|key| key.get_value::<String, _>("PackageRootFolder"))
                .ok()
                .map(|folder| std::path::Path::new(&folder).join("AppxManifest.xml"))
                .and_then(|path| std::fs::read_to_string(path).ok())
                .and_then(|manifest| super::file_in(&manifest));
            found.extend(file.map(|file| (file, *name)));
        }
        found
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn packages() -> Vec<(String, &'static str)> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_which_file_an_app_runs() {
        let paint = r#"<Package><Applications>
            <Application Id="App" Executable="PaintApp\mspaint.exe" EntryPoint="Windows.FullTrustApplication">
            <Application Id="Other" Executable="other.exe">"#;
        assert_eq!(file_in(paint).as_deref(), Some("mspaint.exe"));
        assert_eq!(
            file_in(r#"<Application Id="Web" StartPage="x.html">"#),
            None
        );
        assert_eq!(file_in("<Package>"), None);
    }

    #[test]
    fn lists_each_app_of_this_pc_once() {
        let all = installed();
        println!("{all:#?}");
        let mut files: Vec<_> = all.iter().map(|program| &program.file).collect();
        files.sort();
        files.dedup();
        assert_eq!(files.len(), all.len());
        assert!(
            all.iter()
                .all(|program| crate::options::is_program(&program.file)),
            "each can be written to the settings"
        );
    }
}
