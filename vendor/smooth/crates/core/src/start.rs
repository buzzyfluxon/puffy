
#[derive(Clone, Debug, PartialEq)]
pub enum Exported {
    App(String),
    Link(String),
}

pub fn exported(json: &str) -> Option<Vec<Exported>> {
    let root: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    let text = |pin: &serde_json::Value, key: &str| pin.get(key)?.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let pin = |p| text(p, "desktopAppLink").map(Exported::Link).or_else(|| text(p, "packagedAppId").or_else(|| text(p, "desktopAppId")).map(Exported::App));
    Some(root.get("pinnedList")?.as_array()?.iter().filter_map(pin).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_layout_windows_writes() {
        let json = r#"{"pinnedList":[{"desktopAppLink":"%APPDATA%\\Editor.lnk"},{"packagedAppId":"One!App"},{"secondaryTile":{}},{"desktopAppId":" MSEdge "},{"desktopAppId":""},null]}"#;
        let pins = [Exported::Link(r"%APPDATA%\Editor.lnk".into()), Exported::App("One!App".into()), Exported::App("MSEdge".into())];
        assert_eq!(exported(&format!("\u{feff}{json}")), Some(pins.into()));
        assert!(["", "{}", "<LayoutModificationTemplate/>", r#"{"pinnedList":1}"#].iter().all(|s| exported(s).is_none()));
    }
}
