// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::online::{client, compare, get, is_newer, text};
use crate::programs::{Installed, Program};

#[derive(Clone, Copy, PartialEq)]
enum Feed {
    Yml(&'static str),
    Json(&'static str),
    None,
}

struct Maker {
    name: &'static str,
    usb: &'static [&'static str],
    software: &'static [&'static str],
    feed: Feed,
    page: &'static str,
}

const MAKERS: &[Maker] = &[
    Maker {
        name: "Logitech",
        usb: &["046D"],
        software: &[
            "logitech g hub",
            "logi options",
            "logitech gaming software",
            "logitech options",
            "logi tune",
        ],
        feed: Feed::None,
        page: "https://www.logitechg.com/en-us/innovation/g-hub.html",
    },
    Maker {
        name: "Razer",
        usb: &["1532"],
        software: &["razer synapse"],
        feed: Feed::None,
        page: "https://www.razer.com/synapse-4",
    },
    Maker {
        name: "Corsair",
        usb: &["1B1C"],
        software: &["corsair icue"],
        feed: Feed::None,
        page: "https://www.corsair.com/us/en/s/downloads",
    },
    Maker {
        name: "SteelSeries",
        usb: &["1038"],
        software: &["steelseries gg", "steelseries engine"],
        feed: Feed::None,
        page: "https://steelseries.com/gg",
    },
    Maker {
        name: "ATK",
        usb: &["373B"],
        software: &["atk hub", "atk v hub", "atk-hub"],
        feed: Feed::Json("https://api.vxe.com/v1/device/update/win32/version"),
        page: "https://desktop.atkgear.com/",
    },
    Maker {
        name: "MCHOSE",
        usb: &["3837", "41E4"],
        software: &["mchose hub", "m hub", "m_hub"],
        feed: Feed::None,
        page: "https://www.mchose.store/pages/mchose-hub",
    },
    Maker {
        name: "GameSir",
        usb: &["3537"],
        software: &["gamesir connect"],
        feed: Feed::Yml("https://pc-connect-update.gamesir-cdn.com/latest.yml"),
        page: "https://gamesir.com/pages/gamesir-connect-software",
    },
    Maker {
        name: "8BitDo",
        usb: &["2DC8"],
        software: &["8bitdo ultimate software"],
        feed: Feed::None,
        page: "https://app.8bitdo.com/",
    },
    Maker {
        name: "VGN",
        usb: &[],
        software: &["vgn hub", "vgn vhub", "vhub"],
        feed: Feed::None,
        page: "https://www.vgnlab.com/",
    },
    Maker {
        name: "Akko",
        usb: &[],
        software: &["akko cloud"],
        feed: Feed::None,
        page: "https://en.akkogear.com/download/",
    },
    Maker {
        name: "Redragon",
        usb: &[],
        software: &["redragon"],
        feed: Feed::None,
        page: "https://redragon.com/pages/software-download",
    },
    Maker {
        name: "Attack Shark",
        usb: &["1D57"],
        software: &["attack shark"],
        feed: Feed::None,
        page: "https://attackshark.com/pages/software-download",
    },
    Maker {
        name: "Lamzu",
        usb: &["373E"],
        software: &["lamzu"],
        feed: Feed::None,
        page: "https://lamzu.com/pages/software",
    },
    Maker {
        name: "Pulsar",
        usb: &["3710"],
        software: &["pulsar fusion"],
        feed: Feed::None,
        page: "https://www.pulsar.gg/pages/downloads",
    },
    Maker {
        name: "Keychron",
        usb: &["3434"],
        software: &["keychron"],
        feed: Feed::None,
        page: "https://launcher.keychron.com/",
    },
    Maker {
        name: "Wooting",
        usb: &["31E3"],
        software: &["wootility"],
        feed: Feed::None,
        page: "https://wooting.io/wootility",
    },
    Maker {
        name: "HyperX",
        usb: &["0951"],
        software: &["hyperx ngenuity"],
        feed: Feed::None,
        page: "https://hyperx.com/pages/ngenuity",
    },
    Maker {
        name: "ASUS",
        usb: &["0B05"],
        software: &["armoury crate", "armourycrate"],
        feed: Feed::None,
        page: "https://www.asus.com/supportonly/armoury%20crate/helpdesk_download/",
    },
    Maker {
        name: "Elgato",
        usb: &["0FD9"],
        software: &["elgato stream deck"],
        feed: Feed::None,
        page: "https://www.elgato.com/us/en/s/downloads",
    },
    Maker {
        name: "Wacom",
        usb: &["056A"],
        software: &["wacom tablet"],
        feed: Feed::None,
        page: "https://www.wacom.com/en-us/support/product-support/drivers",
    },
    Maker {
        name: "XP-Pen",
        usb: &["28BD"],
        software: &["xppen", "xp-pen"],
        feed: Feed::None,
        page: "https://www.xp-pen.com/download/",
    },
    Maker {
        name: "Huion",
        usb: &["256C"],
        software: &["huiontablet", "huion tablet"],
        feed: Feed::None,
        page: "https://www.huion.com/download/",
    },
];

const SHARED: &[&str] = &["258A", "3554", "25A7", "0C45", "320F", "1A2C", "248A"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GearStatus {
    Outdated,
    UpToDate,
    NotInstalled,
    NoList,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GearItem {
    pub maker: String,
    pub connected: bool,
    pub program: Option<String>,
    pub installed: Option<String>,
    pub latest: Option<String>,
    pub date: Option<String>,
    pub status: GearStatus,
    pub winget_id: Option<String>,
    pub page: String,
}

pub fn vendor_id(device_id: &str) -> Option<String> {
    let id = device_id.to_ascii_uppercase();
    let (_, rest) = id.split_once("VID_")?;
    rest.get(..4)
        .filter(|vid| vid.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .map(str::to_owned)
}

fn read_yml(text: &str) -> Option<(String, Option<String>)> {
    let value = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name))
            .map(|value| value.trim().trim_matches(['\'', '"']).to_owned())
    };
    let version = value("version:").filter(|version| version.contains('.'))?;
    Some((
        version,
        value("releaseDate:").and_then(|date| date.get(..10).map(str::to_owned)),
    ))
}

fn read_json(answer: &serde_json::Value) -> Option<(String, Option<String>)> {
    let version = answer["data"]["version"].as_str()?;
    version.contains('.').then(|| (version.to_owned(), None))
}

fn ask(feed: Feed) -> Option<(String, Option<String>)> {
    const LIMIT: u64 = 256 * 1024;
    let http = client(6).ok()?;
    match feed {
        Feed::Yml(url) => read_yml(&text(&http, url, LIMIT).ok()?),
        Feed::Json(url) => read_json(&serde_json::from_slice(&get(&http, url, LIMIT).ok()?).ok()?),
        Feed::None => None,
    }
}

fn item(
    maker: &Maker,
    connected: bool,
    installed: &[Installed],
    programs: &[Program],
    published: Option<(String, Option<String>)>,
) -> Option<GearItem> {
    let program = maker.software.iter().find_map(|start| {
        installed
            .iter()
            .find(|program| program.name.to_lowercase().starts_with(start))
    });
    if program.is_none() && !connected {
        return None;
    }
    let known =
        program.and_then(|program| programs.iter().find(|entry| entry.name == program.name));
    let listed = known.map(|entry| (entry.latest.clone(), None));
    let newest = match (published, listed) {
        (Some(a), Some(b)) => Some(if compare(&b.0, &a.0).is_gt() { b } else { a }),
        (a, b) => a.or(b),
    };
    let version = program
        .map(|program| program.version.clone())
        .filter(|version| !version.is_empty());
    let status = match (program, &newest, &version) {
        (None, _, _) => GearStatus::NotInstalled,
        (Some(_), Some((latest, _)), Some(version)) if is_newer(latest, version) => {
            GearStatus::Outdated
        }
        (Some(_), Some((latest, _)), Some(version)) if compare(latest, version).is_eq() => {
            GearStatus::UpToDate
        }
        _ => GearStatus::NoList,
    };
    let winget_id = match status {
        GearStatus::Outdated => known
            .filter(|entry| {
                newest
                    .as_ref()
                    .is_some_and(|(latest, _)| compare(&entry.latest, latest).is_eq())
            })
            .map(|entry| entry.id.clone()),
        _ => None,
    };
    let (latest, date) = newest.map_or((None, None), |(latest, date)| (Some(latest), date));
    Some(GearItem {
        maker: maker.name.to_owned(),
        connected,
        program: program.map(|program| program.name.clone()),
        installed: version,
        latest,
        date,
        status,
        winget_id,
        page: maker.page.to_owned(),
    })
}

pub fn check(
    installed: &[Installed],
    programs: &[Program],
    vendor_ids: &[String],
) -> Vec<GearItem> {
    let here: HashSet<&str> = vendor_ids.iter().map(String::as_str).collect();
    let relevant: Vec<(&Maker, bool)> = MAKERS
        .iter()
        .map(|maker| (maker, maker.usb.iter().any(|vid| here.contains(vid))))
        .filter(|(maker, connected)| {
            *connected
                || maker.software.iter().any(|start| {
                    installed
                        .iter()
                        .any(|program| program.name.to_lowercase().starts_with(start))
                })
        })
        .collect();
    let answers: Vec<_> = std::thread::scope(|scope| {
        let running: Vec<_> = relevant
            .iter()
            .map(|(maker, _)| {
                let feed = maker.feed;
                (feed != Feed::None).then(|| scope.spawn(move || ask(feed)))
            })
            .collect();
        running
            .into_iter()
            .map(|thread| thread.and_then(|thread| thread.join().ok().flatten()))
            .collect()
    });
    relevant
        .into_iter()
        .zip(answers)
        .filter_map(|((maker, connected), answer)| {
            item(maker, connected, installed, programs, answer)
        })
        .collect()
}

pub fn has_shared_chip(vendor_ids: &[String]) -> bool {
    vendor_ids.iter().any(|vid| SHARED.contains(&vid.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maker(name: &str) -> &'static Maker {
        MAKERS.iter().find(|maker| maker.name == name).unwrap()
    }

    fn software(name: &str, version: &str) -> Installed {
        Installed {
            name: name.into(),
            version: version.into(),
            ..Installed::default()
        }
    }

    #[test]
    fn reads_what_the_makers_publish() {
        let yml =
            "version: 1.17.12\nfiles:\n  - url: x.exe\nreleaseDate: '2026-07-13T11:54:03.096Z'\n";
        assert_eq!(
            read_yml(yml),
            Some(("1.17.12".into(), Some("2026-07-13".into())))
        );
        assert_eq!(read_yml("<Error>gone</Error>"), None);
        let json = serde_json::json!({"statusCode": 200, "data": {"version": "3.2.38"}});
        assert_eq!(read_json(&json), Some(("3.2.38".into(), None)));
        assert_eq!(read_json(&serde_json::json!({"data": null})), None);
    }

    #[test]
    fn knows_a_device_by_its_number() {
        assert_eq!(
            vendor_id("USB\\VID_373B&PID_11D9\\5").as_deref(),
            Some("373B")
        );
        assert_eq!(vendor_id("PCI\\VEN_10DE"), None);
        let numbers: Vec<&str> = MAKERS.iter().flat_map(|maker| maker.usb).copied().collect();
        assert_eq!(
            numbers.len(),
            numbers.iter().collect::<HashSet<_>>().len(),
            "one brand each"
        );
        assert!(SHARED.iter().all(|vid| !numbers.contains(vid)));
    }

    #[test]
    fn the_newer_of_two_lists_counts() {
        let installed = [software("GameSir Connect 1.14.5", "1.14.5")];
        let winget = [Program {
            id: "GameSir.GameSirConnect".into(),
            name: "GameSir Connect 1.14.5".into(),
            publisher: String::new(),
            installed: "1.14.5".into(),
            latest: "1.6.8".into(),
            outdated: false,
            ignored: false,
        }];
        let own = Some(("1.17.12".to_owned(), None));
        let found = item(maker("GameSir"), false, &installed, &winget, own).unwrap();
        assert_eq!(
            (found.status, found.latest.as_deref()),
            (GearStatus::Outdated, Some("1.17.12"))
        );
        assert_eq!(found.winget_id, None, "winget would install an older one");
        let offline = item(maker("GameSir"), false, &installed, &winget, None).unwrap();
        assert_eq!(
            offline.status,
            GearStatus::NoList,
            "an old list doesn't make it current"
        );
    }

    #[test]
    fn a_device_without_its_software_is_listed() {
        let found = item(maker("ATK"), true, &[], &[], Some(("3.2.38".into(), None))).unwrap();
        assert_eq!(found.status, GearStatus::NotInstalled);
        assert_eq!(found.latest.as_deref(), Some("3.2.38"));
        assert!(item(maker("ATK"), false, &[], &[], None).is_none());
    }

    #[test]
    fn every_page_is_a_web_page() {
        assert!(
            MAKERS
                .iter()
                .all(|maker| maker.page.starts_with("https://"))
        );
    }
}
