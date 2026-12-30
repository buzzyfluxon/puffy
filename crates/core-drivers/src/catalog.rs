// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use base64::Engine;
use sha2::Digest;

use crate::online::{between, client, compare, plain, read, strip_tags, text, unescape, us_date};
use crate::{DeviceDriver, DriverCategory, DriverOffer, OfferSource, problems, run_hidden};

const SITE: &str = "https://www.catalog.update.microsoft.com";
pub const PREFIX: &str = "catalog:";
const PAGE_LIMIT: u64 = 8 * 1024 * 1024;
const PACKAGE_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const WORKERS: usize = 4;
const LOOKS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsVersion {
    pub eleven: bool,
    pub release: u32,
}

fn release(text: &str) -> Option<u32> {
    let (year, half) = text.split_once(['H', 'h'])?;
    let half: u32 = half.get(..1)?.parse().ok()?;
    Some(year.parse::<u32>().ok()? * 10 + half)
}

impl WindowsVersion {
    #[cfg(windows)]
    pub fn current() -> Self {
        use winreg::RegKey;
        use winreg::enums::HKEY_LOCAL_MACHINE;
        let key = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let value = |name: &str| {
            key.as_ref()
                .ok()
                .and_then(|key| key.get_value::<String, _>(name).ok())
                .unwrap_or_default()
        };
        let build: u32 = value("CurrentBuildNumber").parse().unwrap_or(0);
        Self {
            eleven: build >= 22_000,
            release: release(&value("DisplayVersion")).unwrap_or(0),
        }
    }

    #[cfg(not(windows))]
    pub fn current() -> Self {
        Self {
            eleven: true,
            release: 252,
        }
    }

    fn fit(self, products: &str) -> Option<u32> {
        products
            .split("Drivers")
            .filter_map(|product| {
                let client = product.contains("Windows - Client");
                let eleven = product.contains("Windows 11");
                if product.contains("Server") || !(product.contains("Windows 1") || client) {
                    return None;
                }
                if !client && eleven != self.eleven {
                    return None;
                }
                let made_for = product
                    .split([' ', ','])
                    .find_map(release)
                    .unwrap_or(1);
                (made_for <= self.release || self.release == 0).then_some(made_for)
            })
            .max()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Row {
    id: String,
    title: String,
    products: String,
    date: Option<String>,
    version: Option<String>,
    size: Option<u64>,
}

fn is_guid(text: &str) -> bool {
    text.len() == 36
        && text
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
}

fn version_in(title: &str) -> Option<String> {
    title
        .rsplit([' ', '(', ')'])
        .find(|word| {
            word.split('.').count() >= 3
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || byte == b'.')
        })
        .map(str::to_owned)
}

fn rows(html: &str) -> Vec<Row> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some((id, after)) = between(rest, "<tr id=\"", "\"") {
        let end = after.find("</tr>").unwrap_or(after.len());
        let (body, next) = after.split_at(end);
        rest = next;
        let Some(id) = id.split('_').next().filter(|id| is_guid(id)) else {
            continue;
        };
        let cells: Vec<String> = body.split("<td").skip(1).map(cell).collect();
        let [_, title, products, _, date, version, size, ..] = cells.as_slice() else {
            continue;
        };
        out.push(Row {
            id: id.to_owned(),
            title: title.clone(),
            products: products.clone(),
            date: us_date(date),
            version: Some(version.clone())
                .filter(|version| version.contains('.'))
                .or_else(|| version_in(title)),
            size: size.rsplit(' ').next().and_then(|bytes| bytes.parse().ok()),
        });
    }
    out
}

fn cell(html: &str) -> String {
    html.split_once('>')
        .map(|(_, inside)| strip_tags(inside))
        .unwrap_or_default()
}

#[derive(Debug, Default, PartialEq)]
struct Details {
    architecture: String,
    hardware: Vec<String>,
    maker: String,
}

fn details(html: &str) -> Details {
    let label = |name: &str| {
        between(html, &format!("{name}:</span>"), "</div>")
            .map(|(value, _)| strip_tags(value))
            .unwrap_or_default()
    };
    let hardware = html
        .split_once("id=\"driverhwIDs\"")
        .map(|(_, rest)| {
            let end = rest.find("boxTitleDetails").unwrap_or(rest.len());
            rest[..end]
                .split("<div")
                .skip(1)
                .map(cell)
                .filter(|id| id.contains('\\'))
                .map(|id| id.to_ascii_uppercase())
                .collect()
        })
        .unwrap_or_default();
    Details {
        architecture: label("Architecture"),
        hardware,
        maker: label("Driver Manufacturer"),
    }
}

fn this_architecture(listed: &str) -> bool {
    let listed = listed.to_ascii_uppercase();
    if cfg!(target_arch = "aarch64") {
        listed.contains("ARM64")
    } else {
        listed.contains("AMD64") || listed.contains("X64")
    }
}

fn chip(device: &DeviceDriver) -> Option<String> {
    let id = device.device_id.to_ascii_uppercase();
    let bus = id.split('\\').next()?;
    if !matches!(bus, "PCI" | "USB" | "HDAUDIO") {
        return None;
    }
    let part = |name: &str| id.split(['\\', '&']).find(|part| part.starts_with(name));
    match (part("VEN_"), part("DEV_"), part("VID_"), part("PID_")) {
        (Some(maker), Some(model), _, _) | (_, _, Some(maker), Some(model)) => {
            Some(format!("{maker}&{model}"))
        }
        _ => None,
    }
}

pub fn worth_asking(device: &DeviceDriver) -> bool {
    use DriverCategory::{Audio, Bluetooth, Display, Network};
    if device.is_virtual || device.problem_code == problems::DISABLED {
        return false;
    }
    if device.device_id.to_ascii_uppercase().contains("VEN_10DE") {
        return false;
    }
    device.is_third_party()
        || device.problem_code == problems::NO_DRIVER
        || matches!(device.category, Audio | Bluetooth | Display | Network)
}

fn updates(device: &DeviceDriver, row: &Row) -> bool {
    let (Some(version), Some(date)) = (&row.version, &row.date) else {
        return false;
    };
    if device.version.is_empty() {
        return true;
    }
    compare(version, &device.version).is_gt()
        && device
            .date
            .as_ref()
            .is_none_or(|installed| date > installed)
}

fn candidates(devices: &[&DeviceDriver], rows: Vec<Row>, windows: WindowsVersion) -> Vec<Row> {
    let mut fitting: Vec<(u32, Row)> = rows
        .into_iter()
        .filter(|row| devices.iter().any(|device| updates(device, row)))
        .filter_map(|row| Some((windows.fit(&row.products)?, row)))
        .collect();
    fitting.sort_by(|(a_fit, a), (b_fit, b)| {
        b.date
            .cmp(&a.date)
            .then_with(|| {
                compare(
                    b.version.as_deref().unwrap_or(""),
                    a.version.as_deref().unwrap_or(""),
                )
            })
            .then(b_fit.cmp(a_fit))
    });
    fitting.into_iter().map(|(_, row)| row).collect()
}

fn look_up(
    http: &reqwest::blocking::Client,
    chip: &str,
    devices: &[&DeviceDriver],
    windows: WindowsVersion,
) -> Result<Vec<(String, DriverOffer)>, String> {
    let words = if windows.eleven {
        "\"Windows 11\""
    } else {
        "\"Windows 10\""
    };
    let url = reqwest::Url::parse_with_params(
        &format!("{SITE}/Search.aspx"),
        &[("q", format!("{chip} {words}"))],
    )
    .map_err(|error| error.to_string())?;
    let html = text(http, url.as_str(), PAGE_LIMIT)?;
    let mut found = Vec::new();
    for row in candidates(devices, rows(&html), windows)
        .into_iter()
        .take(LOOKS)
    {
        let page = format!("{SITE}/ScopedViewInline.aspx?updateid={}", row.id);
        let Ok(html) = text(http, &page, PAGE_LIMIT) else {
            continue;
        };
        let details = details(&html);
        if !this_architecture(&details.architecture) {
            continue;
        }
        for device in devices {
            if found.iter().any(|(id, _)| *id == device.device_id) || !updates(device, &row) {
                continue;
            }
            let Some(hardware) = device
                .hardware_ids
                .iter()
                .find(|id| details.hardware.contains(&id.to_ascii_uppercase()))
            else {
                continue;
            };
            let offer = DriverOffer {
                update_id: format!("{PREFIX}{}", row.id),
                title: row.title.clone(),
                provider: details.maker.clone(),
                manufacturer: details.maker.clone(),
                model: device.name.clone(),
                hardware_id: hardware.clone(),
                class: device.class.clone(),
                version: row.version.clone(),
                date: row.date.clone(),
                size_bytes: row.size,
                description: String::new(),
                source: OfferSource::Catalog,
            };
            found.push((device.device_id.clone(), offer));
        }
        if found.len() == devices.len() {
            break;
        }
    }
    Ok(found)
}

pub fn search(
    devices: &[DeviceDriver],
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<HashMap<String, DriverOffer>, String> {
    let http = client(30)?;
    let windows = WindowsVersion::current();
    let mut chips: Vec<(String, Vec<&DeviceDriver>)> = Vec::new();
    for device in devices.iter().filter(|device| worth_asking(device)) {
        let Some(chip) = chip(device) else { continue };
        match chips.iter_mut().find(|(known, _)| *known == chip) {
            Some((_, list)) => list.push(device),
            None => chips.push((chip, vec![device])),
        }
    }
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let found = Mutex::new(HashMap::new());
    let errors = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(chips.len()) {
            scope.spawn(|| {
                while let Some((chip, list)) = chips.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match look_up(&http, chip, list, windows) {
                        Ok(offers) => {
                            if let Ok(mut found) = found.lock() {
                                found.extend(offers);
                            }
                        }
                        Err(error) => {
                            if let Ok(mut errors) = errors.lock() {
                                errors.push(error);
                            }
                        }
                    }
                    progress(done.fetch_add(1, Ordering::Relaxed) + 1, chips.len());
                }
            });
        }
    });
    let errors = errors.into_inner().unwrap_or_default();
    if !chips.is_empty() && errors.len() == chips.len() {
        return Err(errors.into_iter().next().unwrap_or_default());
    }
    Ok(found.into_inner().unwrap_or_default())
}

fn files(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some((url, after)) = between(rest, "].url = '", "'") {
        let hash = between(after, "].sha256 = '", "'")
            .map(|(hash, _)| hash.to_owned())
            .unwrap_or_default();
        out.push((unescape(url), hash));
        rest = after;
    }
    out
}

fn trusted(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host_str().is_some_and(|host| {
                host.ends_with(".windowsupdate.com") || host.ends_with(".microsoft.com")
            })
    })
}

pub fn download(update_id: &str, dir: &Path) -> Result<PathBuf, String> {
    let id = update_id
        .strip_prefix(PREFIX)
        .filter(|id| is_guid(id))
        .ok_or("Unknown update.")?;
    let http = client(600)?;
    let wanted = serde_json::json!([{ "size": 0, "languages": "", "uidInfo": id, "updateID": id }]);
    let answer = http
        .post(format!("{SITE}/DownloadDialog.aspx"))
        .form(&[("updateIDs", wanted.to_string())])
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| plain(&error))?;
    let html = String::from_utf8_lossy(&read(answer, PAGE_LIMIT)?).into_owned();
    let (url, hash) = files(&html)
        .into_iter()
        .find(|(url, _)| url.to_ascii_lowercase().ends_with(".cab"))
        .ok_or("The catalog no longer has this package. Scan again.")?;
    if !trusted(&url) {
        return Err("The catalog named a download that is not from Microsoft.".into());
    }
    let expected = base64::engine::general_purpose::STANDARD
        .decode(&hash)
        .ok()
        .filter(|hash| hash.len() == 32)
        .ok_or("The catalog names no checksum for this package.")?;

    let folder = dir.join(id);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let package = dir.join(format!("{id}.cab"));
    let result = fetch(&http, &url, &package, &expected).and_then(|()| unpack(&package, &folder));
    let _ = std::fs::remove_file(&package);
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(&folder);
        return Err(error);
    }
    Ok(folder)
}

fn fetch(
    http: &reqwest::blocking::Client,
    url: &str,
    to: &Path,
    expected: &[u8],
) -> Result<(), String> {
    use std::io::{Read, Write};
    let mut answer = http
        .get(url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| plain(&error))?
        .take(PACKAGE_LIMIT);
    let mut file = std::fs::File::create(to).map_err(|error| error.to_string())?;
    let mut hash = sha2::Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let count = answer
            .read(&mut buffer)
            .map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
        file.write_all(&buffer[..count])
            .map_err(|error| error.to_string())?;
    }
    if hash.finalize().as_slice() != expected {
        return Err("The download does not match its checksum, so it was not used.".into());
    }
    Ok(())
}

fn unpack(package: &Path, folder: &Path) -> Result<(), String> {
    let output = run_hidden(
        "expand.exe",
        &[
            "-F:*",
            &package.to_string_lossy(),
            &folder.to_string_lossy(),
        ],
    )
    .map_err(|error| error.to_string())?;
    if !output.success || !has_driver(folder) {
        return Err("The package could not be unpacked.".into());
    }
    Ok(())
}

fn has_driver(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                has_driver(&path)
            } else {
                path.extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("inf"))
            }
        })
    })
}

fn outcome(code: Option<i32>, output: &str) -> Result<(String, bool), String> {
    match code {
        Some(0) => Ok(("Installed.".into(), false)),
        Some(3010) => Ok(("Installed. Restart to finish.".into(), true)),
        Some(259) => Err("Windows kept the driver in use: it fits this device better.".into()),
        _ => Err(output
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .unwrap_or("pnputil failed")
            .to_owned()),
    }
}

pub fn install(update_id: &str, dir: &Path) -> Result<(String, bool), String> {
    let folder = download(update_id, dir)?;
    let pattern = folder.join("*.inf");
    let result = run_hidden(
        "pnputil.exe",
        &[
            "/add-driver",
            &pattern.to_string_lossy(),
            "/subdirs",
            "/install",
        ],
    )
    .map_err(|error| error.to_string())
    .and_then(|output| outcome(output.code, &output.stdout));
    let _ = std::fs::remove_dir_all(&folder);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_device as device;

    const ELEVEN: WindowsVersion = WindowsVersion {
        eleven: true,
        release: 252,
    };

    fn row(id: &str, products: &str, date: &str, version: &str) -> Row {
        Row {
            id: id.into(),
            title: String::new(),
            products: products.into(),
            date: Some(date.into()),
            version: Some(version.into()),
            size: None,
        }
    }

    #[test]
    fn reads_the_table_of_results() {
        let html = r#"<table><tr id="headerRow"><td>x</td></tr>
<tr id="a7328891-3156-4026-8691-70b6008ffb25_R1" style="x">
<td class="a" id="i"> </td><td><a onclick='goToDetails("a");'> Realtek Driver Update (10.79.50.1003) </a></td>
<td>Windows 11 Client, version 24H2 and later, Upgrade &amp; Servicing Drivers</td><td>Drivers (Networking)</td>
<td> 10/2/2025 </td><td> 10.79.50.1003 </td><td><span>584 KB</span> <span class="noDisplay">598115</span></td><td></td></tr>
<tr id="6411f1fa-3156-4026-8691-70b6008ffb25_R2"><td></td><td>Realtek Semiconductor Corp. - MEDIA - 6.0.9136.1</td><td>Windows 10, Vibranium and later, Servicing Drivers</td><td></td><td>3/22/2021</td><td>n/a</td><td>1 MB 5</td><td></td></tr></table>"#;
        let rows = rows(html);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "a7328891-3156-4026-8691-70b6008ffb25");
        assert_eq!(rows[0].title, "Realtek Driver Update (10.79.50.1003)");
        assert_eq!(rows[0].date.as_deref(), Some("2025-10-02"));
        assert_eq!(rows[0].size, Some(598_115));
        assert_eq!(
            rows[1].version.as_deref(),
            Some("6.0.9136.1"),
            "out of the title"
        );
    }

    #[test]
    fn a_package_is_for_this_windows_or_an_older_release_of_it() {
        let made_for = |products| ELEVEN.fit(products);
        assert_eq!(
            made_for("Windows 11 Client, version 24H2 and later, Servicing Drivers"),
            Some(242)
        );
        assert_eq!(
            made_for("Windows 11 Client, version 26H1 and later, Servicing Drivers"),
            None
        );
        assert_eq!(
            made_for("Windows - Client, version 21H2 and later, Servicing Drivers"),
            Some(212)
        );
        assert_eq!(
            made_for("Windows 10, Vibranium and later, Servicing Drivers"),
            None
        );
        assert_eq!(made_for("Windows Server 2025, Servicing Drivers"), None);
        let ten = WindowsVersion {
            eleven: false,
            release: 222,
        };
        assert!(
            ten.fit("Windows 10, Vibranium and later, Servicing Drivers")
                .is_some()
        );
        assert_eq!(
            ten.fit("Windows 11 Client, version 21H2 and later, Servicing Drivers"),
            None
        );
    }

    #[test]
    fn details_name_hardware_and_architecture() {
        let page = r#"<span>Architecture:</span> AMD64 </div>
<span class="labelTitle">Driver Manufacturer:</span> <span id="m">Realtek</span></div>
<div id="driverhwIDs" TABINDEX="1"><div style="p"> pci\ven_10ec&amp;dev_8168&amp;rev_1b </div><div style="p"> pci\ven_10ec&amp;dev_8125 </div></div>
<span class="boxTitleDetails">Other</span><div>x\y</div>"#;
        let details = details(page);
        assert!(this_architecture(&details.architecture));
        assert_eq!(details.maker, "Realtek");
        assert_eq!(
            details.hardware,
            ["PCI\\VEN_10EC&DEV_8168&REV_1B", "PCI\\VEN_10EC&DEV_8125"]
        );
        assert!(!this_architecture("ARM64") || cfg!(target_arch = "aarch64"));
    }

    #[test]
    fn only_what_is_newer_by_date_and_version_is_an_update() {
        let mut nic = device("PCI\\VEN_10EC&DEV_8125\\1", "PCI\\VEN_10EC&DEV_8125", 0);
        (nic.version, nic.date) = ("10.80.50.407".into(), Some("2026-04-07".into()));
        assert!(updates(&nic, &row("a", "", "2026-09-08", "1125.33.50.909")));
        assert!(!updates(
            &nic,
            &row("a", "", "2026-01-01", "1125.33.50.909")
        ));
        assert!(!updates(&nic, &row("a", "", "2026-09-08", "9.1.0.0")));
        nic.version.clear();
        assert!(
            updates(&nic, &row("a", "", "2020-01-01", "1.0.0")),
            "it has none yet"
        );
    }

    #[test]
    fn the_newest_package_for_the_newest_release_comes_first() {
        let nic = device("PCI\\VEN_1&DEV_2\\1", "PCI\\VEN_1&DEV_2", 0);
        let list = candidates(
            &[&nic],
            vec![
                row(
                    "old",
                    "Windows 11 Client, version 24H2 and later",
                    "2026-01-01",
                    "3.0.0",
                ),
                row(
                    "a",
                    "Windows 11 Client, version 22H2 and later",
                    "2026-09-08",
                    "4.0.0",
                ),
                row(
                    "b",
                    "Windows 11 Client, version 25H2 and later",
                    "2026-09-08",
                    "4.0.0",
                ),
                row(
                    "later",
                    "Windows 11 Client, version 26H1 and later",
                    "2026-10-01",
                    "5.0.0",
                ),
            ],
            ELEVEN,
        );
        let ids: Vec<_> = list.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids, ["b", "a", "old"]);
    }

    #[test]
    fn asks_about_chips_not_boards() {
        let of = |id: &str| chip(&device(id, id, 0));
        assert_eq!(
            of("PCI\\VEN_10EC&DEV_8125&SUBSYS_7C521462&REV_05\\4&1").as_deref(),
            Some("VEN_10EC&DEV_8125")
        );
        assert_eq!(
            of("HDAUDIO\\FUNC_01&VEN_10EC&DEV_0897&SUBSYS_1\\5").as_deref(),
            Some("VEN_10EC&DEV_0897")
        );
        assert_eq!(
            of("USB\\VID_046D&PID_C52B&MI_00\\6").as_deref(),
            Some("VID_046D&PID_C52B")
        );
        assert_eq!(of("ACPI\\PNP0C02\\1"), None);
        assert!(!worth_asking(&device("PCI\\VEN_10DE&DEV_1F06\\1", "x", 0)));
        assert!(worth_asking(&device("PCI\\VEN_10EC&DEV_8125\\1", "x", 0)));
    }

    #[test]
    fn downloads_only_from_microsoft() {
        assert!(trusted(
            "https://catalog.s.download.windowsupdate.com/d/x.cab"
        ));
        assert!(!trusted(
            "http://catalog.s.download.windowsupdate.com/d/x.cab"
        ));
        assert!(!trusted("https://windowsupdate.com.example.org/x.cab"));
        let page = "a.files[0].url = 'https://a.windowsupdate.com/x.cab'; a.files[0].digest = 'Y'; a.files[0].sha256 = '5ss08U/z=';";
        assert_eq!(
            files(page),
            [(
                "https://a.windowsupdate.com/x.cab".to_owned(),
                "5ss08U/z=".to_owned()
            )]
        );
        assert!(download("catalog:../../x", Path::new(".")).is_err());
    }

    #[test]
    #[ignore = "downloads a small driver package from Microsoft"]
    fn a_real_package_is_downloaded_checked_and_unpacked() {
        let dir = std::env::temp_dir().join(crate::store::new_id("catalog-test"));
        let id = "catalog:a7328891-3156-4026-8691-70b6008ffb25";
        let folder = download(id, &dir).unwrap();
        let mut names: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        names.sort();
        println!("{names:?}");
        assert!(has_driver(&folder));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_driver_windows_did_not_take_is_no_success() {
        assert_eq!(
            outcome(Some(3010), ""),
            Ok(("Installed. Restart to finish.".into(), true))
        );
        assert!(outcome(Some(259), "").is_err());
        assert_eq!(
            outcome(Some(1), "a\n\n Access denied \n"),
            Err("Access denied".into())
        );
    }
}
