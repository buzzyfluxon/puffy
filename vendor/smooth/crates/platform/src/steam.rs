use crate::util::{process_path, reg_text, reg_u32};
use crate::Post;
use smooth_core::feeds::{played, vdf};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;

const KEY: &str = r"Software\Valve\Steam";
const NOW: &str = r"Software\Valve\Steam\ActiveProcess";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Steam {
    pub exe: String,
    pub online: bool,
}
pub fn now() -> Option<Steam> {
    let exe = reg_text(HKEY_CURRENT_USER, KEY, "SteamExe")?.replace('/', "\\");
    if !Path::new(&exe).is_file() {
        return None;
    }
    let pid = reg_u32(HKEY_CURRENT_USER, NOW, "pid").unwrap_or(0);
    let runs = pid != 0 && process_path(pid).is_some_and(|p| p.to_lowercase().ends_with("\\steam.exe"));
    Some(Steam { exe, online: runs && user().is_some() })
}
fn user() -> Option<u32> {
    reg_u32(HKEY_CURRENT_USER, NOW, "ActiveUser").filter(|u| *u != 0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub id: u32,
    pub name: String,
    pub installed: bool,
    pub played: i64,
    pub tall: Option<PathBuf>,
    pub wide: Option<PathBuf>,
}
impl Game {
    fn look(&mut self, root: &Path) {
        let dir = root.join(format!("appcache/librarycache/{}", self.id));
        self.tall = picture(&dir, &["library_600x900.jpg", "library_capsule.jpg"]);
        self.wide = picture(&dir, &["library_header.jpg", "header.jpg"]);
    }
    fn read(text: &str) -> Option<Game> {
        let one = |k: &str| vdf(text, k).into_iter().next();
        let name = one("name").filter(|n| !n.starts_with("Steamworks"))?;
        Some(Game { id: one("appid")?.parse().ok()?, name, installed: true, played: one("LastPlayed").and_then(|t| t.parse().ok()).unwrap_or(0), tall: None, wide: None })
    }
}

pub fn games() -> Vec<Game> {
    let Some(root) = reg_text(HKEY_CURRENT_USER, KEY, "SteamPath").map(PathBuf::from) else { return vec![] };
    let mut all: Vec<Game> = vec![];
    for lib in crate::apps::steam_libs() {
        for f in std::fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Some(mut g) = std::fs::read_to_string(f.path()).ok().and_then(|t| Game::read(&t)) else { continue };
            if all.iter().any(|a| a.id == g.id) {
                continue;
            }
            g.look(&root);
            all.push(g);
        }
    }
    let times = settings(&root).and_then(|p| std::fs::read_to_string(p).ok()).map(|t| played(&t)).unwrap_or_default();
    for g in &mut all {
        g.played = g.played.max(times.get(&g.id).copied().unwrap_or(0));
    }
    all.sort_by_cached_key(|g| g.name.to_lowercase());
    let mut others: Vec<Game> = times.iter().filter(|t| *t.1 > 0 && !all.iter().any(|a| a.id == *t.0)).map(|(id, played)| Game { id: *id, name: name_of(*id), installed: false, played: *played, tall: None, wide: None }).collect();
    others.iter_mut().for_each(|g| g.look(&root));
    others.retain(|g| g.tall.is_some());
    others.sort_by_key(|g| std::cmp::Reverse(g.played));
    all.extend(others);
    all
}
fn name_of(id: u32) -> String {
    reg_text(HKEY_CURRENT_USER, &format!(r"{KEY}\Apps\{id}"), "Name").unwrap_or_default()
}
fn settings(root: &Path) -> Option<PathBuf> {
    let of = |name: String| root.join("userdata").join(name).join("config/localconfig.vdf");
    if let Some(p) = user().map(|u| of(u.to_string())).filter(|p| p.is_file()) {
        return Some(p);
    }
    let all = std::fs::read_dir(root.join("userdata")).ok()?.flatten().map(|e| of(e.file_name().to_string_lossy().into_owned()));
    all.filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).max().map(|x| x.1)
}
pub(crate) fn picture(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    let folders: Vec<PathBuf> = std::iter::once(dir.to_path_buf()).chain(std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).take(16)).collect();
    names.iter().find_map(|name| folders.iter().map(|f| f.join(name)).find(|p| p.is_file()))
}

pub struct Watch(HANDLE);
unsafe impl Send for Watch {}
impl Watch {
    pub fn new(post: Post<Option<Steam>>) -> Option<Watch> {
        let stop = unsafe { CreateEventW(None, true, false, None) }.ok()?;
        let end = stop.0 as isize;
        crate::util::thread("steam", move || unsafe {
            let end = HANDLE(end as _);
            watch(end, post);
            let _ = CloseHandle(end);
        });
        Some(Watch(stop))
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = unsafe { SetEvent(self.0) };
    }
}
unsafe fn watch(stop: HANDLE, post: Post<Option<Steam>>) {
    unsafe {
        let mut last = now();
        post(last.clone());
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(NOW), None, KEY_NOTIFY | KEY_READ, &mut k).is_err() {
            WaitForSingleObject(stop, INFINITE);
            return;
        }
        if let Ok(e) = CreateEventW(None, false, false, None) {
            while RegNotifyChangeKeyValue(k, false, REG_NOTIFY_CHANGE_LAST_SET, Some(e), true).is_ok() {
                if WaitForMultipleObjects(&[stop, e], false, INFINITE) != WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
                    break;
                }
                if WaitForSingleObject(stop, 300) == WAIT_OBJECT_0 {
                    break;
                }
                let is = now();
                if is != last {
                    last = is;
                    post(last.clone());
                }
            }
            let _ = CloseHandle(e);
        }
        let _ = RegCloseKey(k);
        WaitForSingleObject(stop, INFINITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_manifest() {
        let t = "\"AppState\"\n{\n\t\"appid\"\t\t\"730\"\n\t\"name\"\t\t\"Counter-Strike 2\"\n\t\"LastPlayed\"\t\t\"1797000000\"\n}\n";
        let g = Game::read(t).unwrap();
        assert_eq!((g.id, g.name.as_str(), g.played), (730, "Counter-Strike 2", 1797000000));
        assert_eq!(Game::read(&t.replace("Counter-Strike 2", "Steamworks Common Redistributables")), None);
        assert_eq!(Game::read("\"appid\" \"x\"\n\"name\" \"y\""), None);
    }
    #[test]
    fn finds_pictures_in_new_and_old_places() {
        let dir = std::env::temp_dir().join(format!("smooth-steam-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("5a1b")).unwrap();
        assert_eq!(picture(&dir, &["a.jpg", "b.jpg"]), None);
        std::fs::write(dir.join("b.jpg"), "x").unwrap();
        assert_eq!(picture(&dir, &["a.jpg", "b.jpg"]), Some(dir.join("b.jpg")));
        std::fs::write(dir.join("5a1b/a.jpg"), "x").unwrap();
        assert_eq!(picture(&dir, &["a.jpg", "b.jpg"]), Some(dir.join("5a1b/a.jpg")), "the better one first, wherever it is");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    #[ignore = "reads the library of this computer"]
    fn the_library_of_this_computer() {
        let t = std::time::Instant::now();
        let all = games();
        eprintln!("installed: {}, online: {:?}, {} games ({} here) in {:?}, {} with a high picture, {} with a wide one, {} played", now().is_some(), now().map(|s| s.online), all.len(), all.iter().filter(|g| g.installed).count(), t.elapsed(), all.iter().filter(|g| g.tall.is_some()).count(), all.iter().filter(|g| g.wide.is_some()).count(), all.iter().filter(|g| g.played > 0).count());
    }
}
