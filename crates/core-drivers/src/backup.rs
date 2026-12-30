// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{DeviceDriver, now_ms, run_hidden, store::new_id};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupDriver {
    pub device_name: String,
    pub device_id: String,
    pub inf: String,
    pub version: String,
    pub date: Option<String>,
    pub provider: String,
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub id: String,
    pub created_ms: u64,
    pub label: String,
    pub drivers: Vec<BackupDriver>,
    #[serde(default)]
    pub failed: Vec<String>,
    #[serde(default)]
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub inf: String,
    pub device_name: String,
    pub ok: bool,
    pub message: String,
}

fn folder_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => folder_size(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

pub fn create(
    root: &Path,
    devices: &[DeviceDriver],
    label: &str,
    progress: &dyn Fn(usize, usize, &str),
) -> Result<BackupManifest, String> {
    let id = new_id("backup");
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create the backup folder: {error}"))?;

    let mut seen = std::collections::HashSet::new();
    let packages: Vec<&DeviceDriver> = devices
        .iter()
        .filter(|device| device.is_third_party() && seen.insert(device.inf.to_ascii_lowercase()))
        .collect();

    let mut manifest = BackupManifest {
        id,
        created_ms: now_ms(),
        label: label.to_owned(),
        drivers: Vec::new(),
        failed: Vec::new(),
        size_bytes: 0,
    };
    for (index, device) in packages.iter().enumerate() {
        progress(index, packages.len(), &device.name);
        let folder = device.inf.trim_end_matches(".inf").to_ascii_lowercase();
        let target = dir.join(&folder);
        let _ = std::fs::create_dir_all(&target);
        let target_text = target.to_string_lossy().into_owned();
        match run_hidden(
            "pnputil.exe",
            &["/export-driver", &device.inf, &target_text],
        ) {
            Ok(output) if output.success => manifest.drivers.push(BackupDriver {
                device_name: device.name.clone(),
                device_id: device.device_id.clone(),
                inf: device.inf.clone(),
                version: device.version.clone(),
                date: device.date.clone(),
                provider: device.provider.clone(),
                folder,
            }),
            Ok(output) => {
                manifest
                    .failed
                    .push(format!("{}: {}", device.name, output.stdout.trim()))
            }
            Err(error) => manifest.failed.push(format!("{}: {error}", device.name)),
        }
    }
    progress(packages.len(), packages.len(), "Done");
    manifest.size_bytes = folder_size(&dir);
    write_manifest(&dir, &manifest)?;
    if manifest.drivers.is_empty() && !manifest.failed.is_empty() {
        return Err(format!(
            "No driver could be exported. Administrator rights are required. First error: {}",
            manifest.failed[0]
        ));
    }
    Ok(manifest)
}

fn write_manifest(dir: &Path, manifest: &BackupManifest) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(manifest).map_err(|error| error.to_string())?;
    std::fs::write(dir.join("manifest.json"), bytes).map_err(|error| error.to_string())
}

pub fn list(root: &Path) -> Vec<BackupManifest> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut backups: Vec<BackupManifest> = entries
        .flatten()
        .filter_map(|entry| std::fs::read(entry.path().join("manifest.json")).ok())
        .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
        .collect();
    backups.sort_by_key(|backup| std::cmp::Reverse(backup.created_ms));
    backups
}

pub fn load(root: &Path, id: &str) -> Result<BackupManifest, String> {
    if id.contains(['/', '\\', '.']) {
        return Err("Invalid backup id.".into());
    }
    let bytes = std::fs::read(root.join(id).join("manifest.json"))
        .map_err(|_| "Backup not found.".to_owned())?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn package_dir(root: &Path, backup: &BackupManifest, driver: &BackupDriver) -> PathBuf {
    root.join(&backup.id).join(&driver.folder)
}

fn added(code: Option<i32>) -> bool {
    matches!(code, Some(3010 | 259))
}

pub fn restore(
    root: &Path,
    id: &str,
    only: Option<&[String]>,
    progress: &dyn Fn(usize, usize, &str),
) -> Result<Vec<RestoreResult>, String> {
    let backup = load(root, id)?;
    let drivers: Vec<&BackupDriver> = backup
        .drivers
        .iter()
        .filter(|driver| {
            only.is_none_or(|list| list.iter().any(|inf| inf.eq_ignore_ascii_case(&driver.inf)))
        })
        .collect();
    let mut results = Vec::new();
    for (index, driver) in drivers.iter().enumerate() {
        progress(index, drivers.len(), &driver.device_name);
        let pattern = package_dir(root, &backup, driver).join("*.inf");
        let pattern = pattern.to_string_lossy().into_owned();
        let (ok, message) = match run_hidden("pnputil.exe", &["/add-driver", &pattern, "/install"])
        {
            Ok(output) if output.success || added(output.code) => (
                true,
                match output.code {
                    Some(3010) => "Restored. Restart to finish.",
                    Some(259) => "Restored. The device keeps the newer driver it has.",
                    _ => "Restored.",
                }
                .to_owned(),
            ),
            Ok(output) => (
                false,
                output
                    .stdout
                    .lines()
                    .last()
                    .unwrap_or("pnputil failed")
                    .trim()
                    .to_owned(),
            ),
            Err(error) => (false, error.to_string()),
        };
        results.push(RestoreResult {
            inf: driver.inf.clone(),
            device_name: driver.device_name.clone(),
            ok,
            message,
        });
    }
    progress(drivers.len(), drivers.len(), "Done");
    Ok(results)
}

pub fn rollback(
    root: &Path,
    backup_id: &str,
    old_inf: &str,
    new_inf: Option<&str>,
) -> Result<String, String> {
    let results = restore(root, backup_id, Some(&[old_inf.to_owned()]), &|_, _, _| {})?;
    let restored = results
        .first()
        .ok_or("The previous driver is not in this backup.")?;
    if !restored.ok {
        return Err(format!(
            "Could not reinstall the previous driver: {}",
            restored.message
        ));
    }
    if let Some(new_inf) = new_inf.filter(|inf| !inf.eq_ignore_ascii_case(old_inf)) {
        let removed = run_hidden("pnputil.exe", &["/delete-driver", new_inf, "/uninstall"])
            .map_err(|error| error.to_string())?;
        if !removed.success && removed.code != Some(3010) {
            let why = removed.stdout.lines().last().unwrap_or_default().trim();
            return Err(format!(
                "The previous driver is back in Windows, but the newer one couldn't be removed, so the device still uses it: {why}"
            ));
        }
    }
    let _ = run_hidden("pnputil.exe", &["/scan-devices"]);
    Ok("Rolled back to the previous driver. Restart if the device misbehaves.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_with_a_better_driver_is_no_failure() {
        assert!(added(Some(259)) && added(Some(3010)));
        assert!(!added(Some(1)) && !added(None));
    }

    #[test]
    fn rejects_path_like_ids() {
        assert!(load(Path::new("."), "..\\x").is_err());
        assert!(load(Path::new("."), "a/b").is_err());
    }

    #[test]
    fn lists_nothing_for_missing_root() {
        assert!(list(Path::new("Z:\\definitely-missing")).is_empty());
    }
}
