mod everything;
pub use everything::search as everything;

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};

pub struct Watch(Arc<OwnedHandle>);
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(HANDLE(self.0.as_raw_handle()));
        }
    }
}
pub fn watch(dir: &std::path::Path, mut post: impl FnMut() + Send + 'static) -> Option<Watch> {
    let end = Arc::new(unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, true, false, None).ok()?.0) });
    let (dir, kept) = (HSTRING::from(dir.as_os_str()), Watch(end.clone()));
    crate::util::thread("files-watch", move || unsafe {
        let Ok(h) = FindFirstChangeNotificationW(&dir, false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) else { return };
        while WaitForMultipleObjects(&[HANDLE(end.as_raw_handle()), h], false, INFINITE).0 == WAIT_OBJECT_0.0 + 1 {
            let more = FindNextChangeNotification(h).is_ok();
            post();
            if !more {
                break;
            }
        }
        let _ = FindCloseChangeNotification(h);
    });
    Some(kept)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &names, max)
}
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names} AND NOT System.ItemPathDisplay:~<\"{home}\\\"");
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, max - out.len()).unwrap_or_default());
        }
    }
    out
}

const OF_NO_USE: [&str; 5] = [r"\appdata\", r"\start menu\", r"\node_modules\", r"\.git\", r"\__pycache__\"];
fn of_use(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    !path.is_empty() && !OF_NO_USE.iter().any(|p| path.contains(p))
}

const PARTS: [&str; 7] = [r"\node_modules\", r"\site-packages\", r"\__pycache__\", r"\target\", r"\venv\", r"\vendor\", r"\."];

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
fn words(query: &str) -> impl Iterator<Item = String> + '_ {
    query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':', '\0'], "")).filter(|w| !w.is_empty())
}
fn names(query: &str) -> Option<String> {
    let names = words(query).map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND ");
    (!names.is_empty()).then_some(names)
}
fn find(dir: &str, filter: &str, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, (max * 8) as u32)?.join()?;
    let mut v: Vec<Hit> = items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false) }))
        .filter(|h| of_use(&h.path))
        .collect();
    v.sort_by_key(|h| PARTS.iter().any(|p| h.path.contains(p)));
    v.truncate(max);
    Ok(v)
}

#[cfg(test)]
mod tests {
    #[test]
    fn watches_a_folder_until_nobody_wants_to_know() {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        let dir = std::env::temp_dir().join(format!("smooth-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = channel();
        let watch = super::watch(&dir, move || tx.send(()).unwrap_or_default());
        let heard = (0..100).any(|i| {
            std::fs::write(dir.join("a.json"), i.to_string()).unwrap();
            rx.recv_timeout(std::time::Duration::from_millis(100)).is_ok()
        });
        assert!(heard);
        drop(watch);
        let end = std::iter::repeat_with(|| rx.recv_timeout(std::time::Duration::from_secs(20))).find_map(|r| r.err());
        assert_eq!(end, Some(RecvTimeoutError::Disconnected));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn leaves_out_what_programs_keep_for_themselves() {
        for p in [r"D:\app\node_modules\.bin\tsc.cmd", r"C:\Users\me\AppData\Local\Temp\x.txt", r"C:\repo\.git\HEAD", r"C:\py\__pycache__\a.pyc", ""] {
            assert!(!super::of_use(p), "{p}");
        }
        assert!([r"C:\Users\me\Desktop\.gitignore", r"C:\Users\me\Documents\node_modules.txt"].iter().all(|p| super::of_use(p)));
    }
    #[test]
    #[ignore = "asks the index of this computer"]
    fn files_of_this_computer() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        for q in ["env", "envi", "readme", "smooth", "screenshot"] {
            let t = std::time::Instant::now();
            let a = super::search(q, 8);
            println!("{q}: {:?} after {:?}", a.as_ref().map(|v| v.iter().map(|h| h.name.clone()).collect::<Vec<_>>()), t.elapsed());
            let t = std::time::Instant::now();
            println!("   elsewhere {:?} after {:?}", super::elsewhere(q, 8).len(), t.elapsed());
        }
    }
}
