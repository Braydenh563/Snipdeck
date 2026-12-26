//! Any colour in `.snipdeck` archives (format 1.5): the five colour fields carry `#rrggbb`, older
//! archives still import, and a value that is neither a name nor lower-case hex is refused.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::io::Cursor;

use common::*;
use serde_json::{Value, json};
use snipdeck_core::{Colour, Group};
use snipdeck_portable::{BoardLayout, ExportOptions, ImportOptions, import_archive};
use snipdeck_store::{BoardRepo, GroupRepo, ItemRepo, ListRepo, Store, TagRepo};

const BOARD: Colour = Colour::Custom([0x10, 0x20, 0x30]);
const LIST: Colour = Colour::Custom([0xff, 0xff, 0x00]);
const GROUP: Colour = Colour::Custom([0x3a, 0x7b, 0xd5]);
const TAG: Colour = Colour::Custom([0x01, 0x02, 0x03]);
const ITEM: Colour = Colour::Rose;

fn keep_boards() -> ImportOptions<'static> {
    ImportOptions {
        layout: BoardLayout::KeepBoards,
        ..ImportOptions::default()
    }
}

/// One board, list, group, tag and item, each with a colour.
fn coloured() -> Store {
    let mut s = store();
    let mut tag_row = tag(&mut s, "mail");
    tag_row.colour = Some(TAG);
    s.update_tag(&tag_row).unwrap();
    let mut work = board(&mut s, "Work");
    work.accent = Some(BOARD);
    s.update_board(&work).unwrap();
    let mut replies = list(&mut s, work.id, "Replies");
    replies.accent = Some(LIST);
    s.update_list(&replies).unwrap();
    let mut item = text_item(&mut s, replies.id, "A", "a");
    item.label = Some(ITEM);
    item.tags = [tag_row.id].into_iter().collect();
    s.update_item(&item, None).unwrap();
    let mut group = Group::new(replies.id, name("Pair"));
    group.colour = Some(GROUP);
    s.import_groups(replies.id, &[(group, vec![item.id])])
        .unwrap();
    s
}

fn colours(s: &Store) -> [Option<Colour>; 5] {
    let board = s
        .boards()
        .unwrap()
        .into_iter()
        .find(|b| b.name.as_str() == "Work")
        .unwrap();
    let list = s.lists(board.id).unwrap().remove(0);
    [
        board.accent,
        list.accent,
        s.groups_of(list.id).unwrap()[0].group.colour,
        s.tags().unwrap()[0].colour,
        first_item(s).label,
    ]
}

fn import(bytes: &[u8]) -> Result<Store, snipdeck_portable::Error> {
    let mut fresh = store();
    let report = import_archive(&mut fresh, Cursor::new(bytes), "b", at(200), &keep_boards())?;
    assert!(!report.has_warnings(), "{:?}", report.warnings);
    Ok(fresh)
}

/// Every object in `items.json` that has `key`.
fn each(value: &mut Value, key: &str, change: &dyn Fn(&mut Value)) {
    match value {
        Value::Object(map) => {
            if let Some(found) = map.get_mut(key) {
                change(found);
            }
            map.values_mut().for_each(|v| each(v, key, change));
        }
        Value::Array(list) => list.iter_mut().for_each(|v| each(v, key, change)),
        _ => {}
    }
}

#[test]
fn custom_colours_round_trip_as_hex_in_format_1_5() {
    let source = coloured();
    assert_eq!(
        colours(&source),
        [BOARD, LIST, GROUP, TAG, ITEM].map(Some),
        "the fixture holds what it says"
    );
    let bytes = export_bytes(&source, &ExportOptions::default());
    let manifest: Value = serde_json::from_slice(&entries(&bytes)["manifest.json"]).unwrap();
    assert_eq!(manifest["format_version"], "1.5");
    let text = String::from_utf8(entries(&bytes)["items.json"].clone()).unwrap();
    for hex in ["#102030", "#ffff00", "#3a7bd5", "#010203"] {
        assert!(text.contains(&format!("\"{hex}\"")), "{hex}");
    }
    assert_eq!(colours(&import(&bytes).unwrap()), colours(&source));
}

#[test]
fn a_1_4_archive_with_names_still_imports() {
    let bytes = export_bytes(&coloured(), &ExportOptions::default());
    let old = edit_json(&bytes, "items.json", |doc| {
        for key in ["accent", "colour", "label"] {
            each(doc, key, &|v| *v = json!("teal"));
        }
    });
    let old = edit_json(&old, "manifest.json", |m| {
        m["format_version"] = json!("1.4");
    });
    assert_eq!(colours(&import(&old).unwrap()), [Some(Colour::Teal); 5]);
}

#[test]
fn a_colour_that_is_neither_a_name_nor_lower_case_hex_is_refused() {
    let bytes = export_bytes(&coloured(), &ExportOptions::default());
    for junk in ["#FFFF00", "#fff", "pink", "#ffff0000", ""] {
        for key in ["accent", "colour", "label"] {
            let bad = edit_json(&bytes, "items.json", |doc| {
                each(doc, key, &|v| *v = json!(junk));
            });
            assert!(import(&bad).is_err(), "{key} {junk:?}");
        }
    }
}
