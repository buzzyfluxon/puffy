// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use serde_json::{Map, Value as Json, json};
use toml_edit::{Array, ArrayOfTables, Item, Table, TableLike, value};

const KINDS: &[&str] = &[
    "title",
    "clock",
    "calendar",
    "todo",
    "note",
    "weather",
    "music",
    "system",
    "batteries",
    "power",
    "picture",
];
const ON_LOCK: &[&str] = &["title", "calendar", "todo", "note", "weather", "batteries"];
const ANCHORS: &[&str] = &[
    "top-left",
    "top",
    "top-right",
    "left",
    "middle",
    "right",
    "bottom-left",
    "bottom",
    "bottom-right",
];
const SIZES: &[&str] = &["medium", "small", "large"];
const STYLES: &[&str] = &["glass", "dark", "light", "plain"];
const MOST: usize = 40;
const TEXT_MOST: usize = 2000;
const WHOLE: i64 = 10_000;
const LATEST: i64 = 1 << 40;

pub(crate) fn defaults() -> Json {
    let card = |kind: &str, lock: bool, anchor: &str, x: i64, y: i64, size: &str, style: &str| {
        json!({
            "kind": kind, "lock": lock, "screen": "", "anchor": anchor, "x": x, "y": y,
            "size": size, "style": style, "text": "", "file": "", "seconds": kind == "clock",
            "edited": 0,
        })
    };
    json!([
        card("title", false, "top", 0, 1900, "medium", "plain"),
        card("clock", false, "bottom-left", 1340, -1100, "medium", "dark"),
        card("power", false, "bottom-left", 1040, -1340, "small", "plain"),
        card("todo", false, "top-right", -1738, 3600, "small", "dark"),
        card("calendar", false, "top-right", -800, 3600, "small", "dark"),
        card("note", false, "top-right", -800, 5400, "medium", "dark"),
        card("weather", true, "bottom-left", 500, -900, "medium", "dark"),
        card(
            "calendar",
            true,
            "bottom-right",
            -500,
            -900,
            "medium",
            "dark"
        ),
    ])
}

fn clean(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .map(|sign| {
            if sign.is_control() && sign != '\n' {
                ' '
            } else {
                sign
            }
        })
        .take(TEXT_MOST)
        .collect()
}

fn read_card(table: &dyn TableLike) -> Option<Json> {
    let mut card = Map::new();
    let text = |key: &str| match table.get(key) {
        Some(item) => item.as_str(),
        None => Some(""),
    };
    let choice = |key: &str, all: &[&'static str]| match table.get(key) {
        Some(item) => all
            .iter()
            .find(|name| item.as_str() == Some(**name))
            .copied(),
        None => Some(all[0]),
    };
    let switch = |key: &str| table.get(key).map_or(Some(false), Item::as_bool);
    let number = |key: &str| table.get(key).map_or(Some(0), Item::as_integer);
    let kind = choice("kind", KINDS)?;
    card.insert("kind".into(), json!(kind));
    let lock = switch("lock")? && ON_LOCK.contains(&kind);
    card.insert("lock".into(), json!(lock));
    card.insert("screen".into(), json!(text("screen")?));
    card.insert("anchor".into(), json!(choice("anchor", ANCHORS)?));
    for key in ["x", "y"] {
        card.insert(key.into(), json!(number(key)?.clamp(-WHOLE, WHOLE)));
    }
    card.insert("size".into(), json!(choice("size", SIZES)?));
    card.insert("style".into(), json!(choice("style", STYLES)?));
    card.insert("text".into(), json!(clean(text("text")?)));
    let file = Some(text("file")?).filter(|file| is_picture(file));
    card.insert("file".into(), json!(file.unwrap_or_default()));
    card.insert("seconds".into(), json!(switch("seconds")?));
    card.insert("edited".into(), json!(number("edited")?.clamp(0, LATEST)));
    Some(Json::Object(card))
}

pub(crate) fn read(item: &Item) -> Option<Json> {
    let cards: Vec<Json> = match item {
        Item::ArrayOfTables(tables) => tables.iter().filter_map(|t| read_card(t)).collect(),
        _ => item
            .as_array()?
            .iter()
            .filter_map(|entry| read_card(entry.as_inline_table()?))
            .collect(),
    };
    Some(Json::Array(cards.into_iter().take(MOST).collect()))
}

pub(crate) fn is_picture(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.is_empty()
        || (bytes.len() > 7
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/')
            && path.chars().count() <= 1000
            && !path.chars().any(char::is_control))
}

fn write_card(new: &Json, known: &[String]) -> Option<Table> {
    let new = new.as_object()?;
    let mut card = Table::new();
    let choice = |key: &str, all: &[&'static str]| {
        let given = new.get(key)?.as_str()?;
        all.iter().find(|name| **name == given).copied()
    };
    let text = |key: &str, most: usize| {
        new.get(key)?
            .as_str()
            .filter(|text| text.chars().count() <= most)
            .filter(|text| !text.chars().any(|c| c.is_control() && c != '\n'))
    };
    let place = |key: &str| {
        let number = new.get(key)?.as_i64()?;
        (-WHOLE..=WHOLE).contains(&number).then_some(number)
    };
    let switch = |key: &str| new.get(key)?.as_bool();
    let kind = choice("kind", KINDS)?;
    let lock = switch("lock")?;
    if lock && !ON_LOCK.contains(&kind) {
        return None;
    }
    let screen = new.get("screen")?.as_str().filter(|key| {
        key.is_empty() || crate::screens::is_key(key) || known.iter().any(|k| k == key)
    })?;
    let edited = new
        .get("edited")?
        .as_i64()
        .filter(|when| (0..=LATEST).contains(when))?;
    card.insert("kind", value(kind));
    card.insert("lock", value(lock));
    card.insert("screen", value(screen));
    card.insert("anchor", value(choice("anchor", ANCHORS)?));
    card.insert("x", value(place("x")?));
    card.insert("y", value(place("y")?));
    card.insert("size", value(choice("size", SIZES)?));
    card.insert("style", value(choice("style", STYLES)?));
    card.insert("text", value(text("text", TEXT_MOST)?));
    card.insert("file", value(text("file", 1000).filter(|f| is_picture(f))?));
    card.insert("seconds", value(switch("seconds")?));
    card.insert("edited", value(edited));
    (new.len() == card.len()).then_some(card)
}

pub(crate) fn write(new: &Json, old: Option<&Item>) -> Option<Item> {
    let list = new.as_array().filter(|list| list.len() <= MOST)?;
    let known: Vec<String> = old
        .and_then(read)
        .and_then(|cards| {
            cards.as_array().map(|cards| {
                cards
                    .iter()
                    .filter_map(|card| card["screen"].as_str().map(str::to_owned))
                    .collect()
            })
        })
        .unwrap_or_default();
    let mut cards: Vec<Table> = list
        .iter()
        .map(|card| write_card(card, &known))
        .collect::<Option<_>>()?;
    cards.extend(old.map(unreadable).unwrap_or_default());
    if cards.is_empty() {
        return Some(value(Array::new()));
    }
    Some(Item::ArrayOfTables(
        cards.into_iter().collect::<ArrayOfTables>(),
    ))
}

fn unreadable(item: &Item) -> Vec<Table> {
    let tables: Vec<Table> = match item {
        Item::ArrayOfTables(tables) => tables.iter().cloned().collect(),
        _ => item
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| Some(entry.as_inline_table()?.clone().into_table()))
            .collect(),
    };
    tables
        .into_iter()
        .filter(|table| read_card(table).is_none())
        .collect()
}

pub(crate) fn too_many(cards: &[Json]) -> bool {
    cards.len() > MOST
}

pub(crate) fn valid(card: &Json) -> bool {
    let known = card["screen"].as_str().unwrap_or_default().to_owned();
    write_card(card, &[known]).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use toml_edit::DocumentMut;

    fn card(change: &[(&str, Json)]) -> Json {
        let mut card = defaults()[5].clone();
        for (key, new) in change {
            card[*key] = new.clone();
        }
        card
    }

    #[test]
    fn comes_back_as_it_was_written() {
        let list = json!([
            card(&[("text", json!("Milk\n\"Brot\" \\ \u{e4}"))]),
            card(&[
                ("kind", json!("picture")),
                ("file", json!("C:\\My pictures\\a.jpg"))
            ]),
        ]);
        for list in [list, defaults(), json!([])] {
            let mut file = DocumentMut::new();
            file.insert("desktop", Item::Table(Table::new()));
            file["desktop"]["items"] = write(&list, None).unwrap();
            let text = file.to_string();
            let again: DocumentMut = text.parse().unwrap();
            assert_eq!(read(&again["desktop"]["items"]), Some(list), "{text}");
        }
    }

    #[test]
    fn refuses_what_is_not_a_card() {
        for wrong in [
            card(&[("kind", json!("moon"))]),
            card(&[("x", json!(10_001))]),
            card(&[("x", json!(0.5))]),
            card(&[("text", json!("a\tb"))]),
            card(&[("text", json!("x".repeat(2001)))]),
            card(&[("style", json!("pink"))]),
            card(&[("screen", json!("Monitor 2"))]),
            card(&[("edited", json!(-1))]),
            card(&[("more", json!(1))]),
            card(&[("file", json!(r"\\server\share\a.jpg"))]),
            card(&[("file", json!("https://example.com/a.jpg"))]),
            card(&[("kind", json!("clock")), ("lock", json!(true))]),
            json!({"kind": "note"}),
            json!("note"),
        ] {
            assert!(write(&json!([wrong.clone()]), None).is_none(), "{wrong}");
        }
        assert!(write(&json!(vec![card(&[]); 41]), None).is_none());
        assert!(write(&json!({}), None).is_none());
    }

    #[test]
    fn reads_a_file_of_a_newer_version() {
        let file: DocumentMut = "items = [{ kind = \"clock\", seconds = true }, { kind = \"moon\" }, { kind = \"note\", glow = 1 }]"
            .parse()
            .unwrap();
        let cards = read(&file["items"]).unwrap();
        let kinds: Vec<_> = cards
            .as_array()
            .unwrap()
            .iter()
            .map(|c| &c["kind"])
            .collect();
        assert_eq!(kinds, ["clock", "note"]);
        assert_eq!(cards[0]["size"], "medium");
    }

    #[test]
    fn what_is_in_the_file_never_blocks_a_change() {
        let long = "x".repeat(2500);
        let text = format!(
            r#"items = [
                {{ kind = "picture", file = '\\server\share\a.jpg' }},
                {{ kind = "picture", file = 'C:\Pictures\a.jpg' }},
                {{ kind = "clock", lock = true, edited = -5, x = 99999 }},
                {{ kind = "note", text = "a\tb{long}", screen = "Monitor 2", edited = 9000000000000000000 }},
            ]"#
        );
        let file: DocumentMut = text.parse().unwrap();
        let cards = read(&file["items"]).unwrap();
        assert_eq!(cards[0]["file"], "", "not from the network");
        assert_eq!(cards[1]["file"], "C:\\Pictures\\a.jpg");
        assert_eq!(cards[2]["lock"], false);
        assert!(cards[3]["text"].as_str().unwrap().starts_with("a b"));
        assert!(write(&cards, Some(&file["items"])).is_some());
        assert!(cards.as_array().unwrap().iter().all(valid));
    }

    #[test]
    fn a_note_with_a_slip_in_it_survives_a_change_in_the_app() {
        for text in [
            "[[items]]\nkind = \"note\"\ntext = \"Mine\"\nsize = \"smal\"\n[[items]]\nkind = \"clock\"\n",
            "items = [{ kind = \"note\", text = \"Mine\", size = \"smal\" }, { kind = \"clock\" }]\n",
        ] {
            let mut file: DocumentMut = text.parse().unwrap();
            let cards = read(&file["items"]).unwrap();
            assert_eq!(cards.as_array().unwrap().len(), 1);
            file["items"] = write(&json!([]), Some(&file["items"])).unwrap();
            let after = file.to_string();
            assert!(
                after.contains("text = \"Mine\"") && !after.contains("clock"),
                "{after}"
            );
            assert_eq!(read(&file["items"]), Some(json!([])));
        }
    }

    #[test]
    fn agrees_with_the_widgets() {
        let source = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/smooth/crates/core/src/desk.rs"
        ))
        .unwrap();
        let plain = source.to_lowercase();
        for name in KINDS.iter().chain(ANCHORS).chain(SIZES).chain(STYLES) {
            assert!(plain.contains(&name.replace('-', "")), "{name}");
        }
        assert!(source.contains(&format!("MOST: usize = {MOST};")));
        assert!(source.contains(&format!("TEXT_MOST: usize = {TEXT_MOST};")));
        let first = source.split("fn first()").nth(1).unwrap();
        let lines = first
            .lines()
            .filter(|line| line.contains("item(") && !line.contains("let item"));
        let cards = defaults();
        let cards = cards.as_array().unwrap();
        assert_eq!(lines.clone().count(), cards.len());
        for (line, card) in lines.zip(cards) {
            let name = |key: &str| card[key].as_str().unwrap().replace('-', "");
            let values = [
                name("kind"),
                name("anchor"),
                card["x"].to_string(),
                card["y"].to_string(),
                name("size"),
                name("style"),
            ];
            let wanted = format!("item({})", values.join(", "));
            assert!(line.to_lowercase().contains(&wanted), "{wanted} in {line}");
            assert_eq!(line.contains("lock: true"), card["lock"] == true, "{line}");
            assert_eq!(line.contains("seconds: true"), card["seconds"] == true);
        }
    }
}
