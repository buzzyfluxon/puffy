use crate::util::{reg_text, reg_u32};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Storage::StorageFile;
use windows::Storage::Streams::DataReader;
use windows::System::UserProfile::LockScreen;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Picture,
    Spotlight,
    Slideshow,
    Managed,
}
pub fn source() -> Source {
    const CURRENT: &str = r"Software\Microsoft\Windows\CurrentVersion";
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\Personalization";
    let managed = [(POLICY.to_string(), "LockScreenImage"), (format!(r"{CURRENT}\PersonalizationCSP"), "LockScreenImagePath")];
    let user = |key: &str, name: &str| reg_u32(HKEY_CURRENT_USER, &format!(r"{CURRENT}\{key}"), name) == Some(1);
    let fixed = reg_u32(HKEY_LOCAL_MACHINE, POLICY, "NoChangingLockScreen") == Some(1);
    if fixed || managed.iter().any(|(key, name)| reg_text(HKEY_LOCAL_MACHINE, key, name).is_some_and(|t| !t.is_empty())) {
        Source::Managed
    } else if user("ContentDeliveryManager", "RotatingLockScreenEnabled") {
        Source::Spotlight
    } else if user("Lock Screen", "SlideshowEnabled") {
        Source::Slideshow
    } else {
        Source::Picture
    }
}

pub fn current() -> Result<(Vec<u8>, Option<PathBuf>)> {
    let stream = LockScreen::GetImageStream()?;
    let size = stream.Size()?;
    if size == 0 || size > 200 << 20 {
        return Err(E_FAIL.into());
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size as u32)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    let file = LockScreen::OriginalImageFile().and_then(|u| u.RawUri()).ok().map(|u| u.to_string_lossy());
    Ok((bytes, file.and_then(|f| path_of(&f))))
}
fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file:///").unwrap_or(uri);
    let mut out = vec![];
    let mut b = rest.bytes();
    while let Some(c) = b.next() {
        if c == b'%' {
            let hex = [b.next()?, b.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(if c == b'/' { b'\\' } else { c });
        }
    }
    let p = PathBuf::from(String::from_utf8(out).ok()?);
    p.is_absolute().then_some(p)
}
pub fn set(file: &Path) -> Result<()> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(file.as_os_str()))?.join()?;
    LockScreen::SetImageFileAsync(&file)?.join()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_found_from_its_address() {
        assert_eq!(path_of("file:///C:/My%20pictures/%C5%BB.jpg"), Some(PathBuf::from(r"C:\My pictures\Ż.jpg")));
        assert_eq!(path_of(r"C:\a.jpg"), Some(PathBuf::from(r"C:\a.jpg")));
        for bad in ["", "ms-appx:///a.jpg", "file:///C:/%zz", "file:///C:/%4"] {
            assert_eq!(path_of(bad), None, "{bad}");
        }
    }
    #[test]
    #[ignore = "depends on the lock screen of this computer"]
    fn reads_what_is_there() {
        unsafe { windows::Win32::System::Com::CoIncrementMTAUsage().unwrap() };
        let now = current().map(|(b, f)| (b.len(), f.is_some()));
        println!("{:?} {now:?}", source());
        assert!(now.is_ok_and(|n| n.0 > 1000));
    }
}
