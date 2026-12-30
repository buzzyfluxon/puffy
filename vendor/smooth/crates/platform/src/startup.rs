use crate::util;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::System::Registry::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Run,
    Run32,
    Folder,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub exe: String,
    pub command: String,
    pub on: bool,
    pub everybody: bool,
    place: Place,
    mark: String,
}

fn program(line: &str) -> String {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix('"') {
        return rest.split('"').next().unwrap_or_default().to_string();
    }
    let end = line.to_lowercase().find(".exe").map_or(line.find(' ').unwrap_or(line.len()), |n| n + 4);
    line[..end].to_string()
}
fn values(root: HKEY, path: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_err() {
            return out;
        }
        for i in 0.. {
            let (mut name, mut n) = ([0u16; 512], 512);
            if RegEnumValueW(k, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let name = String::from_utf16_lossy(&name[..n as usize]);
            if let Some(v) = util::reg_text(root, path, &name).filter(|v| !v.trim().is_empty()) {
                out.push((name, v));
            }
        }
        let _ = RegCloseKey(k);
    }
    out
}
fn folders() -> [(PathBuf, bool); 2] {
    let at = |var: &str| PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
    [(at("APPDATA"), false), (at("ProgramData"), true)]
}
fn root(everybody: bool) -> HKEY {
    if everybody {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    }
}
fn marks(place: Place) -> String {
    format!(r"{APPROVED}\{}", ["Run", "Run32", "StartupFolder"][place as usize])
}
fn is_on(mark: Option<&[u8]>) -> bool {
    mark.and_then(|b| b.first()).is_none_or(|b| b & 1 == 0)
}

pub fn list() -> Vec<Entry> {
    let mut out = vec![];
    for (everybody, path, place) in [(false, RUN, Place::Run), (true, RUN, Place::Run), (true, RUN_32, Place::Run32)] {
        for (name, command) in values(root(everybody), path) {
            let on = is_on(util::reg_bytes(root(everybody), &marks(place), &name).as_deref());
            out.push(Entry { exe: program(&command), command, on, everybody, place, mark: name.clone(), name });
        }
    }
    for (folder, everybody) in folders() {
        for f in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let file = f.file_name().to_string_lossy().into_owned();
            if file.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let on = is_on(util::reg_bytes(root(everybody), &marks(Place::Folder), &file).as_deref());
            let path = f.path().to_string_lossy().into_owned();
            out.push(Entry { name: util::file_stem(&file), exe: path.clone(), command: path, on, everybody, place: Place::Folder, mark: file });
        }
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

fn remember(file: &Path, key: &str, name: &str, was: Option<&[u8]>) -> std::io::Result<()> {
    let old = std::fs::read_to_string(file).unwrap_or_default();
    let start = format!("{key}\t{name}\t");
    if old.lines().any(|l| l.starts_with(&start)) {
        return Ok(());
    }
    let bytes = was.map_or("none".into(), |b| b.iter().map(|b| format!("{b:02x}")).collect::<String>());
    smooth_core::store::write_atomic(file, format!("{old}{start}{bytes}\n").as_bytes())
}
pub fn set(e: &Entry, on: bool) -> bool {
    let key = marks(e.place);
    let was = util::reg_bytes(root(e.everybody), &key, &e.mark);
    let whole = format!("{}\\{key}", if e.everybody { "HKLM" } else { "HKCU" });
    if remember(&util::data_dir().join("startup-before.txt"), &whole, &e.mark, was.as_deref()).is_err() {
        return false;
    }
    let mark = [if on { 2u8 } else { 3 }, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    if !e.everybody {
        return util::reg_set_bytes(HKEY_CURRENT_USER, &key, &e.mark, &mark).is_ok();
    }
    if e.mark.contains(['"', '%', '\n']) || e.mark.ends_with('\\') {
        return false;
    }
    let bytes: String = mark.iter().map(|b| format!("{b:02X}")).collect();
    util::run(&system("reg.exe"), &format!("add \"{whole}\" /v \"{}\" /t REG_BINARY /d {bytes} /f", e.mark), true)
}
pub(crate) fn system(file: &str) -> String {
    format!(r"{}\System32\{file}", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_program_in_a_line() {
        assert_eq!(program(r#""C:\a b\c.exe" --x "y""#), r"C:\a b\c.exe");
        assert_eq!(program(r"C:\a b\c.EXE --x"), r"C:\a b\c.EXE");
        assert_eq!(program("rundll32 x,y"), "rundll32");
        assert_eq!(program(""), "");
    }
    #[test]
    fn a_mark_is_read_as_windows_does() {
        assert!(is_on(None) && is_on(Some(&[2, 0, 0])) && is_on(Some(&[6])));
        assert!(!is_on(Some(&[3, 0, 0])) && !is_on(Some(&[1])));
    }
    #[test]
    fn the_first_state_is_kept() {
        let f = std::env::temp_dir().join(format!("smooth-marks-{}.txt", std::process::id()));
        remember(&f, "HKCU\\x", "App", Some(&[2, 0])).unwrap();
        remember(&f, "HKCU\\x", "App", Some(&[3, 0])).unwrap();
        remember(&f, "HKCU\\x", "Other", None).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "HKCU\\x\tApp\t0200\nHKCU\\x\tOther\tnone\n");
        std::fs::remove_file(f).unwrap();
    }
    #[test]
    fn lists_without_an_error() {
        for e in list() {
            println!("{e:?}");
            assert!(!e.name.is_empty());
        }
    }
}
