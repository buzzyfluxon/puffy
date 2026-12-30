// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::PathBuf;
use std::sync::OnceLock;

use core_model::{
    ChangeKind, DebloatBackup, DebloatItem, DebloatPlan, DebloatReceipt, DebloatReport, Privilege,
    Recommendation, RegistryChange,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DebloatError {
    #[error("unknown debloat item: {0}")]
    Unknown(String),
    #[error("registry access failed: {0}")]
    Registry(String),
    #[error("backup storage failed: {0}")]
    Storage(#[from] std::io::Error),
    #[error("app removal failed: {0}")]
    Appx(String),
}


#[derive(Debug, serde::Deserialize)]
struct CatalogFile {
    #[allow(dead_code)]
    source: String,
    features: Vec<CatalogFeature>,
    apps: Vec<CatalogApp>,
}

#[derive(Debug, serde::Deserialize)]
struct CatalogFeature {
    id: String,
    category: String,
    name: String,
    description: String,
    recommendation: Recommendation,
    apply: Vec<CatalogChange>,
    #[serde(default)]
    #[allow(dead_code)]
    undo: Vec<CatalogChange>,
}

#[derive(Debug, serde::Deserialize)]
struct CatalogChange {
    key: String,
    name: String,
    value: String,
}

#[derive(Debug, serde::Deserialize)]
struct CatalogApp {
    id: String,
    category: String,
    name: String,
    description: String,
    recommendation: Recommendation,
    package: String,
}

const CATALOG_JSON: &str = include_str!("../data/win11debloat.json");
const EXTRAS_JSON: &str = include_str!("../data/extras.json");
const LABELS_JSON: &str = include_str!("../data/labels.json");
const PRESETS_JSON: &str = include_str!("../data/presets.json");

#[derive(Debug, serde::Deserialize)]
struct ExtrasFile {
    features: Vec<CatalogFeature>,
    tasks: Vec<CatalogTask>,
}

#[derive(Debug, serde::Deserialize)]
struct CatalogTask {
    id: String,
    category: String,
    name: String,
    description: String,
    recommendation: Recommendation,
    tasks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatPreset {
    pub id: String,
    pub label: String,
    pub description: String,
    pub item_ids: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
struct LabelsFile {
    features: std::collections::HashMap<String, FeatureLabel>,
    apps: std::collections::HashMap<String, AppLabel>,
}

#[derive(Debug, serde::Deserialize)]
struct FeatureLabel {
    name: String,
    description: String,
    #[serde(default)]
    choice: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct AppLabel {
    name: String,
    description: String,
    group: String,
}

fn labels() -> &'static LabelsFile {
    static LABELS: OnceLock<LabelsFile> = OnceLock::new();
    LABELS.get_or_init(|| {
        serde_json::from_str(LABELS_JSON).expect("the embedded labels are valid JSON")
    })
}

fn extras_file() -> &'static ExtrasFile {
    static EXTRAS: OnceLock<ExtrasFile> = OnceLock::new();
    EXTRAS.get_or_init(|| {
        serde_json::from_str(EXTRAS_JSON).expect("the embedded extras catalog is valid JSON")
    })
}

pub fn presets() -> Vec<DebloatPreset> {
    serde_json::from_str(PRESETS_JSON).expect("the embedded presets are valid JSON")
}

fn all_features() -> impl Iterator<Item = &'static CatalogFeature> {
    catalog_file()
        .features
        .iter()
        .chain(extras_file().features.iter())
}

fn item_for_task(task: &CatalogTask) -> DebloatItem {
    DebloatItem {
        id: task.id.clone(),
        category: task.category.clone(),
        name: task.name.clone(),
        description: task.description.clone(),
        recommendation: task.recommendation,
        privilege: Privilege::Elevated,
        kind: ChangeKind::ScheduledTask,
        target: task.tasks.first().cloned().unwrap_or_default(),
        windows11_only: false,
        choice: None,
    }
}

fn catalog_file() -> &'static CatalogFile {
    static CATALOG: OnceLock<CatalogFile> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(CATALOG_JSON).expect("the embedded debloat catalog is valid JSON")
    })
}

fn needs_admin(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    upper.starts_with("HKEY_LOCAL_MACHINE")
        || upper.starts_with("HKLM")
        || upper.starts_with("HKEY_USERS")
        || upper.starts_with("HKU")
        || upper.starts_with("HKEY_CLASSES_ROOT")
        || upper.starts_with("HKCR")
}

fn item_for_feature(feature: &CatalogFeature) -> DebloatItem {
    let label = labels().features.get(&feature.id);
    DebloatItem {
        id: feature.id.clone(),
        category: feature.category.clone(),
        name: label.map_or(&feature.name, |label| &label.name).clone(),
        description: label
            .map_or(&feature.description, |label| &label.description)
            .clone(),
        recommendation: feature.recommendation,
        privilege: if feature.apply.iter().any(|change| needs_admin(&change.key)) {
            Privilege::Elevated
        } else {
            Privilege::Standard
        },
        kind: ChangeKind::Registry,
        target: feature
            .apply
            .first()
            .map(|change| change.key.clone())
            .unwrap_or_default(),
        windows11_only: false,
        choice: label.and_then(|label| label.choice.clone()),
    }
}

fn item_for_app(app: &CatalogApp) -> DebloatItem {
    let label = labels().apps.get(&app.package);
    DebloatItem {
        id: app.id.clone(),
        category: label.map_or(&app.category, |label| &label.group).clone(),
        name: label.map_or(&app.name, |label| &label.name).clone(),
        description: label
            .map_or(&app.description, |label| &label.description)
            .clone(),
        recommendation: app.recommendation,
        privilege: Privilege::Standard,
        kind: ChangeKind::Appx,
        target: app.package.clone(),
        windows11_only: false,
        choice: None,
    }
}

pub fn catalog() -> Vec<DebloatItem> {
    let file = catalog_file();
    let mut items: Vec<DebloatItem> = all_features().map(item_for_feature).collect();
    items.extend(extras_file().tasks.iter().map(item_for_task));
    items.extend(file.apps.iter().map(item_for_app));
    items
}

pub fn build_plan(ids: &[String], now_ms: i64) -> Result<DebloatPlan, DebloatError> {
    let file = catalog_file();
    let mut items = Vec::new();
    let mut changes = Vec::new();
    for id in ids {
        if let Some(feature) = all_features().find(|feature| &feature.id == id) {
            items.push(item_for_feature(feature));
            for change in &feature.apply {
                changes.push(RegistryChange {
                    item_id: feature.id.clone(),
                    key: change.key.clone(),
                    value_name: change.name.clone(),
                    value: change.value.clone(),
                });
            }
        } else if let Some(task) = extras_file().tasks.iter().find(|task| &task.id == id) {
            items.push(item_for_task(task));
        } else if let Some(app) = file.apps.iter().find(|app| &app.id == id) {
            items.push(item_for_app(app));
        } else {
            return Err(DebloatError::Unknown(id.clone()));
        }
    }
    Ok(DebloatPlan {
        plan_id: format!("debloat-{now_ms}-{}", items.len()),
        items,
        changes,
        created_at_ms: now_ms,
    })
}


pub struct DebloatBackups {
    dir: PathBuf,
}

impl DebloatBackups {
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self) -> PathBuf {
        self.dir.join("debloat-backups.json")
    }

    pub fn load(&self) -> Vec<DebloatBackup> {
        self.load_for_change().unwrap_or_default()
    }

    fn load_for_change(&self) -> Result<Vec<DebloatBackup>, DebloatError> {
        let text = match std::fs::read(self.path()) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        serde_json::from_slice(&text).map_err(|error| {
            DebloatError::Storage(std::io::Error::other(format!(
                "{} is damaged ({error}); rename it to start with new backups",
                self.path().display()
            )))
        })
    }

    fn save(&self, backups: &[DebloatBackup]) -> Result<(), DebloatError> {
        use std::io::Write;
        let temp = self.dir.join("debloat-backups.json.tmp");
        let text = serde_json::to_vec_pretty(backups).map_err(std::io::Error::other)?;
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(&text)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, self.path())?;
        Ok(())
    }

    pub fn revert(&self, item_id: &str) -> Result<bool, DebloatError> {
        let _guard = change_lock();
        let mut backups = self.load_for_change()?;
        let mut restored = 0;
        while let Some(index) = backups.iter().rposition(|backup| backup.item_id == item_id) {
            let backup = backups.remove(index);
            if let Some(task) = backup.key.strip_prefix(TASK_PREFIX) {
                tasks::set_enabled(task, backup.original.as_deref() != Some("disabled"))
                    .map_err(DebloatError::Registry)?;
            } else {
                let key = with_hive(item_id, &backup.key);
                registry::write_backup(&key, &backup.value_name, backup.original.as_deref())
                    .map_err(DebloatError::Registry)?;
            }
            restored += 1;
        }
        if restored == 0 {
            return Ok(false);
        }
        self.save(&backups)?;
        Ok(true)
    }
}

fn change_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|held| held.into_inner())
}

fn with_hive(item_id: &str, key: &str) -> String {
    if key.starts_with("HK") {
        return key.to_owned();
    }
    let lower = key.to_ascii_lowercase();
    all_features()
        .filter(|feature| feature.id == item_id)
        .flat_map(|feature| &feature.apply)
        .filter(|change| change.value == "deleteKey")
        .find_map(|change| {
            let (hive, rest) = change.key.split_once('\\')?;
            lower
                .starts_with(&rest.to_ascii_lowercase())
                .then(|| format!("{hive}\\{key}"))
        })
        .unwrap_or_else(|| key.to_owned())
}


fn value_matches(target: &str, current: Option<&str>) -> bool {
    if target == "delete" {
        return current.is_none();
    }
    let Some(current) = current else {
        return false;
    };
    let Some(raw) = current.strip_prefix("raw:") else {
        return current == target;
    };
    let Some((kind, hex)) = raw.split_once(':') else {
        return false;
    };
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .filter_map(|index| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok())
        .collect();
    if let Some(number) = target.strip_prefix("dword:") {
        let Ok(number) = number.parse::<u32>() else {
            return false;
        };
        return kind == "4"
            && bytes.len() >= 4
            && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == number;
    }
    if let Some(target_hex) = target.strip_prefix("binary:") {
        return kind == "3" && hex.eq_ignore_ascii_case(target_hex);
    }
    let text = target.strip_prefix("string:").unwrap_or(target);
    if kind != "1" && kind != "2" {
        return false;
    }
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units) == text
}

pub fn in_effect() -> Vec<String> {
    let mut ids: Vec<String> = all_features()
        .filter(|feature| {
            !feature.apply.is_empty()
                && feature.apply.iter().all(|change| {
                    if change.value == "deleteKey" {
                        registry::snapshot_key(&change.key).is_ok_and(|values| values.is_empty())
                    } else {
                        registry::read_raw(&change.key, &change.name)
                            .is_ok_and(|current| value_matches(&change.value, current.as_deref()))
                    }
                })
        })
        .map(|feature| feature.id.clone())
        .collect();
    ids.extend(
        extras_file()
            .tasks
            .iter()
            .filter(|task| {
                let states: Vec<Option<bool>> = task
                    .tasks
                    .iter()
                    .filter_map(|path| tasks::is_enabled(path).ok())
                    .collect();
                states.iter().any(Option::is_some)
                    && states.iter().all(|state| *state != Some(true))
            })
            .map(|task| task.id.clone()),
    );
    ids
}

pub fn installed_apps() -> Option<Vec<String>> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-AppxPackage | ForEach-Object { $_.Name }",
            ])
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        output.status.success().then(|| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(|line| line.trim().to_ascii_lowercase())
                .filter(|line| !line.is_empty())
                .collect()
        })
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn app_installed(target: &str, installed: &[String]) -> bool {
    target
        .split(',')
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty())
        .any(|name| installed.iter().any(|package| package.starts_with(&name)))
}


pub fn apply(
    plan: &DebloatPlan,
    backups: &DebloatBackups,
    now_ms: i64,
) -> Result<DebloatReport, DebloatError> {
    let _guard = change_lock();
    let mut saved = Saved {
        list: backups.load_for_change()?,
        store: backups,
    };
    let mut receipts = Vec::new();
    for item in &plan.items {
        let result = if item.kind == ChangeKind::Appx {
            remove_app(&item.target).map(|()| "app package removed".to_owned())
        } else if item.kind == ChangeKind::ScheduledTask {
            apply_tasks(item, &mut saved, now_ms)
        } else {
            let changes: Vec<&RegistryChange> = plan
                .changes
                .iter()
                .filter(|change| change.item_id == item.id)
                .collect();
            apply_item(item, &changes, &mut saved, now_ms)
        };
        match result {
            Ok(detail) => receipts.push(DebloatReceipt {
                item_id: item.id.clone(),
                applied: true,
                detail,
            }),
            Err(error) => receipts.push(DebloatReceipt {
                item_id: item.id.clone(),
                applied: false,
                detail: error.to_string(),
            }),
        }
    }
    let applied_count = receipts.iter().filter(|receipt| receipt.applied).count();
    let failed_count = receipts.len() - applied_count;
    Ok(DebloatReport {
        plan_id: plan.plan_id.clone(),
        receipts,
        applied_count,
        failed_count,
    })
}

struct Saved<'a> {
    list: Vec<DebloatBackup>,
    store: &'a DebloatBackups,
}

impl Saved<'_> {
    fn add(&mut self, backups: Vec<DebloatBackup>) -> Result<(), DebloatError> {
        if backups.is_empty() {
            return Ok(());
        }
        let before = self.list.len();
        self.list.extend(backups);
        self.store
            .save(&self.list)
            .inspect_err(|_| self.list.truncate(before))
    }

    fn forget(&mut self, count: usize) {
        self.list.truncate(self.list.len() - count);
        let _ = self.store.save(&self.list);
    }
}

fn apply_item(
    item: &DebloatItem,
    changes: &[&RegistryChange],
    saved: &mut Saved,
    now_ms: i64,
) -> Result<String, DebloatError> {
    if changes.is_empty() {
        return Err(DebloatError::Unknown(item.id.clone()));
    }
    let mut applied = 0usize;
    for (index, change) in changes.iter().enumerate() {
        if change.value == "deleteKey" {
            let snapshot = registry::snapshot_key(&change.key).map_err(DebloatError::Registry)?;
            let backups: Vec<DebloatBackup> = snapshot
                .iter()
                .cloned()
                .enumerate()
                .map(|(offset, (key, value_name, original))| DebloatBackup {
                    id: format!("{}-{now_ms}-{index}-{offset}", item.id),
                    item_id: item.id.clone(),
                    applied_at_ms: now_ms,
                    key,
                    value_name,
                    original,
                })
                .collect();
            let count = backups.len();
            saved.add(backups)?;
            if let Err(error) = registry::delete_key(&change.key) {
                if registry::snapshot_key(&change.key).is_ok_and(|now| now == snapshot) {
                    saved.forget(count);
                }
                return Err(DebloatError::Registry(error));
            }
            applied += 1;
            continue;
        }
        let original =
            registry::read_raw(&change.key, &change.value_name).map_err(DebloatError::Registry)?;
        saved.add(vec![DebloatBackup {
            id: format!("{}-{now_ms}-{index}", item.id),
            item_id: item.id.clone(),
            applied_at_ms: now_ms,
            key: change.key.clone(),
            value_name: change.value_name.clone(),
            original,
        }])?;
        if let Err(error) = registry::write(&change.key, &change.value_name, &change.value) {
            saved.forget(1);
            return Err(DebloatError::Registry(error));
        }
        applied += 1;
    }
    Ok(format!("{applied} registry value(s) updated"))
}

const EMPTY_KEY: &str = "emptykey";

const TASK_PREFIX: &str = "TASK:";

fn apply_tasks(item: &DebloatItem, saved: &mut Saved, now_ms: i64) -> Result<String, DebloatError> {
    let task = extras_file()
        .tasks
        .iter()
        .find(|task| task.id == item.id)
        .ok_or_else(|| DebloatError::Unknown(item.id.clone()))?;
    let mut disabled = 0;
    let mut missing = 0;
    for (index, path) in task.tasks.iter().enumerate() {
        let Some(enabled) = tasks::is_enabled(path).map_err(DebloatError::Registry)? else {
            missing += 1;
            continue;
        };
        saved.add(vec![DebloatBackup {
            id: format!("{}-{now_ms}-{index}", item.id),
            item_id: item.id.clone(),
            applied_at_ms: now_ms,
            key: format!("{TASK_PREFIX}{path}"),
            value_name: String::new(),
            original: Some(if enabled { "enabled" } else { "disabled" }.to_owned()),
        }])?;
        if let Err(error) = tasks::set_enabled(path, false) {
            saved.forget(1);
            return Err(DebloatError::Registry(error));
        }
        disabled += 1;
    }
    if disabled == 0 && missing > 0 {
        return Err(DebloatError::Registry(
            "none of these tasks exist on this PC".to_owned(),
        ));
    }
    Ok(format!("{disabled} scheduled task(s) disabled"))
}

mod tasks {

    #[cfg(windows)]
    fn schtasks(args: &[&str]) -> Result<std::process::Output, String> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("schtasks.exe")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|error| error.to_string())
    }

    #[cfg(windows)]
    pub fn is_enabled(path: &str) -> Result<Option<bool>, String> {
        let output = schtasks(&["/Query", "/TN", path, "/XML"])?;
        if !output.status.success() {
            return Ok(None);
        }
        let text: String = String::from_utf8_lossy(&output.stdout)
            .chars()
            .filter(|c| *c != '\0')
            .collect();
        Ok(Some(!enabled_false(&text)))
    }

    #[cfg(windows)]
    pub fn set_enabled(path: &str, enabled: bool) -> Result<(), String> {
        let flag = if enabled { "/ENABLE" } else { "/DISABLE" };
        let output = schtasks(&["/Change", "/TN", path, flag])?;
        if output.status.success() {
            Ok(())
        } else {
            let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            Err(if message.is_empty() {
                format!("could not change task {path} (administrator rights needed)")
            } else {
                message
            })
        }
    }

    pub fn enabled_false(xml: &str) -> bool {
        let Some(settings) = xml.find("<Settings>") else {
            return false;
        };
        let end = xml[settings..]
            .find("</Settings>")
            .map_or(xml.len(), |offset| settings + offset);
        let block = &xml[settings..end];
        let mut depth = 0i32;
        let mut index = 0;
        while index < block.len() {
            let rest = &block[index..];
            if rest.starts_with("<Enabled>") && depth == 1 {
                return rest["<Enabled>".len()..].trim_start().starts_with("false");
            }
            if rest.starts_with("</") {
                depth -= 1;
            } else if rest.starts_with('<') && !rest.starts_with("<!") && !rest.starts_with("<?") {
                let close = rest.find('>').unwrap_or(rest.len());
                if !rest[..close].ends_with('/') {
                    depth += 1;
                }
            }
            index += rest.chars().next().map_or(1, char::len_utf8);
        }
        false
    }

    #[cfg(not(windows))]
    pub fn is_enabled(_path: &str) -> Result<Option<bool>, String> {
        Ok(None)
    }

    #[cfg(not(windows))]
    pub fn set_enabled(_path: &str, _enabled: bool) -> Result<(), String> {
        Err("scheduled tasks are only supported on Windows".to_owned())
    }
}

fn remove_app(package: &str) -> Result<(), DebloatError> {
    #[cfg(windows)]
    {
        if package.contains('\'') || package.contains('"') {
            return Err(DebloatError::Appx("invalid package name".to_owned()));
        }
        let names: Vec<String> = package
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| format!("'{name}*'"))
            .collect();
        let names = names.join(",");
        let script = format!(
            "$p = {names} | ForEach-Object {{ Get-AppxPackage -Name $_ -ErrorAction SilentlyContinue }}; \
             if (-not $p) {{ Write-Error 'package is not installed for this user'; exit 3 }}; \
             $p | Remove-AppxPackage -ErrorAction Stop"
        );
        use std::os::windows::process::CommandExt;
        let output = std::process::Command::new("powershell")
            .creation_flags(0x0800_0000)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .output()
            .map_err(|error| DebloatError::Appx(error.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(DebloatError::Appx(if stderr.is_empty() {
                format!("package {package} could not be removed")
            } else {
                stderr
            }))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = package;
        Err(DebloatError::Appx(
            "app removal is only supported on Windows".to_owned(),
        ))
    }
}


#[cfg(windows)]
mod registry {
    use winreg::RegKey;
    use winreg::RegValue;
    use winreg::enums::{
        HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, HKEY_USERS, KEY_READ, KEY_WRITE,
        RegType,
    };

    #[derive(Clone, Copy)]
    enum Hive {
        CurrentUser,
        LocalMachine,
        ClassesRoot,
        Users,
    }

    impl Hive {
        fn handle(self) -> winreg::HKEY {
            match self {
                Hive::CurrentUser => HKEY_CURRENT_USER,
                Hive::LocalMachine => HKEY_LOCAL_MACHINE,
                Hive::ClassesRoot => HKEY_CLASSES_ROOT,
                Hive::Users => HKEY_USERS,
            }
        }
    }

    fn split_key(key: &str) -> Result<(Hive, &str), String> {
        let (hive, rest) = key.split_once('\\').unwrap_or((key, ""));
        let hive = match hive.trim().to_ascii_uppercase().as_str() {
            "HKEY_CURRENT_USER" | "HKCU" => Hive::CurrentUser,
            "HKEY_LOCAL_MACHINE" | "HKLM" => Hive::LocalMachine,
            "HKEY_CLASSES_ROOT" | "HKCR" => Hive::ClassesRoot,
            "HKEY_USERS" | "HKU" => Hive::Users,
            other => return Err(format!("unsupported registry hive: {other}")),
        };
        Ok((hive, rest))
    }

    fn value_name(name: &str) -> &str {
        if name == "@" { "" } else { name }
    }

    fn reg_type_to(vtype: RegType) -> u32 {
        vtype as u32
    }

    fn reg_type_from(raw: u32) -> RegType {
        match raw {
            1 => RegType::REG_SZ,
            2 => RegType::REG_EXPAND_SZ,
            3 => RegType::REG_BINARY,
            4 => RegType::REG_DWORD,
            7 => RegType::REG_MULTI_SZ,
            11 => RegType::REG_QWORD,
            _ => RegType::REG_NONE,
        }
    }

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn from_hex(text: &str) -> Result<Vec<u8>, String> {
        if !text.len().is_multiple_of(2) {
            return Err("odd hex payload".to_owned());
        }
        (0..text.len())
            .step_by(2)
            .map(|index| {
                u8::from_str_radix(&text[index..index + 2], 16).map_err(|error| error.to_string())
            })
            .collect()
    }

    fn serialize_raw(raw: &RegValue) -> String {
        format!(
            "raw:{}:{}",
            reg_type_to(raw.vtype.clone()),
            to_hex(&raw.bytes)
        )
    }

    pub fn read_raw(path: &str, name: &str) -> Result<Option<String>, String> {
        let (hive, subkey) = split_key(path)?;
        let root = RegKey::predef(hive.handle());
        let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ) else {
            return Ok(None);
        };
        match key.get_raw_value(value_name(name)) {
            Ok(raw) => Ok(Some(serialize_raw(&raw))),
            Err(_) => Ok(None),
        }
    }

    pub fn write(path: &str, name: &str, value: &str) -> Result<(), String> {
        let (hive, subkey) = split_key(path)?;
        let root = RegKey::predef(hive.handle());
        let name = value_name(name);
        if value == "delete" {
            let result = root
                .open_subkey_with_flags(subkey, KEY_WRITE)
                .and_then(|key| key.delete_value(name));
            return match result {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(error.to_string())
                }
                _ => Ok(()),
            };
        }
        let (key, _) = root
            .create_subkey_with_flags(subkey, KEY_READ | KEY_WRITE)
            .map_err(|error| error.to_string())?;
        if value == super::EMPTY_KEY {
            return Ok(());
        }
        if let Some(hex) = value.strip_prefix("binary:") {
            let bytes = from_hex(hex)?;
            return key
                .set_raw_value(
                    name,
                    &RegValue {
                        bytes: bytes.into(),
                        vtype: RegType::REG_BINARY,
                    },
                )
                .map_err(|error| error.to_string());
        }
        if let Some(number) = value.strip_prefix("dword:") {
            let number: u32 = number
                .parse()
                .map_err(|error: std::num::ParseIntError| error.to_string())?;
            return key
                .set_value(name, &number)
                .map_err(|error| error.to_string());
        }
        if let Some(text) = value.strip_prefix("string:") {
            return key
                .set_value(name, &text)
                .map_err(|error| error.to_string());
        }
        key.set_value(name, &value)
            .map_err(|error| error.to_string())
    }

    pub fn write_backup(path: &str, name: &str, original: Option<&str>) -> Result<(), String> {
        let Some(original) = original else {
            return write(path, name, "delete");
        };
        if let Some(rest) = original.strip_prefix("raw:") {
            let (raw_type, hex) = rest.split_once(':').unwrap_or(("1", rest));
            let raw_type: u32 = raw_type
                .parse()
                .map_err(|error: std::num::ParseIntError| error.to_string())?;
            let bytes = from_hex(hex)?;
            let (hive, subkey) = split_key(path)?;
            let root = RegKey::predef(hive.handle());
            let (key, _) = root
                .create_subkey_with_flags(subkey, KEY_READ | KEY_WRITE)
                .map_err(|error| error.to_string())?;
            return key
                .set_raw_value(
                    value_name(name),
                    &RegValue {
                        bytes: bytes.into(),
                        vtype: reg_type_from(raw_type),
                    },
                )
                .map_err(|error| error.to_string());
        }
        write(path, name, original)
    }

    pub fn snapshot_key(path: &str) -> Result<Vec<(String, String, Option<String>)>, String> {
        let (hive, subkey) = split_key(path)?;
        let root = RegKey::predef(hive.handle());
        let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ) else {
            return Ok(Vec::new());
        };
        let mut values = Vec::new();
        collect(&key, path, &mut values)?;
        Ok(values)
    }

    fn collect(
        key: &RegKey,
        path: &str,
        values: &mut Vec<(String, String, Option<String>)>,
    ) -> Result<(), String> {
        let before = values.len();
        for item in key.enum_values() {
            let (name, raw) = item.map_err(|error| error.to_string())?;
            values.push((path.to_owned(), name, Some(serialize_raw(&raw))));
        }
        if values.len() == before {
            let empty = Some(super::EMPTY_KEY.to_owned());
            values.push((path.to_owned(), String::new(), empty));
        }
        for item in key.enum_keys() {
            let name = item.map_err(|error| error.to_string())?;
            let child = key
                .open_subkey_with_flags(&name, KEY_READ)
                .map_err(|error| error.to_string())?;
            collect(&child, &format!("{path}\\{name}"), values)?;
        }
        Ok(())
    }

    pub fn delete_key(path: &str) -> Result<(), String> {
        let (hive, subkey) = split_key(path)?;
        let root = RegKey::predef(hive.handle());
        match root.delete_subkey_all(subkey) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }
}

#[cfg(not(windows))]
mod registry {
    use std::sync::Mutex;

    static STORE: Mutex<Option<std::collections::HashMap<(String, String), String>>> =
        Mutex::new(None);

    fn with_store<T>(
        f: impl FnOnce(&mut std::collections::HashMap<(String, String), String>) -> T,
    ) -> T {
        let mut guard = STORE.lock().unwrap();
        f(guard.get_or_insert_with(std::collections::HashMap::new))
    }

    pub fn read_raw(path: &str, name: &str) -> Result<Option<String>, String> {
        Ok(with_store(|map| {
            map.get(&(path.into(), name.into())).cloned()
        }))
    }

    pub fn write(path: &str, name: &str, value: &str) -> Result<(), String> {
        with_store(|map| {
            let key = (path.into(), name.into());
            if value == "delete" {
                map.remove(&key);
            } else {
                map.insert(key, value.into());
            }
        });
        Ok(())
    }

    pub fn write_backup(path: &str, name: &str, original: Option<&str>) -> Result<(), String> {
        match original {
            Some(original) => write(path, name, original),
            None => write(path, name, "delete"),
        }
    }

    pub fn snapshot_key(_path: &str) -> Result<Vec<(String, String, Option<String>)>, String> {
        Ok(Vec::new())
    }

    pub fn delete_key(_path: &str) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_unique_ids_and_is_well_formed() {
        let all = catalog();
        assert!(all.len() > 200, "the full Win11Debloat catalog is imported");
        let mut ids = std::collections::HashSet::new();
        for item in &all {
            assert!(ids.insert(item.id.clone()), "duplicate id {}", item.id);
            assert!(!item.name.is_empty());
            assert!(!item.category.is_empty());
        }
        assert!(all.iter().any(|item| item.kind == ChangeKind::Appx));
        assert!(all.iter().any(|item| item.kind == ChangeKind::Registry));
        assert!(all.iter().any(|item| item.privilege == Privilege::Elevated));
        assert!(all.iter().any(|item| item.privilege == Privilege::Standard));
    }

    #[test]
    fn every_item_has_a_readable_name() {
        for item in catalog() {
            assert_ne!(
                item.description, item.name,
                "{} has no description",
                item.id
            );
            if item.kind == ChangeKind::Appx {
                assert!(
                    labels().apps.contains_key(&item.target),
                    "{} is not labeled",
                    item.id
                );
            } else {
                assert!(item.name.contains(' '), "{} is not labeled", item.id);
            }
        }
        let file = catalog_file();
        for id in labels().features.keys() {
            assert!(
                file.features.iter().any(|feature| &feature.id == id),
                "stale label {id}"
            );
        }
        for package in labels().apps.keys() {
            assert!(
                file.apps.iter().any(|app| &app.package == package),
                "stale label {package}"
            );
        }
    }

    #[test]
    fn choice_groups_have_alternatives() {
        let mut groups = std::collections::HashMap::<String, usize>::new();
        for item in catalog() {
            if let Some(choice) = item.choice {
                *groups.entry(choice).or_default() += 1;
            }
        }
        assert!(groups.contains_key("alttab"));
        assert!(groups.values().all(|count| *count >= 2), "{groups:?}");
    }

    #[test]
    fn registry_targets_compare_with_raw_values() {
        assert!(value_matches("dword:1", Some("raw:4:01000000")));
        assert!(!value_matches("dword:1", Some("raw:4:00000000")));
        assert!(!value_matches("dword:1", None));
        assert!(value_matches("delete", None));
        assert!(!value_matches("delete", Some("raw:4:00000000")));
        assert!(value_matches(
            "string:Deny",
            Some("raw:1:440065006e0079000000")
        ));
        assert!(value_matches("binary:0aFF", Some("raw:3:0aff")));
        assert!(!value_matches("binary:0aff", Some("raw:4:0aff0000")));
    }

    #[test]
    fn apps_match_like_removal_does() {
        let installed = vec![
            "microsoft.bingnews".to_owned(),
            "spotifyab.spotifymusic".to_owned(),
        ];
        assert!(app_installed("Microsoft.BingNews", &installed));
        assert!(app_installed(
            "Microsoft.PCManager,SpotifyAB.SpotifyMusic",
            &installed
        ));
        assert!(!app_installed("Microsoft.BingSports", &installed));
    }

    #[test]
    fn empty_selection_yields_empty_plan() {
        let plan = build_plan(&[], 1).unwrap();
        assert!(plan.items.is_empty() && plan.changes.is_empty());
    }

    #[test]
    fn multi_value_items_plan_every_change() {
        let all = catalog();
        let multi = all
            .iter()
            .filter(|item| item.kind == ChangeKind::Registry)
            .max_by_key(|item| {
                build_plan(std::slice::from_ref(&item.id), 1)
                    .map(|plan| plan.changes.len())
                    .unwrap_or(0)
            })
            .unwrap();
        let plan = build_plan(std::slice::from_ref(&multi.id), 1).unwrap();
        assert!(
            plan.changes.len() > 1,
            "the largest feature has several registry values"
        );
        assert!(plan.changes.iter().all(|change| change.item_id == multi.id));
    }

    #[test]
    fn apply_backs_up_and_revert_restores() {
        let dir = std::env::temp_dir().join(format!("debloat-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let backups = DebloatBackups::open(&dir);

        let key = r"HKEY_CURRENT_USER\Software\Puffy\tests";
        registry::write(key, "Seeded", "string:original").unwrap();
        let seeded = registry::read_raw(key, "Seeded").unwrap();
        let item = DebloatItem {
            id: "test-item".to_owned(),
            category: "Test".to_owned(),
            name: "Test item".to_owned(),
            description: String::new(),
            recommendation: Recommendation::Safe,
            privilege: Privilege::Standard,
            kind: ChangeKind::Registry,
            target: key.to_owned(),
            windows11_only: false,
            choice: None,
        };
        let plan = DebloatPlan {
            plan_id: "test-plan".to_owned(),
            items: vec![item],
            changes: vec![
                RegistryChange {
                    item_id: "test-item".to_owned(),
                    key: key.to_owned(),
                    value_name: "Seeded".to_owned(),
                    value: "string:changed".to_owned(),
                },
                RegistryChange {
                    item_id: "test-item".to_owned(),
                    key: key.to_owned(),
                    value_name: "Fresh".to_owned(),
                    value: "dword:7".to_owned(),
                },
            ],
            created_at_ms: 1,
        };

        let report = apply(&plan, &backups, 1).unwrap();
        assert_eq!(report.failed_count, 0, "{:?}", report.receipts);
        assert_eq!(report.applied_count, 1);
        assert!(registry::read_raw(key, "Fresh").unwrap().is_some());

        assert!(backups.revert("test-item").unwrap());
        assert_eq!(registry::read_raw(key, "Seeded").unwrap(), seeded);
        assert_eq!(registry::read_raw(key, "Fresh").unwrap(), None);
        assert!(
            !backups.revert("test-item").unwrap(),
            "nothing left to restore"
        );

        registry::delete_key(key).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_list_of_backups_is_never_written_over() {
        let dir = std::env::temp_dir().join(format!("debloat-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let backups = DebloatBackups::open(&dir);
        std::fs::write(backups.path(), "[{").unwrap();
        let plan = build_plan(&[], 1).unwrap();
        assert!(apply(&plan, &backups, 1).is_err());
        assert!(backups.revert("anything").is_err());
        assert_eq!(std::fs::read(backups.path()).unwrap(), b"[{");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_deleted_key_comes_back_with_everything_in_it() {
        let dir = std::env::temp_dir().join(format!("debloat-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let backups = DebloatBackups::open(&dir);
        let key = r"HKEY_CURRENT_USER\Software\Puffy\tests-key";
        registry::write(key, "@", "string:default").unwrap();
        registry::write(&format!(r"{key}\Sub"), "Number", "dword:3").unwrap();
        registry::write(&format!(r"{key}\Empty"), "", EMPTY_KEY).unwrap();
        let before = registry::snapshot_key(key).unwrap();
        assert_eq!(before.len(), 3);
        let mut item = catalog().remove(0);
        item.id = "test-key".to_owned();
        item.kind = ChangeKind::Registry;
        let change = RegistryChange {
            item_id: item.id.clone(),
            key: key.to_owned(),
            value_name: String::new(),
            value: "deleteKey".to_owned(),
        };
        let plan = DebloatPlan {
            plan_id: "test-key".to_owned(),
            items: vec![item],
            changes: vec![change.clone(), change],
            created_at_ms: 1,
        };
        let report = apply(&plan, &backups, 1).unwrap();
        assert_eq!(report.failed_count, 0, "{:?}", report.receipts);
        assert!(registry::snapshot_key(key).unwrap().is_empty());
        assert!(backups.revert("test-key").unwrap());
        assert_eq!(registry::snapshot_key(key).unwrap(), before);
        registry::delete_key(key).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn backups_without_a_hive_find_theirs() {
        let (item, change) = all_features()
            .find_map(|feature| {
                let change = feature.apply.iter().find(|c| c.value == "deleteKey")?;
                Some((feature.id.clone(), change.key.clone()))
            })
            .expect("some tweaks delete a key");
        let (_, rest) = change.split_once('\\').unwrap();
        assert_eq!(with_hive(&item, rest), change);
        assert_eq!(with_hive(&item, &change), change);
    }

    #[test]
    fn presets_reference_only_reversible_items() {
        let catalog = catalog();
        for preset in presets() {
            assert!(!preset.item_ids.is_empty());
            for id in &preset.item_ids {
                let item = catalog
                    .iter()
                    .find(|item| &item.id == id)
                    .unwrap_or_else(|| panic!("{id} missing"));
                assert_ne!(
                    item.kind,
                    ChangeKind::Appx,
                    "{id}: presets must not remove apps"
                );
                assert_ne!(
                    item.recommendation,
                    Recommendation::Danger,
                    "{id}: no dangerous items in presets"
                );
            }
        }
    }

    #[test]
    fn presets_nest() {
        let all = presets();
        let ids = |name: &str| all.iter().find(|p| p.id == name).unwrap().item_ids.clone();
        let (light, balanced, aggressive) = (ids("light"), ids("balanced"), ids("aggressive"));
        assert!(light.iter().all(|id| balanced.contains(id)));
        assert!(balanced.iter().all(|id| aggressive.contains(id)));
    }

    #[test]
    fn extras_are_planned_like_catalog_items() {
        let plan = build_plan(&["svc-diagtrack".into(), "task-ceip".into()], 1).unwrap();
        assert_eq!(plan.items.len(), 2);
        assert_eq!(plan.changes.len(), 1);
        assert!(plan.changes[0].key.ends_with(r"Services\DiagTrack"));
        assert_eq!(plan.items[1].kind, ChangeKind::ScheduledTask);
    }

    #[test]
    fn task_xml_enabled_flag_ignores_nested_blocks() {
        let enabled = "<Task><Settings><IdleSettings><Enabled>false</Enabled></IdleSettings><Enabled>true</Enabled></Settings></Task>";
        let disabled = "<Task><Triggers><BootTrigger><Enabled>true</Enabled></BootTrigger></Triggers><Settings><Enabled>false</Enabled></Settings></Task>";
        let implicit = "<Task><Settings><Priority>7</Priority></Settings></Task>";
        assert!(!tasks::enabled_false(enabled));
        assert!(tasks::enabled_false(disabled));
        assert!(!tasks::enabled_false(implicit));
    }
}
