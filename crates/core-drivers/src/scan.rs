// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::collections::{HashMap, HashSet};

use crate::makers::{MakerUpdate, SourceState};
use crate::online::compare;
use crate::{DeviceDriver, DriverOffer, DriverStatus, ScanItem, ScanReport, now_ms, problems};

pub struct Found {
    pub windows_update: Result<Vec<DriverOffer>, String>,
    pub catalog: Result<HashMap<String, DriverOffer>, String>,
    pub makers: Vec<MakerUpdate>,
    pub maker_states: Vec<SourceState>,
}

fn newer(windows_update: DriverOffer, catalog: DriverOffer) -> DriverOffer {
    let order = catalog.date.cmp(&windows_update.date).then_with(|| {
        compare(
            catalog.version.as_deref().unwrap_or(""),
            windows_update.version.as_deref().unwrap_or(""),
        )
    });
    if order.is_gt() {
        catalog
    } else {
        windows_update
    }
}

fn offer_for<'a>(
    device: &DeviceDriver,
    offers: &'a [DriverOffer],
    taken: &HashSet<usize>,
) -> Option<(usize, &'a DriverOffer)> {
    for hardware_id in &device.hardware_ids {
        let wanted = hardware_id.to_ascii_uppercase();
        if let Some(found) = offers.iter().enumerate().find(|(index, offer)| {
            !taken.contains(index) && offer.hardware_id.to_ascii_uppercase() == wanted
        }) {
            return Some(found);
        }
    }
    None
}

pub fn build_report(
    devices: Vec<DeviceDriver>,
    found: Found,
    ignored: &HashSet<String>,
) -> ScanReport {
    let mut sources = vec![
        SourceState::new(
            "Windows Update",
            found
                .windows_update
                .as_ref()
                .map(|_| ())
                .map_err(Clone::clone),
        ),
        SourceState::new(
            "Microsoft Update Catalog",
            found.catalog.as_ref().map(|_| ()).map_err(Clone::clone),
        ),
    ];
    let online = sources.iter().any(|source| source.ok);
    sources.extend(found.maker_states);
    let offer_error = found.windows_update.as_ref().err().cloned();
    let offers = found.windows_update.unwrap_or_default();
    let mut catalog = found.catalog.unwrap_or_default();
    let mut maker_updates = found.makers;
    for update in &mut maker_updates {
        update.ignored = ignored.contains(&update.id);
    }
    let mut taken = HashSet::new();
    let mut items = Vec::with_capacity(devices.len());
    for device in devices {
        let offer = offer_for(&device, &offers, &taken).map(|(index, offer)| {
            taken.insert(index);
            offer.clone()
        });
        let offer = match (offer, catalog.remove(&device.device_id)) {
            (Some(a), Some(b)) => Some(newer(a, b)),
            (a, b) => a.or(b),
        };
        let ignored_offer = offer
            .as_ref()
            .is_some_and(|offer| ignored.contains(&offer.update_id));
        let status = if offer.is_some() && !ignored_offer {
            DriverStatus::Outdated
        } else if device.problem_code == problems::NO_DRIVER {
            DriverStatus::Missing
        } else if device.problem_code != 0 && device.problem_code != problems::DISABLED {
            DriverStatus::Problem
        } else {
            DriverStatus::UpToDate
        };
        items.push(ScanItem {
            device,
            status,
            offer,
            ignored: ignored_offer,
        });
    }
    let unmatched_offers = offers
        .into_iter()
        .enumerate()
        .filter(|(index, offer)| !taken.contains(index) && !ignored.contains(&offer.update_id))
        .map(|(_, offer)| offer)
        .collect();
    ScanReport {
        scanned_at_ms: now_ms(),
        items,
        unmatched_offers,
        online,
        offer_error,
        maker_updates,
        sources,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OfferSource, test_device as device};

    fn windows_update(offers: Result<Vec<DriverOffer>, String>) -> Found {
        Found {
            catalog: offers.clone().map(|_| HashMap::new()),
            windows_update: offers,
            makers: Vec::new(),
            maker_states: Vec::new(),
        }
    }

    fn offer(id: &str, hardware: &str) -> DriverOffer {
        DriverOffer {
            update_id: id.into(),
            title: id.into(),
            provider: String::new(),
            manufacturer: String::new(),
            model: String::new(),
            hardware_id: hardware.into(),
            class: String::new(),
            version: None,
            date: None,
            size_bytes: None,
            description: String::new(),
            source: OfferSource::WindowsUpdate,
        }
    }

    #[test]
    fn the_newer_of_two_sources_is_offered() {
        let dated = |id: &str, date: &str, version: &str| DriverOffer {
            date: Some(date.into()),
            version: Some(version.into()),
            ..offer(id, "PCI\\VEN_1&DEV_2")
        };
        let scan = |catalog: DriverOffer| {
            let report = build_report(
                vec![device("nic", "PCI\\VEN_1&DEV_2", 0)],
                Found {
                    catalog: Ok(HashMap::from([("nic".to_owned(), catalog)])),
                    ..windows_update(Ok(vec![dated("wu", "2026-01-01", "5.0")]))
                },
                &HashSet::new(),
            );
            assert!(report.unmatched_offers.is_empty());
            report.items[0].offer.as_ref().unwrap().update_id.clone()
        };
        assert_eq!(scan(dated("catalog:1", "2026-09-08", "6.0")), "catalog:1");
        assert_eq!(scan(dated("catalog:1", "2025-09-08", "6.0")), "wu");
        assert_eq!(scan(dated("catalog:1", "2026-01-01", "5.0")), "wu");
    }

    #[test]
    fn one_source_that_answers_is_enough() {
        let report = build_report(
            vec![device("nic", "X", 0)],
            Found {
                catalog: Ok(HashMap::new()),
                ..windows_update(Err("service is off".into()))
            },
            &HashSet::new(),
        );
        assert!(report.online);
        assert_eq!(report.offer_error.as_deref(), Some("service is off"));
        assert_eq!(report.sources.iter().filter(|source| source.ok).count(), 1);
    }

    #[test]
    fn classifies_devices() {
        let devices = vec![
            device("gpu", "PCI\\VEN_1&DEV_2", 0),
            device("nic", "PCI\\VEN_3&DEV_4", 28),
            device("cam", "USB\\VID_5", 10),
            device("ok", "USB\\VID_6", 0),
        ];
        let offers = Ok(vec![
            offer("u1", "pci\\ven_1&dev_2"),
            offer("u2", "ACPI\\NOPE"),
        ]);
        let report = build_report(devices, windows_update(offers), &HashSet::new());
        let status: Vec<_> = report.items.iter().map(|item| item.status).collect();
        assert_eq!(
            status,
            vec![
                DriverStatus::Outdated,
                DriverStatus::Missing,
                DriverStatus::Problem,
                DriverStatus::UpToDate
            ]
        );
        assert_eq!(report.unmatched_offers.len(), 1);
        assert!(report.online);
    }

    #[test]
    fn ignored_offers_do_not_count_as_outdated() {
        let ignored = HashSet::from(["u1".to_owned()]);
        let report = build_report(
            vec![device("gpu", "X", 0)],
            windows_update(Ok(vec![offer("u1", "X")])),
            &ignored,
        );
        assert_eq!(report.items[0].status, DriverStatus::UpToDate);
        assert!(report.items[0].ignored);
    }

    #[test]
    fn offline_scan_keeps_inventory() {
        let report = build_report(
            vec![device("gpu", "X", 0)],
            windows_update(Err("offline".into())),
            &HashSet::new(),
        );
        assert!(!report.online);
        assert_eq!(report.items.len(), 1);
    }
}
