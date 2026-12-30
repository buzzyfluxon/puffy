use core_drivers::{catalog, gear, inventory, makers, programs};

fn main() {
    let started = std::time::Instant::now();
    let devices = inventory::list_devices().expect("inventory");
    println!("devices: {} in {:?}", devices.len(), started.elapsed());

    let started = std::time::Instant::now();
    match catalog::search(&devices, &|_, _| {}) {
        Ok(found) => {
            println!("catalog: {} in {:?}", found.len(), started.elapsed());
            for device in &devices {
                if let Some(offer) = found.get(&device.device_id) {
                    println!(
                        "  {} | {} {:?} -> {:?} {:?} | {} | {}",
                        device.name,
                        device.version,
                        device.date,
                        offer.version,
                        offer.date,
                        offer.title,
                        offer.update_id
                    );
                }
            }
        }
        Err(error) => println!("catalog: {error}"),
    }

    let installed = programs::installed();
    let chipset = makers::chipset_version(&installed);
    let started = std::time::Instant::now();
    let (updates, states) = makers::search(&devices, chipset.as_deref());
    println!("makers in {:?}: {states:?}", started.elapsed());
    for update in updates {
        println!(
            "  {} | {} | {} -> {} {:?} {:?} {}",
            update.maker,
            update.name,
            update.installed,
            update.latest,
            update.date,
            update.size,
            update.url
        );
    }

    let started = std::time::Instant::now();
    let folder = std::env::args()
        .nth(1)
        .map_or_else(std::env::temp_dir, Into::into);
    let numbers: Vec<String> = devices
        .iter()
        .filter_map(|device| gear::vendor_id(&device.device_id))
        .collect();
    let report = programs::report(&folder, &Default::default(), &numbers);
    println!(
        "programs: {} known, {} unknown, {} tracked, {:?} in {:?}",
        report.programs.len(),
        report.unknown,
        report.tracked,
        report.error,
        started.elapsed()
    );
    for program in &report.programs {
        println!(
            "  [{}] {} | {} -> {} | {}",
            if program.outdated { "!" } else { " " },
            program.name,
            program.installed,
            program.latest,
            program.id
        );
    }
    for item in &report.gear {
        println!("  {item:?}");
    }
}
