// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::{Component, Path, PathBuf};

pub fn root_for(env: &dyn Env, target: super::CleanTarget) -> Option<PathBuf> {
    roots_for(env, target).into_iter().next()
}

fn chromium_profiles(user_data: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(user_data) else {
        return Vec::new();
    };
    read.flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            name == "Default" || name.starts_with("Profile ") || name == "Guest Profile"
        })
        .map(|entry| entry.path())
        .collect()
}

fn chromium_caches(user_data: PathBuf) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for profile in chromium_profiles(&user_data) {
        for cache in [
            "Cache",
            "Code Cache",
            "GPUCache",
            "Service Worker\\CacheStorage",
        ] {
            roots.push(profile.join(cache));
        }
    }
    for shared in ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"] {
        roots.push(user_data.join(shared));
    }
    roots
}

pub fn roots_for(env: &dyn Env, target: super::CleanTarget) -> Vec<PathBuf> {
    use super::CleanTarget as T;
    let local = env.var("LOCALAPPDATA").map(PathBuf::from);
    let roaming = env.var("APPDATA").map(PathBuf::from);
    let windir = PathBuf::from(
        env.var("SystemRoot")
            .or_else(|| env.var("windir"))
            .unwrap_or_else(|| r"C:\Windows".to_owned()),
    );
    let program_data = PathBuf::from(
        env.var("ProgramData")
            .unwrap_or_else(|| r"C:\ProgramData".to_owned()),
    );
    let in_local = |parts: &[&str]| {
        local.as_ref().map(|base| {
            parts
                .iter()
                .fold(base.clone(), |path, part| path.join(part))
        })
    };
    let in_roaming = |parts: &[&str]| {
        roaming.as_ref().map(|base| {
            parts
                .iter()
                .fold(base.clone(), |path, part| path.join(part))
        })
    };

    let roots: Vec<PathBuf> = match target {
        T::UserTemp => env.var("TEMP").or_else(|| env.var("TMP")).map(PathBuf::from).into_iter().collect(),
        T::WindowsTemp => vec![windir.join("Temp")],
        T::Prefetch => vec![windir.join("Prefetch")],
        T::RecycleBin => Vec::new(),
        T::ThumbnailCache => in_local(&["Microsoft", "Windows", "Explorer"]).into_iter().collect(),
        T::ChromeCache => in_local(&["Google", "Chrome", "User Data"]).map(chromium_caches).unwrap_or_default(),
        T::EdgeCache => in_local(&["Microsoft", "Edge", "User Data"]).map(chromium_caches).unwrap_or_default(),
        T::BraveCache => in_local(&["BraveSoftware", "Brave-Browser", "User Data"]).map(chromium_caches).unwrap_or_default(),
        T::OperaCache => [in_local(&["Opera Software", "Opera Stable", "Cache"]), in_local(&["Opera Software", "Opera GX Stable", "Cache"])]
            .into_iter()
            .flatten()
            .collect(),
        T::FirefoxCache => in_local(&["Mozilla", "Firefox", "Profiles"])
            .and_then(|profiles| std::fs::read_dir(profiles).ok())
            .map(|read| read.flatten().map(|entry| entry.path().join("cache2")).collect())
            .unwrap_or_default(),
        T::ShaderCache => [
            in_local(&["D3DSCache"]),
            in_local(&["NVIDIA", "DXCache"]),
            in_local(&["NVIDIA", "GLCache"]),
            in_local(&["AMD", "DxCache"]),
            in_local(&["AMD", "DxcCache"]),
            in_local(&["AMD", "GLCache"]),
            in_local(&["AMD", "VkCache"]),
            in_local(&["Intel", "ShaderCache"]),
        ]
        .into_iter()
        .flatten()
        .collect(),
        T::CrashDumps => [
            in_local(&["CrashDumps"]),
            in_local(&["Microsoft", "Windows", "WER", "ReportArchive"]),
            in_local(&["Microsoft", "Windows", "WER", "ReportQueue"]),
            Some(program_data.join(r"Microsoft\Windows\WER\ReportArchive")),
            Some(program_data.join(r"Microsoft\Windows\WER\ReportQueue")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        T::WindowsUpdateCache => vec![windir.join(r"SoftwareDistribution\Download")],
        T::DeliveryOptimization => vec![windir.join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache")],
        T::WindowsLogs => vec![windir.join(r"Logs\CBS"), windir.join(r"Logs\DISM"), windir.join(r"Logs\WindowsUpdate")],
        T::AppCaches => {
            let mut roots = Vec::new();
            for app in ["discord", "Code", "Slack", r"Microsoft\Teams"] {
                for cache in ["Cache", "Code Cache", "GPUCache"] {
                    roots.extend(in_roaming(&[app, cache]));
                }
            }
            roots.extend(in_roaming(&["Code", "CachedData"]));
            roots.extend(in_local(&["Spotify", "Data"]));
            roots
        }
        T::DevCaches => [
            in_local(&["npm-cache", "_cacache"]),
            in_local(&["pip", "cache"]),
            in_local(&["NuGet", "v3-cache"]),
            in_local(&["Yarn", "Cache"]),
        ]
        .into_iter()
        .flatten()
        .collect(),
    };
    roots.into_iter().filter(|root| root.is_dir()).collect()
}

pub fn file_allowed(target: super::CleanTarget, file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    match target {
        super::CleanTarget::ThumbnailCache => {
            (lower.starts_with("thumbcache_") || lower.starts_with("iconcache_"))
                && lower.ends_with(".db")
        }
        super::CleanTarget::WindowsLogs => [".log", ".cab", ".etl", ".old", ".bak"]
            .iter()
            .any(|ext| lower.ends_with(ext)),
        _ => true,
    }
}

pub trait Env {
    fn var(&self, name: &str) -> Option<String>;
}

pub struct ProcessEnv;

impl Env for ProcessEnv {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|value| !value.is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    OutsideAllowlist,
    ParentTraversal,
    ReparsePoint,
    IsDirectory,
}

pub fn normalize(path: &Path) -> Result<PathBuf, Reject> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push("\\"),
            Component::CurDir => {}
            Component::ParentDir => return Err(Reject::ParentTraversal),
            Component::Normal(part) => out.push(part),
        }
    }
    Ok(out)
}

pub fn is_within(path: &Path, root: &Path) -> bool {
    let normalize_case = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    let path = normalize_case(path);
    let root = normalize_case(root);
    let root = root.trim_end_matches('\\');
    path == root || path.starts_with(&format!("{root}\\"))
}

#[cfg(windows)]
pub fn has_reparse_point(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return true;
    };
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        if is_reparse_point(&current) {
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(path)
        .map(|meta| meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn has_reparse_point(_root: &Path, path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

#[cfg(windows)]
pub fn validate(root: &Path, path: &Path) -> Result<PathBuf, Reject> {
    let normalized = normalize(path)?;
    if !is_within(&normalized, root) {
        return Err(Reject::OutsideAllowlist);
    }
    if has_reparse_point(root, &normalized) {
        return Err(Reject::ReparsePoint);
    }
    Ok(normalized)
}

#[cfg(not(windows))]
pub fn validate(root: &Path, path: &Path) -> Result<PathBuf, Reject> {
    let normalized = normalize(path)?;
    if !is_within(&normalized, root) {
        return Err(Reject::OutsideAllowlist);
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_restrict_special_roots() {
        use super::super::CleanTarget;
        assert!(file_allowed(
            CleanTarget::ThumbnailCache,
            "thumbcache_256.db"
        ));
        assert!(file_allowed(
            CleanTarget::ThumbnailCache,
            "IconCache_idx.db"
        ));
        assert!(!file_allowed(
            CleanTarget::ThumbnailCache,
            "ExplorerStartupLog.etl"
        ));
        assert!(file_allowed(
            CleanTarget::WindowsLogs,
            "CbsPersist_2026.cab"
        ));
        assert!(!file_allowed(CleanTarget::WindowsLogs, "settings.xml"));
        assert!(file_allowed(CleanTarget::UserTemp, "anything.bin"));
    }

    #[test]
    fn chromium_roots_never_include_profile_data() {
        let base = std::env::temp_dir().join(format!("aio-chrome-{}", std::process::id()));
        let user_data = base.join(r"Google\Chrome\User Data");
        for dir in [
            r"Default\Cache",
            r"Default\Code Cache",
            r"Profile 1\Cache",
            "ShaderCache",
            r"Default\Network",
        ] {
            std::fs::create_dir_all(user_data.join(dir)).unwrap();
        }
        let env = super::super::FixedEnv(vec![("LOCALAPPDATA".into(), base.display().to_string())]);
        let roots = roots_for(&env, super::super::CleanTarget::ChromeCache);
        assert!(roots.iter().any(|root| root.ends_with(r"Default\Cache")));
        assert!(roots.iter().any(|root| root.ends_with(r"Profile 1\Cache")));
        assert!(roots.iter().any(|root| root.ends_with("ShaderCache")));
        assert!(
            roots
                .iter()
                .all(|root| !root.ends_with("Network") && !root.ends_with("Default"))
        );
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn normalize_rejects_parent_dir() {
        assert_eq!(
            normalize(Path::new(r"C:\Temp\..\Windows")),
            Err(Reject::ParentTraversal)
        );
    }

    #[test]
    fn normalize_drops_cur_dir() {
        assert_eq!(
            normalize(Path::new(r"C:\Temp\.\a.txt")).unwrap(),
            PathBuf::from(r"C:\Temp\a.txt")
        );
    }

    #[test]
    fn within_is_component_aware() {
        let root = Path::new(r"C:\Temp");
        assert!(is_within(Path::new(r"C:\Temp\file.txt"), root));
        assert!(is_within(Path::new(r"c:\temp\sub\file.txt"), root));
        assert!(is_within(Path::new(r"C:\Temp"), root));
        assert!(!is_within(Path::new(r"C:\Temporary\file.txt"), root));
        assert!(!is_within(Path::new(r"C:\Windows\Temp\x.txt"), root));
    }

    #[test]
    fn validate_rejects_outside_path() {
        let root = Path::new(r"C:\Temp");
        assert_eq!(
            validate(root, Path::new(r"C:\Windows\System32\x.dll")),
            Err(Reject::OutsideAllowlist)
        );
    }

    #[test]
    fn validate_accepts_inside_path() {
        let root = Path::new(r"C:\Temp");
        let path = validate(root, Path::new(r"C:\Temp\sub\a.tmp")).unwrap();
        assert_eq!(path, PathBuf::from(r"C:\Temp\sub\a.tmp"));
    }
}
