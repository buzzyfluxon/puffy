// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

#![cfg(windows)]

mod report;

use std::path::PathBuf;

use core_widgets::desktop::{Desktop, Mode};
use serde_json::{Value, json};

#[test]
fn replaces_the_taskbar_and_gives_it_back() {
    if std::env::var_os("CI").is_none() {
        eprintln!("skipped: this test replaces the taskbar, so it only runs on CI");
        return;
    }
    report::failures();
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/smooth/target/release/smooth.exe");
    let folder = std::env::temp_dir().join("aio widgets live");
    std::fs::create_dir_all(&folder).unwrap();
    let program = folder.join(core_widgets::PROGRAM);
    std::fs::copy(&built, &program).expect("build vendor/smooth first");
    let desktop = Desktop::new(program.clone()).unwrap();
    let change = |patch: Value| desktop.configure(patch.as_object().unwrap());

    let drawn = desktop
        .render(&folder.join("preview"), true, "#8c7bff", "auto")
        .unwrap();
    for view in [
        "home",
        "start",
        "quick",
        "bar/status",
        "bar/network",
        "palette",
    ] {
        assert!(drawn.layers.get(view).is_some(), "{view}");
    }
    assert!(
        drawn
            .pictures
            .values()
            .all(|png| png.starts_with(b"\x89PNG"))
    );

    desktop.start(Mode::Trial).unwrap();
    let status = desktop.status();
    assert!(status.available && status.running && status.trial);
    assert!(!status.taskbar_hidden, "a trial hides nothing");

    desktop.start(Mode::Full).unwrap();
    let status = desktop.status();
    assert!(status.running && !status.trial);

    change(json!({ "edge": "top", "theme": "light", "iconSize": 20 })).unwrap();
    change(json!({ "music": false, "islands": ["cpu", "status", "pill", "apps"] })).unwrap();
    assert!(desktop.status().running);

    desktop.set_start_with_windows(true).unwrap();
    assert!(desktop.status().start_with_windows);
    desktop.set_start_with_windows(false).unwrap();
    assert!(!desktop.status().start_with_windows);

    let sign_in = || {
        std::process::Command::new(&program)
            .arg("--signin")
            .spawn()
            .unwrap()
    };
    let up = |wanted: bool| {
        let since = std::time::Instant::now();
        while desktop.status().running != wanted && since.elapsed().as_secs() < 15 {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        desktop.status().running == wanted
    };
    desktop.stop().unwrap();
    let mut back = sign_in();
    assert!(up(true), "they were on, so they come back");
    assert!(sign_in().wait().unwrap().success(), "a second one leaves");
    desktop.turn_off().unwrap();
    back.wait().unwrap();
    assert!(sign_in().wait().unwrap().success());
    assert!(!desktop.status().running, "they were turned off");
    desktop.turn_on(Mode::Full).unwrap();
    assert!(desktop.status().running);
    assert!(!desktop.status().start_with_windows, "the user said no");
    desktop.set_start_with_windows(true).unwrap();
    assert!(!desktop.keep_on().unwrap(), "already set up");

    std::fs::rename(&program, folder.join("utility-widgets.old.exe")).unwrap();
    std::fs::copy(&built, &program).unwrap();
    assert!(
        desktop.bring_up_to_date().unwrap(),
        "the new one takes over"
    );
    assert!(!desktop.bring_up_to_date().unwrap(), "and then stays");
    assert!(desktop.status().running);

    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    let old = local.join(r"Programs\Smooth");
    let cache = folder.join("widgets");
    for (folder, name) in [(&old, "smooth.exe"), (&cache, "smooth-0.5.0.exe")] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::copy(&built, folder.join(name)).unwrap();
    }
    assert!(desktop.replace_downloaded(&cache).unwrap());
    assert!(!old.exists() && !cache.exists());
    assert!(desktop.status().running, "the widgets are still on");
    assert!(!desktop.replace_downloaded(&cache).unwrap());

    desktop.stop().unwrap();
    let status = desktop.status();
    assert!(!status.running && !status.taskbar_hidden);
    let options = status.options.unwrap();
    assert_eq!(options["edge"], "top");
    assert_eq!(options["iconSize"], 20.0);
    assert_eq!(options["music"], false);
    assert_eq!(options["islands"], json!(["cpu", "status", "pill", "apps"]));
}
