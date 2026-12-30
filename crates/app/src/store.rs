// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::io::{Error, ErrorKind, Write};
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

fn read_text(path: &Path) -> Result<Option<String>, Error> {
    let mut last = None;
    for wait in [0, 50, 150, 400] {
        std::thread::sleep(Duration::from_millis(wait));
        match std::fs::read(path) {
            Ok(bytes) => return Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| Error::other("the file can't be read")))
}

pub fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let name = || path.file_name().unwrap_or_default().to_string_lossy();
    match read_text(path) {
        Ok(None) => Ok(None),
        Ok(Some(text)) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| format!("{} is damaged: {error}", name())),
        Err(error) => Err(format!("{} can't be read: {error}", name())),
    }
}

pub fn read_settings<T: DeserializeOwned + Serialize + Default>(path: &Path) -> T {
    let text = match read_text(path) {
        Ok(None) => return T::default(),
        Ok(Some(text)) => text,
        Err(error) => {
            tracing::warn!(%error, "settings can't be read, using defaults");
            keep_bad(path);
            return T::default();
        }
    };
    if let Ok(settings) = serde_json::from_str(&text) {
        return settings;
    }
    tracing::warn!("settings are damaged, keeping what makes sense");
    keep_bad(path);
    let Ok(Value::Object(found)) = serde_json::from_str::<Value>(&text) else {
        return T::default();
    };
    let Ok(Value::Object(mut good)) = serde_json::to_value(T::default()) else {
        return T::default();
    };
    let fits = |values: &Map<String, Value>| T::deserialize(Value::Object(values.clone())).is_ok();
    for (name, value) in found {
        let before = good.insert(name.clone(), value);
        if !fits(&good) {
            match before {
                Some(before) => good.insert(name, before),
                None => good.remove(&name),
            };
        }
    }
    T::deserialize(Value::Object(good)).unwrap_or_default()
}

fn keep_bad(path: &Path) {
    let _ = std::fs::copy(path, path.with_extension("json.bad"));
}

pub fn write(path: &Path, value: &impl Serialize) -> Result<(), Error> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let text = serde_json::to_vec_pretty(value).map_err(Error::other)?;
    let temp = path.with_extension("json.tmp");
    let mut file = std::fs::File::create(&temp)?;
    file.write_all(&text)?;
    file.sync_all()?;
    drop(file);
    replace(&temp, path)
}

fn replace(from: &Path, to: &Path) -> Result<(), Error> {
    for wait in [10, 40, 150, 400] {
        match std::fs::rename(from, to) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                std::thread::sleep(Duration::from_millis(wait));
            }
            result => return result,
        }
    }
    std::fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    struct Sample {
        theme: String,
        size: u32,
        on: bool,
    }
    impl Default for Sample {
        fn default() -> Self {
            Self {
                theme: "light".to_owned(),
                size: 1,
                on: true,
            }
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("app-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn one_wrong_value_does_not_reset_the_others() {
        let folder = scratch("salvage");
        let file = folder.join("settings.json");
        std::fs::write(&file, r#"{"theme":"dark","size":"big","on":false}"#).unwrap();
        let settings: Sample = read_settings(&file);
        assert_eq!(
            (settings.theme.as_str(), settings.size, settings.on),
            ("dark", 1, false)
        );
        assert!(folder.join("settings.json.bad").exists(), "nothing is lost");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_file_is_not_an_empty_one() {
        let folder = scratch("damaged");
        let file = folder.join("backups.json");
        assert_eq!(read::<Vec<u32>>(&file), Ok(None));
        std::fs::write(&file, "[1, 2").unwrap();
        assert!(read::<Vec<u32>>(&file).is_err());
        write(&file, &vec![1, 2]).unwrap();
        assert_eq!(read::<Vec<u32>>(&file), Ok(Some(vec![1, 2])));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
