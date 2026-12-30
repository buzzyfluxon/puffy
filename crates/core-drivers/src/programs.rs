// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, Statement};
use serde::{Deserialize, Serialize};

use crate::online::{client, compare, get, is_newer};
use crate::{now_ms, run_hidden};

const INDEX: &str = "https://cdn.winget.microsoft.com/cache/source2.msix";
const INDEX_LIMIT: u64 = 64 * 1024 * 1024;
const FRESH: Duration = Duration::from_secs(4 * 3600);

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Installed {
    pub code: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub packaged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub installed: String,
    pub latest: String,
    pub outdated: bool,
    #[serde(default)]
    pub ignored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramsReport {
    pub checked_at_ms: u64,
    pub tracked: usize,
    pub programs: Vec<Program>,
    pub unknown: usize,
    pub gear: Vec<crate::gear::GearItem>,
    pub unnamed_gear: bool,
    pub winget_available: bool,
    pub error: Option<String>,
}


fn packaged(full_name: &str) -> Option<Installed> {
    let mut parts = full_name.split('_');
    let (name, version) = (parts.next()?, parts.next()?);
    let (_, resource, publisher) = (parts.next()?, parts.next()?, parts.next()?);
    (resource.is_empty() && parts.next().is_none()).then(|| Installed {
        code: format!("{name}_{publisher}"),
        name: name.split_once('.').map_or(name, |(_, app)| app).to_owned(),
        publisher: name.split('.').next().unwrap_or_default().to_owned(),
        version: version.to_owned(),
        packaged: true,
    })
}

#[cfg(windows)]
fn packaged_apps() -> Vec<Installed> {
    const PATH: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages";
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(PATH)
        .map(|key| {
            key.enum_keys()
                .flatten()
                .filter_map(|name| packaged(&name))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(windows)]
pub fn installed() -> Vec<Installed> {
    use winreg::RegKey;
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };
    const PATH: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
    let mut out: Vec<Installed> = Vec::new();
    for (hive, view) in [
        (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, KEY_WOW64_64KEY),
    ] {
        let Ok(root) = RegKey::predef(hive).open_subkey_with_flags(PATH, KEY_READ | view) else {
            continue;
        };
        for code in root.enum_keys().flatten() {
            let Ok(key) = root.open_subkey_with_flags(&code, KEY_READ) else {
                continue;
            };
            let text = |name: &str| key.get_value::<String, _>(name).unwrap_or_default();
            let name = text("DisplayName").trim().to_owned();
            let hidden = key
                .get_value::<u32, _>("SystemComponent")
                .is_ok_and(|v| v == 1)
                || !text("ParentKeyName").is_empty();
            if name.is_empty() || hidden {
                continue;
            }
            let program = Installed {
                code,
                name,
                publisher: text("Publisher").trim().to_owned(),
                version: text("DisplayVersion").trim().to_owned(),
                packaged: false,
            };
            let twice =
                |known: &Installed| known.name == program.name && known.version == program.version;
            if !out.iter().any(twice) {
                out.push(program);
            }
        }
    }
    out.extend(packaged_apps());
    out
}

#[cfg(not(windows))]
pub fn installed() -> Vec<Installed> {
    Vec::new()
}


fn plain_name(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut text = String::with_capacity(lower.len());
    let mut depth = 0u32;
    for letter in lower.chars() {
        match letter {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => text.push(letter),
            _ => {}
        }
    }
    text.split_whitespace()
        .filter(|word| {
            let number = word.trim_start_matches('v');
            let digits = !number.is_empty()
                && number
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || byte == b'.');
            let version = digits && (number.contains('.') || number.len() < word.len());
            !version && !matches!(*word, "x64" | "x86" | "64-bit" | "32-bit" | "version")
        })
        .flat_map(str::chars)
        .filter(|letter| letter.is_alphanumeric())
        .collect()
}

fn plain_publisher(name: &str) -> String {
    const FORMS: &[&str] = &[
        "inc",
        "incorporated",
        "corp",
        "corporation",
        "co",
        "company",
        "ltd",
        "limited",
        "llc",
        "gmbh",
        "ag",
        "sa",
        "sas",
        "srl",
        "bv",
        "ab",
        "oy",
        "pty",
        "pte",
        "plc",
        "kg",
        "sro",
        "foundation",
    ];
    let lower = name.to_lowercase();
    let words: Vec<String> = lower
        .split([' ', ',', '('])
        .map(|word| {
            word.chars()
                .filter(|letter| letter.is_alphanumeric())
                .collect()
        })
        .filter(|word: &String| !word.is_empty())
        .collect();
    let end = words
        .iter()
        .rposition(|word| !FORMS.contains(&word.as_str()))
        .map_or(words.len(), |last| last + 1);
    words[..end].concat()
}

fn same_publisher(listed: &str, installed: &str) -> bool {
    !listed.is_empty()
        && !installed.is_empty()
        && (listed == installed || listed.starts_with(installed) || installed.starts_with(listed))
}

#[derive(Debug, Clone, PartialEq)]
struct Package {
    id: String,
    latest: String,
    shown_as: String,
    title: String,
}

fn choose(mut packages: Vec<Package>, program: &Installed) -> Option<Package> {
    let mut keep = |good: &dyn Fn(&Package) -> bool| {
        if packages.iter().any(good) {
            packages.retain(good);
        }
    };
    let name = program.name.to_lowercase();
    let wanted = if name.contains("x86") || name.contains("32-bit") {
        "x86"
    } else {
        "x64"
    };
    keep(&|package| {
        let id = package.id.to_lowercase();
        !["x64", "x86", "arm64"]
            .iter()
            .any(|kind| id.ends_with(kind) && *kind != wanted)
    });
    const TESTS: &[&str] = &[
        "beta",
        "preview",
        "nightly",
        "canary",
        "dev",
        "insiders",
        "alpha",
        "rc",
        "esr",
        "insider",
        "prerelease",
        "unstable",
        "eap",
    ];
    keep(&|package| {
        let id = package.id.to_lowercase();
        !id.split(['.', '-'])
            .any(|word| TESTS.contains(&word) && !name.contains(word))
    });
    let main = program.version.split('.').take(2).collect::<Vec<_>>();
    keep(&|package| {
        let numbers: Vec<&str> = package
            .id
            .split('.')
            .rev()
            .take_while(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
            .collect();
        numbers.is_empty() || numbers.iter().rev().zip(&main).all(|(a, b)| a == b)
    });
    keep(&|package| !package.id.to_lowercase().contains("deploymenttool"));
    packages.sort_by_key(|package| package.id.len());
    packages.into_iter().next()
}

fn outdated(package: &Package, installed: &str) -> bool {
    let shown = if package.shown_as.is_empty() {
        &package.latest
    } else {
        &package.shown_as
    };
    is_newer(shown, installed)
}

fn unreadable(error: &rusqlite::Error) -> String {
    format!("The list of programs could not be read ({error}).")
}

fn open_index(path: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| unreadable(&error))
}

fn ask(question: &mut Statement, text: &str) -> Result<Vec<(Package, String)>, String> {
    question
        .query_map([text], |row| {
            Ok((
                Package {
                    id: row.get(0)?,
                    latest: row.get(1)?,
                    shown_as: row.get(2)?,
                    title: row.get(3)?,
                },
                row.get(4)?,
            ))
        })
        .and_then(Iterator::collect)
        .map_err(|error| unreadable(&error))
}

fn matched(index: &Connection, programs: &[Installed]) -> Result<Vec<Option<Package>>, String> {
    const COLUMNS: &str = "p.id, p.latest_version, coalesce(p.arp_max_version, ''), p.name";
    let prepare = |rest: &str| {
        index
            .prepare(&format!("select {COLUMNS}, {rest}"))
            .map_err(|error| unreadable(&error))
    };
    let mut by_code = prepare(
        "'' from productcodes2 c join packages p on p.rowid = c.package where c.productcode = ?1",
    )?;
    let mut by_family =
        prepare("'' from pfns2 f join packages p on p.rowid = f.package where f.pfn = ?1")?;
    let mut by_id = prepare("'' from packages p where p.id = ?1")?;
    let mut by_name = prepare(
        "o.norm_publisher from norm_names2 n join packages p on p.rowid = n.package \
         join norm_publishers2 o on o.package = n.package where n.norm_name = ?1",
    )?;
    let plain = |found: Vec<(Package, String)>| found.into_iter().map(|(package, _)| package);
    programs
        .iter()
        .map(|program| {
            if program.packaged {
                let found = ask(&mut by_family, &program.code.to_lowercase())?;
                return Ok(choose(plain(found).collect(), program));
            }
            if let Some((id, _)) = program.code.split_once("_Microsoft.Winget.Source") {
                return Ok(plain(ask(&mut by_id, id)?).next());
            }
            let found = ask(&mut by_code, &program.code.to_lowercase())?;
            if !found.is_empty() {
                return Ok(choose(plain(found).collect(), program));
            }
            let name = plain_name(&program.name);
            let publisher = plain_publisher(&program.publisher);
            if name.is_empty() || publisher.is_empty() {
                return Ok(None);
            }
            let mut found: Vec<Package> = ask(&mut by_name, &name)?
                .into_iter()
                .filter(|(_, listed)| same_publisher(listed, &publisher))
                .map(|(package, _)| package)
                .collect();
            found.dedup();
            Ok(choose(found, program))
        })
        .collect()
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("programs.db")
}

fn is_fresh(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.elapsed().ok())
        .is_some_and(|age| age < FRESH)
}

fn refresh(dir: &Path) -> Result<(), String> {
    let path = index_path(dir);
    if is_fresh(&path) {
        return Ok(());
    }
    let bytes = get(&client(120)?, INDEX, INDEX_LIMIT)?;
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|error| error.to_string())?;
    let mut file = zip
        .by_name("Public/index.db")
        .map_err(|_| "Microsoft's program list has changed.".to_owned())?;
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let part = dir.join("programs.db.part");
    let written = std::fs::File::create(&part).and_then(|mut out| {
        std::io::copy(&mut file, &mut out)?;
        out.sync_all()
    });
    let result = written
        .map_err(|error| error.to_string())
        .and_then(|()| tracked(&part).map(|_| ()))
        .and_then(|()| std::fs::rename(&part, &path).map_err(|error| error.to_string()));
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

fn tracked(path: &Path) -> Result<usize, String> {
    let count: i64 = open_index(path)?
        .query_row("select count(*) from packages", [], |row| row.get(0))
        .map_err(|error| unreadable(&error))?;
    usize::try_from(count)
        .ok()
        .filter(|count| *count > 0)
        .ok_or_else(|| "Microsoft's program list is empty.".into())
}

pub fn check(dir: &Path, programs: &[Installed]) -> (Vec<Program>, usize, usize, Option<String>) {
    let refreshed = refresh(dir).err();
    let read = || -> Result<(Vec<Program>, usize, usize), String> {
        let path = index_path(dir);
        let count = tracked(&path)?;
        let index = open_index(&path)?;
        let packages = matched(&index, programs)?;
        let mut out: Vec<Program> = Vec::new();
        let mut unknown = 0;
        for (program, package) in programs.iter().zip(packages) {
            let Some(package) = package else {
                unknown += usize::from(!program.packaged);
                continue;
            };
            let entry = Program {
                outdated: outdated(&package, &program.version),
                id: package.id,
                name: if program.packaged {
                    package.title
                } else {
                    program.name.clone()
                },
                publisher: program.publisher.clone(),
                installed: program.version.clone(),
                latest: package.latest,
                ignored: false,
            };
            match out.iter_mut().find(|known| known.id == entry.id) {
                Some(known) => {
                    if compare(&entry.installed, &known.installed).is_gt() {
                        *known = entry;
                    }
                }
                None => out.push(entry),
            }
        }
        out.sort_by_key(|program| (!program.outdated, program.name.to_lowercase()));
        Ok((out, count, unknown))
    };
    match read() {
        Ok((list, count, unknown)) => (list, count, unknown, refreshed),
        Err(error) => (Vec::new(), 0, 0, Some(refreshed.unwrap_or(error))),
    }
}

pub fn report(
    dir: &Path,
    ignored: &std::collections::HashSet<String>,
    vendor_ids: &[String],
) -> ProgramsReport {
    let installed = installed();
    let (mut programs, tracked, unknown, error) = check(dir, &installed);
    let gear = crate::gear::check(&installed, &programs, vendor_ids);
    programs.retain(|program| {
        !gear
            .iter()
            .any(|item| item.program.as_deref() == Some(program.name.as_str()))
    });
    for program in &mut programs {
        program.ignored = ignored.contains(&ignore_id(&program.id));
    }
    ProgramsReport {
        checked_at_ms: now_ms(),
        tracked,
        programs,
        unknown,
        gear,
        unnamed_gear: crate::gear::has_shared_chip(vendor_ids),
        winget_available: crate::components::winget_available(),
        error,
    }
}

pub fn ignore_id(id: &str) -> String {
    format!("program:{id}")
}

fn is_id(id: &str) -> bool {
    !id.starts_with('-')
        && (3..=200).contains(&id.len())
        && id.contains('.')
        && id
            .chars()
            .all(|letter| letter.is_alphanumeric() || "._+-".contains(letter))
}

fn winget_outcome(code: Option<i32>, output: &str) -> Result<String, String> {
    const NO_UPDATE: i32 = 0x8A15_002Bu32 as i32;
    const NOT_FOUND: i32 = 0x8A15_0014u32 as i32;
    const RUNNING: i32 = 0x8A15_0101u32 as i32;
    const RESTART: i32 = 0x8A15_010Au32 as i32;
    const RESTART_FIRST: i32 = 0x8A15_010Bu32 as i32;
    const CANCELLED: i32 = 0x8A15_010Cu32 as i32;
    match code {
        Some(0) => Ok("Updated.".into()),
        Some(RESTART) => Ok("Updated. Restart to finish.".into()),
        Some(NO_UPDATE) => Err("winget found no update for the way this program was installed. Update it in the program itself.".into()),
        Some(NOT_FOUND) => Err("winget doesn't recognise the installed copy. Update it in the program itself.".into()),
        Some(RUNNING) => Err("The program is open. Close it and try again.".into()),
        Some(RESTART_FIRST) => Err("Restart the PC first, then try again.".into()),
        Some(CANCELLED) => Err("The installation was cancelled.".into()),
        _ => Err(output
            .lines()
            .map(str::trim)
            .rfind(|line| line.len() > 3)
            .unwrap_or("winget failed")
            .to_owned()),
    }
}

pub fn update(id: &str) -> Result<String, String> {
    if !is_id(id) {
        return Err("Unknown program.".into());
    }
    let output = run_hidden(
        "winget",
        &[
            "upgrade",
            "--id",
            id,
            "--exact",
            "--source",
            "winget",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
    )
    .map_err(|error| {
        format!(
            "winget is not available ({error}). Install App Installer from the Microsoft Store."
        )
    })?;
    winget_outcome(output.code, &output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(name: &str, version: &str) -> Installed {
        Installed {
            name: name.into(),
            version: version.into(),
            ..Installed::default()
        }
    }

    fn package(id: &str, latest: &str) -> Package {
        Package {
            id: id.into(),
            latest: latest.into(),
            shown_as: String::new(),
            title: String::new(),
        }
    }

    #[test]
    fn names_as_the_index_has_them() {
        for (name, plain) in [
            ("Revo Uninstaller 2.7.2", "revouninstaller"),
            ("VLC media player", "vlcmediaplayer"),
            ("7-Zip 24.07 (x64)", "7zip"),
            ("Mozilla Firefox (x64 en-US)", "mozillafirefox"),
            ("Notepad++ (64-bit x64)", "notepad"),
            ("Logitech G HUB", "logitechghub"),
            (
                "Microsoft Visual C++ v14 Redistributable (x64) - 14.52.37025",
                "microsoftvisualcredistributable",
            ),
            (
                "Visual Studio Build Tools 2022",
                "visualstudiobuildtools2022",
            ),
        ] {
            assert_eq!(plain_name(name), plain);
        }
        assert_eq!(
            plain_publisher("Guangzhou Chicken Run Network Technology Co., Ltd"),
            "guangzhouchickenrunnetworktechnology"
        );
        assert_eq!(plain_publisher("GitHub, Inc."), "github");
        assert_eq!(plain_publisher("Microsoft Corporation"), "microsoft");
        assert_eq!(plain_publisher("Company"), "company", "never empty");
    }

    #[test]
    fn packaged_apps_go_by_their_family() {
        let app = packaged("M2Team.NanaZip_7.0.1882.0_x64__gnj4mf6z9tkrc").unwrap();
        assert_eq!(
            (app.code.as_str(), app.name.as_str()),
            ("M2Team.NanaZip_gnj4mf6z9tkrc", "NanaZip")
        );
        assert_eq!(app.version, "7.0.1882.0");
        assert_eq!(
            packaged("M2Team.NanaZip_7.0.1882.0_neutral_split.scale-100_gnj4mf6z9tkrc"),
            None
        );
        assert_eq!(packaged("nonsense"), None);
    }

    #[test]
    fn finds_programs_by_code_family_id_and_name() {
        let index = Connection::open_in_memory().unwrap();
        index
            .execute_batch(
                "create table packages(rowid integer primary key, id text, name text, latest_version text, arp_max_version text);
                 create table productcodes2(productcode text, package int);
                 create table pfns2(pfn text, package int);
                 create table norm_names2(norm_name text, package int);
                 create table norm_publishers2(norm_publisher text, package int);
                 insert into packages values (1, 'Git.Git', 'Git', '2.5', null), (2, 'M2Team.NanaZip', 'NanaZip', '7.1', null),
                    (3, 'Gyan.FFmpeg', 'FFmpeg', '9.1', null), (4, 'Else.Git', 'Git', '1.0', null);
                 insert into productcodes2 values ('git_is1', 1);
                 insert into pfns2 values ('m2team.nanazip_x', 2);
                 insert into norm_names2 values ('git', 1), ('git', 4);
                 insert into norm_publishers2 values ('thegitdevelopmentcommunity', 1), ('else', 4);",
            )
            .unwrap();
        let named = |code: &str, name: &str, publisher: &str, packaged| Installed {
            code: code.into(),
            name: name.into(),
            publisher: publisher.into(),
            version: "1.0".into(),
            packaged,
        };
        let found = matched(
            &index,
            &[
                named("Git_is1", "Git", "", false),
                named("M2Team.NanaZip_x", "NanaZip", "", true),
                named(
                    "Gyan.FFmpeg_Microsoft.Winget.Source_8wek",
                    "FFmpeg",
                    "",
                    false,
                ),
                named("{none}", "Git 2.1", "The Git Development Community", false),
                named("{none}", "Git", "Somebody", false),
            ],
        )
        .unwrap();
        let ids: Vec<_> = found
            .iter()
            .map(|package| package.as_ref().map_or("", |package| package.id.as_str()))
            .collect();
        assert_eq!(
            ids,
            ["Git.Git", "M2Team.NanaZip", "Gyan.FFmpeg", "Git.Git", ""]
        );
        assert!(open_index(Path::new("Z:\\not\\there.db")).is_err());
    }

    #[test]
    fn publishers_must_agree() {
        assert!(same_publisher("nodejsfoundation", "nodejs"));
        assert!(!same_publisher("microsoft", "github"));
        assert!(!same_publisher("", "github"));
    }

    #[test]
    fn chooses_the_package_that_is_installed() {
        let runtimes = || {
            vec![
                package("Microsoft.VCRedist.2005.x86", "8.0.61001"),
                package("Microsoft.VCRedist.2005.x64", "8.0.61000"),
            ]
        };
        let x64 = choose(runtimes(), &program("Visual C++ 2005 (x64)", "8.0.61000")).unwrap();
        assert!(x64.id.ends_with("x64"));
        let x86 = choose(runtimes(), &program("Visual C++ 2005 (x86)", "8.0.61000")).unwrap();
        assert!(x86.id.ends_with("x86"));

        let afterburner = vec![
            package("Guru3D.Afterburner.Beta", "4.6.7 Beta 2"),
            package("Guru3D.Afterburner", "4.6.6"),
        ];
        assert_eq!(
            choose(afterburner, &program("MSI Afterburner 4.6.6", "4.6.6"))
                .unwrap()
                .id,
            "Guru3D.Afterburner"
        );

        let pythons = vec![
            package("Python.Python.3.9", "3.9.13"),
            package("Python.Python.3.12", "3.12.10"),
        ];
        assert_eq!(
            choose(pythons, &program("Python 3.12.0", "3.12.150.0"))
                .unwrap()
                .id,
            "Python.Python.3.12"
        );
        assert_eq!(choose(vec![], &program("x", "1")), None);
    }

    #[test]
    fn compares_with_the_number_windows_shows() {
        let mut python = package("Python.Python.3.12", "3.12.10");
        python.shown_as = "3.12.10150.0".into();
        assert!(outdated(&python, "3.12.150.0"));
        assert!(!outdated(&python, "3.12.10150.0"));
        assert!(
            !outdated(&package("a.b", "1.0.9275"), "2.0.102170"),
            "never backwards"
        );
        assert!(!outdated(&package("a.b", "1.0"), ""), "unknown is not old");
    }

    #[test]
    fn only_real_ids_reach_the_command_line() {
        assert!(is_id("Notepad++.Notepad++") && is_id("Microsoft.VCRedist.2015+.x64"));
        for bad in ["", "--all", "-h.x", "a b.c", "Git", "a.b\"c", "a.b;c"] {
            assert!(!is_id(bad), "{bad}");
        }
    }

    #[test]
    fn says_why_winget_did_nothing() {
        assert!(winget_outcome(Some(0), "").is_ok());
        assert!(
            winget_outcome(Some(0x8A15_002Bu32 as i32), "")
                .unwrap_err()
                .contains("program itself")
        );
        assert_eq!(
            winget_outcome(Some(1), "x\nInstaller failed with 5\n"),
            Err("Installer failed with 5".into())
        );
    }
}
