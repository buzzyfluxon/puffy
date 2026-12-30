// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

use serde::{Deserialize, Serialize};

use crate::online::{between, client, get, is_newer, text, unescape};
use crate::{DeviceDriver, DriverCategory};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MakerUpdate {
    pub id: String,
    pub maker: String,
    pub name: String,
    pub device: String,
    pub installed: String,
    pub latest: String,
    pub date: Option<String>,
    pub size: Option<String>,
    pub url: String,
    #[serde(default)]
    pub ignored: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceState {
    pub name: String,
    pub ok: bool,
    pub error: Option<String>,
}

impl SourceState {
    pub fn new(name: &str, result: Result<(), String>) -> Self {
        Self {
            name: name.to_owned(),
            ok: result.is_ok(),
            error: result.err(),
        }
    }
}

const LIMIT: u64 = 8 * 1024 * 1024;

fn has(device: &DeviceDriver, vendor: &str) -> bool {
    device.device_id.to_ascii_uppercase().contains(vendor)
}

fn is_display(device: &DeviceDriver) -> bool {
    device.category == DriverCategory::Display && !device.is_virtual
}

const NVIDIA_PRODUCTS: &str = "https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3";
const NVIDIA_LOOKUP: &str =
    "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php";

fn nvidia_version(windows: &str) -> Option<String> {
    let digits: String = windows
        .split('.')
        .skip(2)
        .collect::<String>()
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let last = digits.get(digits.len().checked_sub(5)?..)?;
    Some(format!("{}.{}", last[..3].parse::<u32>().ok()?, &last[3..]))
}

fn card(name: &str) -> String {
    name.to_lowercase()
        .replace("nvidia", "")
        .replace("(r)", "")
        .replace("(tm)", "")
        .replace("with max-q design", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn nvidia_product(list: &str, name: &str) -> Option<u32> {
    let wanted = card(name);
    let mut rest = list;
    while let Some((product, after)) = between(rest, "<Name>", "</Name>") {
        rest = after;
        if card(&unescape(product)) == wanted {
            return between(after, "<Value>", "</Value>")?.0.trim().parse().ok();
        }
    }
    None
}

fn nvidia_date(raw: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut words = raw.split_whitespace().skip(1);
    let month = words.next()?;
    let month = MONTHS.iter().position(|name| *name == month)? + 1;
    let day: u32 = words.next()?.trim_end_matches(',').parse().ok()?;
    let year: u32 = words.next()?.parse().ok()?;
    Some(format!("{year}-{month:02}-{day:02}"))
}

fn https(url: &str, host: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let name = parsed.host_str()?;
    let ours = name == host || name.ends_with(&format!(".{host}"));
    (parsed.scheme() == "https" && ours).then(|| url.to_owned())
}

fn nvidia_answer(answer: &serde_json::Value, device: &DeviceDriver) -> Option<MakerUpdate> {
    let info = &answer["IDS"][0]["downloadInfo"];
    let latest = info["Version"].as_str()?;
    let installed = nvidia_version(&device.version)?;
    is_newer(latest, &installed).then(|| MakerUpdate {
        id: format!("nvidia:{latest}"),
        maker: "NVIDIA".into(),
        name: "GeForce Game Ready Driver".into(),
        device: device.name.clone(),
        installed,
        latest: latest.to_owned(),
        date: info["ReleaseDateTime"].as_str().and_then(nvidia_date),
        size: info["DownloadURLFileSize"]
            .as_str()
            .map(str::to_owned)
            .filter(|size| !size.is_empty()),
        url: info["DetailsURL"]
            .as_str()
            .and_then(|url| https(url, "nvidia.com"))
            .unwrap_or_else(|| "https://www.nvidia.com/en-us/drivers/".into()),
        ignored: false,
    })
}

fn nvidia(device: &DeviceDriver, windows_11: bool) -> Result<Vec<MakerUpdate>, String> {
    let http = client(20)?;
    let list = text(&http, NVIDIA_PRODUCTS, LIMIT)?;
    let Some(product) = nvidia_product(&list, &device.name) else {
        return Err(format!("NVIDIA's list has no {}.", device.name));
    };
    let system = if windows_11 { "135" } else { "57" };
    let url = format!(
        "{NVIDIA_LOOKUP}?func=DriverManualLookup&pfid={product}&osID={system}&languageCode=1033&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&sort1=0&numberOfResults=1"
    );
    let answer: serde_json::Value =
        serde_json::from_slice(&get(&http, &url, LIMIT)?).map_err(|error| error.to_string())?;
    if answer["IDS"][0]["downloadInfo"]["Version"].is_null() {
        return Err(format!("NVIDIA has no current driver for {}.", device.name));
    }
    Ok(nvidia_answer(&answer, device).into_iter().collect())
}

const AMD_PAGE: &str = "https://www.amd.com/en/support/download/drivers.html";
const AMD_CHIPSETS: &str = "https://www.amd.com/en/support/downloads/drivers.html/chipsets/";
const CHIPSETS: [(&str, &str); 22] = [
    ("am4", "a320"),
    ("am4", "b350"),
    ("am4", "x370"),
    ("am4", "b450"),
    ("am4", "x470"),
    ("am4", "a520"),
    ("am4", "b550"),
    ("am4", "x570"),
    ("am5", "a620"),
    ("am5", "b650e"),
    ("am5", "b650"),
    ("am5", "x670e"),
    ("am5", "x670"),
    ("am5", "b840"),
    ("am5", "b850"),
    ("am5", "x870e"),
    ("am5", "x870"),
    ("tr4", "x399"),
    ("strx4", "trx40"),
    ("swrx8", "wrx80"),
    ("str5", "trx50"),
    ("str5", "wrx90"),
];

fn chipset_of(board: &str) -> Option<(&'static str, &'static str)> {
    let board = board.to_ascii_lowercase();
    CHIPSETS.into_iter().find(|(_, chipset)| {
        board.match_indices(chipset).any(|(at, _)| {
            let before = board[..at].chars().next_back();
            let after = board[at + chipset.len()..].chars().next();
            before.is_none_or(|letter| !letter.is_ascii_alphanumeric() || letter == 'a')
                && after.is_none_or(|letter| !letter.is_ascii_digit())
        })
    })
}

#[cfg(windows)]
fn board() -> String {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\BIOS")
        .and_then(|key| key.get_value("BaseBoardProduct"))
        .unwrap_or_default()
}
#[cfg(not(windows))]
fn board() -> String {
    String::new()
}

fn amd_link(html: &str, before: &str) -> Option<(String, Option<String>)> {
    html.split("https://drivers.amd.com/")
        .skip(1)
        .find_map(|rest| {
            let link = rest.split(['"', '\'', ' ', '<']).next()?;
            let after = link.split_once(before)?.1;
            let version: String = after
                .chars()
                .take_while(|letter| letter.is_ascii_digit() || *letter == '.')
                .collect();
            let version = version.trim_end_matches('.').to_owned();
            let date = after
                .split(['-', '_'])
                .find(|part| part.len() == 6 && part.bytes().all(|byte| byte.is_ascii_digit()))
                .map(|part| format!("20{}-{}-{}", &part[..2], &part[2..4], &part[4..]));
            (version.split('.').count() >= 3).then_some((version, date))
        })
}

fn older_radeon(name: &str) -> bool {
    let name = name.to_lowercase();
    let numbered = |series: &str| {
        name.split_once(series).is_some_and(|(_, rest)| {
            let digits: String = rest
                .trim_start()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            digits.len() == 3
        })
    };
    ["vega", " r5", " r7", " r9", " hd "]
        .iter()
        .any(|word| name.contains(word))
        || numbered("rx ")
        || name
            .trim_end_matches("(tm) graphics")
            .trim_end_matches(" graphics")
            .ends_with("radeon")
}

fn amd_graphics(device: &DeviceDriver, installed: &str) -> Result<Vec<MakerUpdate>, String> {
    if older_radeon(&device.name) {
        return Ok(Vec::new());
    }
    let html = text(&client(20)?, AMD_PAGE, LIMIT)?;
    let (latest, date) = amd_link(&html, "adrenalin-edition-").ok_or("AMD's page has changed.")?;
    let update = MakerUpdate {
        id: format!("amd:{latest}"),
        maker: "AMD".into(),
        name: "AMD Software: Adrenalin Edition".into(),
        device: device.name.clone(),
        installed: installed.to_owned(),
        latest: latest.clone(),
        date,
        size: None,
        url: AMD_PAGE.into(),
        ignored: false,
    };
    Ok(is_newer(&latest, installed)
        .then_some(update)
        .into_iter()
        .collect())
}

fn amd_chipset(installed: &str) -> Result<Vec<MakerUpdate>, String> {
    let http = client(20)?;
    let own = chipset_of(&board());
    let mut newest = None;
    let mut failed = String::from("AMD's page has changed.");
    for (socket, chipset) in own.into_iter().chain([("am4", "b550"), ("am5", "x870e")]) {
        match text(
            &http,
            &format!("{AMD_CHIPSETS}{socket}/{chipset}.html"),
            LIMIT,
        ) {
            Ok(html) => newest = amd_link(&html, "amd_chipset_software_"),
            Err(error) => failed = error,
        }
        if newest.is_some() {
            break;
        }
    }
    let (latest, _) = newest.ok_or(failed)?;
    let (device, url) = match own {
        Some((socket, chipset)) => (
            format!("{} chipset", chipset.to_uppercase()),
            format!("{AMD_CHIPSETS}{socket}/{chipset}.html"),
        ),
        None => ("Chipset".to_owned(), AMD_PAGE.to_owned()),
    };
    let update = MakerUpdate {
        id: format!("amd-chipset:{latest}"),
        maker: "AMD".into(),
        name: "AMD Chipset Software".into(),
        device,
        installed: installed.to_owned(),
        latest: latest.clone(),
        date: None,
        size: None,
        url,
        ignored: false,
    };
    Ok(is_newer(&latest, installed)
        .then_some(update)
        .into_iter()
        .collect())
}

#[cfg(windows)]
fn radeon_software() -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let class = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(
            "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}",
        )
        .ok()?;
    class
        .enum_keys()
        .flatten()
        .filter_map(|name| class.open_subkey(name).ok())
        .find_map(|key| key.get_value::<String, _>("RadeonSoftwareVersion").ok())
        .filter(|version| !version.trim().is_empty())
}

#[cfg(not(windows))]
fn radeon_software() -> Option<String> {
    None
}

const INTEL_DATA: &str = "https://dsadata.intel.com/data/en";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct IntelPackage {
    id: u64,
    name: String,
    display_release_date: Option<String>,
    url: Option<String>,
    #[serde(default)]
    is_beta: bool,
    #[serde(default)]
    files: Vec<IntelFile>,
    #[serde(default)]
    components: Vec<IntelComponent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct IntelFile {
    #[serde(default)]
    size: u64,
    #[serde(default)]
    operating_systems: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct IntelComponent {
    version: Option<String>,
    detection_type: String,
    #[serde(default)]
    detection_values: Vec<String>,
}

fn matches_pattern(id: &str, pattern: &str) -> bool {
    let pattern = pattern.to_ascii_uppercase();
    match pattern.split_once('*') {
        None => id == pattern || id.starts_with(&format!("{pattern}&")),
        Some((start, end)) => id.strip_prefix(start).is_some_and(|rest| {
            end.is_empty()
                || rest
                    .split('&')
                    .next()
                    .is_some_and(|value| value.ends_with(end))
        }),
    }
}

fn intel_name(name: &str) -> String {
    name.replace(['®', '™', '*'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn intel_updates(
    packages: &[IntelPackage],
    devices: &[&DeviceDriver],
    windows_11: bool,
) -> Vec<MakerUpdate> {
    let system = if windows_11 {
        "windows-11-"
    } else {
        "windows-10-"
    };
    let mut out: Vec<MakerUpdate> = Vec::new();
    for device in devices {
        let best = packages
            .iter()
            .filter(|package| !package.is_beta && package.url.is_some())
            .filter_map(|package| {
                let file = package.files.iter().find(|file| {
                    file.operating_systems
                        .iter()
                        .any(|name| name.starts_with(system))
                })?;
                let version = package
                    .components
                    .iter()
                    .filter(|part| part.detection_type == "Default")
                    .filter(|part| {
                        part.detection_values.iter().any(|pattern| {
                            device.hardware_ids.iter().any(|id| {
                                let id = id.to_ascii_uppercase();
                                let id = id.split_once('\\').map_or(id.as_str(), |(_, id)| id);
                                matches_pattern(id, pattern)
                            })
                        })
                    })
                    .filter_map(|part| part.version.as_deref())
                    .max_by(|a, b| crate::online::compare(a, b))?;
                Some((package, file, version))
            })
            .max_by(|(_, _, a), (_, _, b)| crate::online::compare(a, b));
        let Some((package, file, latest)) = best else {
            continue;
        };
        if !is_newer(latest, &device.version) {
            continue;
        }
        let id = format!("intel:{}:{latest}", package.id);
        if out.iter().any(|known| known.id == id) {
            continue;
        }
        out.push(MakerUpdate {
            id,
            maker: "Intel".into(),
            name: intel_name(&package.name),
            device: device.name.clone(),
            installed: device.version.clone(),
            latest: latest.to_owned(),
            date: package
                .display_release_date
                .as_deref()
                .and_then(|date| date.get(..10))
                .map(str::to_owned),
            size: (file.size > 0).then(|| format!("{} MB", file.size.div_ceil(1024 * 1024))),
            url: package
                .url
                .as_deref()
                .and_then(|url| https(url, "intel.com"))
                .unwrap_or_else(|| {
                    "https://www.intel.com/content/www/us/en/support/detect.html".into()
                }),
            ignored: false,
        });
    }
    out
}

fn intel(devices: &[&DeviceDriver], windows_11: bool) -> Result<Vec<MakerUpdate>, String> {
    let bytes = get(&client(30)?, INTEL_DATA, LIMIT)?;
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|error| error.to_string())?;
    let file = zip
        .by_name("software-configurations.json")
        .map_err(|_| "Intel's data has changed.".to_owned())?;
    let mut json = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(file, 4 * LIMIT), &mut json)
        .map_err(|error| error.to_string())?;
    let json = json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&json);
    let packages: Vec<IntelPackage> =
        serde_json::from_slice(json).map_err(|_| "Intel's data has changed.".to_owned())?;
    Ok(intel_updates(&packages, devices, windows_11))
}

pub fn chipset_version(programs: &[crate::programs::Installed]) -> Option<String> {
    programs
        .iter()
        .find(|program| program.name.eq_ignore_ascii_case("AMD Chipset Software"))
        .map(|program| program.version.clone())
        .filter(|version| !version.is_empty())
}

pub fn search(
    devices: &[DeviceDriver],
    chipset: Option<&str>,
) -> (Vec<MakerUpdate>, Vec<SourceState>) {
    let windows_11 = crate::catalog::WindowsVersion::current().eleven;
    let geforce = devices
        .iter()
        .find(|device| is_display(device) && has(device, "VEN_10DE") && !device.version.is_empty());
    let radeon = devices
        .iter()
        .find(|device| is_display(device) && has(device, "VEN_1002"))
        .zip(radeon_software());
    let intels: Vec<&DeviceDriver> = devices
        .iter()
        .filter(|device| {
            (has(device, "VEN_8086") || has(device, "VID_8087")) && !device.version.is_empty()
        })
        .collect();

    type Answer = Result<Vec<MakerUpdate>, String>;
    let mut answers: Vec<(&str, Answer)> = Vec::new();
    std::thread::scope(|scope| {
        let mut running = Vec::new();
        if let Some(device) = geforce {
            running.push(("NVIDIA", scope.spawn(move || nvidia(device, windows_11))));
        }
        if let Some((device, installed)) = &radeon {
            running.push(("AMD", scope.spawn(move || amd_graphics(device, installed))));
        }
        if let Some(installed) = chipset {
            running.push(("AMD chipset", scope.spawn(move || amd_chipset(installed))));
        }
        if !intels.is_empty() {
            let intels = &intels;
            running.push(("Intel", scope.spawn(move || intel(intels, windows_11))));
        }
        for (name, thread) in running {
            let answer = thread
                .join()
                .unwrap_or_else(|_| Err("The answer could not be read.".into()));
            answers.push((name, answer));
        }
    });
    let mut updates = Vec::new();
    let mut states = Vec::new();
    for (name, answer) in answers {
        states.push(SourceState::new(
            name,
            answer.map(|found| updates.extend(found)),
        ));
    }
    (updates, states)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_device;

    #[test]
    fn nvidia_numbers_and_names() {
        assert_eq!(nvidia_version("32.0.16.1742").as_deref(), Some("617.42"));
        assert_eq!(nvidia_version("31.0.15.3623").as_deref(), Some("536.23"));
        assert_eq!(nvidia_version("9.18.13.4144").as_deref(), Some("341.44"));
        assert_eq!(nvidia_version(""), None);
        let list = "<LookupValue ParentID=\"1\">\n<Name>GeForce RTX 2060</Name>\n<Value>1</Value>\n</LookupValue>\n<LookupValue>\n<Name>GeForce RTX 2060 SUPER</Name>\n<Value>2</Value>";
        assert_eq!(
            nvidia_product(list, "NVIDIA GeForce RTX 2060 SUPER"),
            Some(2)
        );
        assert_eq!(nvidia_product(list, "NVIDIA GeForce RTX 9999"), None);
        assert_eq!(
            nvidia_date("Tue Dec 01, 2026").as_deref(),
            Some("2026-12-01")
        );
    }

    #[test]
    fn nvidia_offers_only_what_is_newer_and_links_only_to_nvidia() {
        let mut card = test_device("PCI\\VEN_10DE&DEV_1F06\\1", "x", 0);
        card.version = "32.0.16.1742".into();
        let answer = |version: &str, page: &str| serde_json::json!({"IDS": [{"downloadInfo": {"Version": version, "ReleaseDateTime": "Tue Dec 01, 2026", "DetailsURL": page, "DownloadURLFileSize": "1.04 GB"}}]});
        let update = nvidia_answer(
            &answer(
                "621.47",
                "https://www.nvidia.com/en-us/drivers/details/288950/",
            ),
            &card,
        )
        .unwrap();
        assert_eq!(
            (update.installed.as_str(), update.latest.as_str()),
            ("617.42", "621.47")
        );
        assert!(update.url.ends_with("/288950/"));
        assert!(nvidia_answer(&answer("617.42", ""), &card).is_none());
        let elsewhere =
            nvidia_answer(&answer("621.47", "https://nvidia.com.example.org/x"), &card).unwrap();
        assert_eq!(elsewhere.url, "https://www.nvidia.com/en-us/drivers/");
    }

    #[test]
    fn the_chipset_is_read_from_the_name_of_the_board() {
        for (board, chipset) in [
            ("B450M-A PRO MAX II (MS-7C52)", "b450"),
            ("B550-A PRO (MS-7C56)", "b550"),
            ("B550AM Gaming", "b550"),
            ("AB350M Pro4", "b350"),
            ("GA-AX370-Gaming K7", "x370"),
            ("ROG STRIX X570-E GAMING", "x570"),
            ("ROG CROSSHAIR X670E HERO", "x670e"),
            ("PRIME X670-P", "x670"),
            ("B650 EAGLE AX", "b650"),
            ("B650E AORUS MASTER", "b650e"),
            ("MAG X870E TOMAHAWK WIFI (MS-7E59)", "x870e"),
            ("Pro WS WRX80E-SAGE SE WIFI", "wrx80"),
            ("TRX40 AORUS MASTER", "trx40"),
        ] {
            assert_eq!(
                chipset_of(board).map(|found| found.1),
                Some(chipset),
                "{board}"
            );
        }
        for board in ["", "PRIME Z790-P", "0K3CM7", "LNVNB161216", "MS-B4500"] {
            assert_eq!(chipset_of(board), None, "{board}");
        }
    }

    #[test]
    fn amd_versions_come_out_of_the_links() {
        let html = r#"<a href="https://drivers.amd.com/relnotes/x.pdf"></a><a href="https://drivers.amd.com/drivers/installer/26.20/whql/amd-software-adrenalin-edition-26.12.1-minimalsetup-261214_web.exe">"#;
        assert_eq!(
            amd_link(html, "adrenalin-edition-"),
            Some(("26.12.1".into(), Some("2026-12-14".into())))
        );
        let chipset =
            r#"href="https://drivers.amd.com/drivers/amd_chipset_software_8.11.26.148.exe""#;
        assert_eq!(
            amd_link(chipset, "amd_chipset_software_"),
            Some(("8.11.26.148".into(), None))
        );
        assert_eq!(amd_link("<html>", "amd_chipset_software_"), None);
    }

    #[test]
    fn older_radeons_are_left_alone() {
        for old in [
            "Radeon RX 580 Series",
            "AMD Radeon RX Vega 56",
            "AMD Radeon R9 390",
            "AMD Radeon(TM) Graphics",
        ] {
            assert!(older_radeon(old), "{old}");
        }
        for new in [
            "AMD Radeon RX 6700 XT",
            "AMD Radeon RX 7900 XTX",
            "AMD Radeon 780M Graphics",
        ] {
            assert!(!older_radeon(new), "{new}");
        }
    }

    #[test]
    fn intel_matches_by_hardware_id() {
        assert!(matches_pattern(
            "VEN_8086&DEV_2725&SUBSYS_00248086&REV_1A",
            "VEN_8086&DEV_2725&SUBSYS_*8086"
        ));
        assert!(!matches_pattern(
            "VEN_8086&DEV_2725&SUBSYS_00241A56&REV_1A",
            "VEN_8086&DEV_2725&SUBSYS_*8086"
        ));
        assert!(matches_pattern(
            "VEN_8086&DEV_56A0&SUBSYS_1",
            "VEN_8086&DEV_56A0"
        ));
        assert!(!matches_pattern("VEN_8086&DEV_56A01", "VEN_8086&DEV_56A0"));

        let packages: Vec<IntelPackage> = serde_json::from_value(serde_json::json!([
            {"Id": 5, "Name": "Intel® Wireless Wi-Fi Drivers for Windows 11*", "DisplayReleaseDate": "2026-12-08T00:00:00Z",
             "Url": "https://www.intel.com/x", "Files": [{"Url": "u", "Size": 2_000_000, "OperatingSystems": ["windows-11-25h2-64"]}],
             "Components": [
                {"Version": "24.90.0.3", "DetectionType": "Default", "DetectionValues": ["VEN_8086&DEV_2725&SUBSYS_*8086"]},
                {"Version": "23.0.0.1", "DetectionType": "Default", "DetectionValues": ["VEN_8086&DEV_2725&SUBSYS_*8086"]}]},
            {"Id": 6, "Name": "For Windows 7", "Url": "https://www.intel.com/y", "Files": [{"OperatingSystems": ["windows-7-64"]}],
             "Components": [{"Version": "99.0", "DetectionType": "Default", "DetectionValues": ["VEN_8086&DEV_2725"]}]}
        ])).unwrap();
        let mut wifi = test_device(
            "PCI\\VEN_8086&DEV_2725\\1",
            "PCI\\VEN_8086&DEV_2725&SUBSYS_00248086",
            0,
        );
        wifi.version = "23.40.0.4".into();
        let found = intel_updates(&packages, &[&wifi], true);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].latest.as_str(), found[0].name.as_str()),
            ("24.90.0.3", "Intel Wireless Wi-Fi Drivers for Windows 11")
        );
        wifi.version = "24.90.0.3".into();
        assert!(intel_updates(&packages, &[&wifi], true).is_empty());
    }
}
