use std::process::Command;

#[test]
fn drawing_ends_without_a_crash() {
    let dir = std::env::temp_dir().join("smooth-ends-well");
    for views in [&["bar", "note", "widget-batteries"][..], &["home", "start", "quick", "widget-taskmanager"], &["settings-look", "welcome0", "clips"]] {
        let r = Command::new(env!("CARGO_BIN_EXE_smooth")).args(["--render", "layers"]).arg(&dir).args(views).output().unwrap();
        assert!(r.status.success(), "{views:?} ended with {:x?}: {}", r.status.code(), String::from_utf8_lossy(&r.stderr));
        assert!(dir.join("layers.json").is_file());
    }
}
