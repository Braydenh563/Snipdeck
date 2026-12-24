//! Property tests for the settings file: what is saved is what loads, and a file with fields
//! this build does not know, or without fields it does, still loads.
//!
//! 64 cases a property: each writes and reads one small file in a temporary folder.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

use std::collections::BTreeMap;

use proptest::prelude::*;
use serde_json::{Map, Value};
use snipdeck_app::paths::{LoadOutcome, SETTINGS_FILE, read_settings};
use snipdeck_app::settings::{Settings, Theme};
use snipdeck_app::settings_store::write_atomic;

/// A random change to the defaults: in-range values for a spread of field kinds (numbers,
/// switches, enums, text, lists, a map and fields a newer build wrote).
#[derive(Debug, Clone)]
struct Delta {
    theme: u8,
    language: String,
    panel_width: u32,
    backups_keep: u32,
    trash_days: u32,
    clipboard_clear_secs: u32,
    recent_max_entries: u32,
    idle_lock_minutes: u32,
    flags: [bool; 12],
    start_board: String,
    backup_folder: String,
    hints_seen: Vec<String>,
    sorts: BTreeMap<String, String>,
    later: BTreeMap<String, Value>,
}

fn json_value() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (-1000i64..1000).prop_map(Value::from),
        "\\PC{0,10}".prop_map(Value::String),
        proptest::collection::vec((0i64..9).prop_map(Value::from), 0..3).prop_map(Value::Array),
    ]
}

/// Field names no build knows (every real one is a plain `snake_case` word).
fn unknown_key() -> impl Strategy<Value = String> {
    "x_[a-z]{1,8}"
}

fn delta() -> impl Strategy<Value = Delta> {
    let numbers = (
        0u8..3,
        300u32..700,
        1u32..30,
        1u32..90,
        10u32..120,
        100u32..500,
        1u32..60,
    );
    let text = (
        "[a-z]{0,2}(-[A-Z]{2})?",
        "\\PC{0,12}",
        "\\PC{0,12}",
        proptest::collection::vec("[a-z-]{1,8}", 0..4),
        proptest::collection::btree_map(
            prop_oneof![Just("all".to_owned()), Just("pinned".to_owned())],
            prop_oneof![
                Just("most-used".to_owned()),
                Just("recently-used".to_owned())
            ],
            0..3,
        ),
        proptest::collection::btree_map(unknown_key(), json_value(), 0..4),
    );
    (numbers, any::<[bool; 12]>(), text).prop_map(
        |(
            (theme, panel_width, backups_keep, trash_days, clear, recent, idle),
            flags,
            (language, start_board, backup_folder, hints, sorts, later),
        )| Delta {
            theme,
            language,
            panel_width,
            backups_keep,
            trash_days,
            clipboard_clear_secs: clear,
            recent_max_entries: recent,
            idle_lock_minutes: idle,
            flags,
            start_board,
            backup_folder,
            hints_seen: hints,
            sorts,
            later,
        },
    )
}

/// Fields that load derives from others, so they are not compared one by one.
const COUPLED: [&str; 6] = [
    "version",
    "recent_history",
    "recent_history_asked",
    "hotkeys",
    "programs",
    "no_paste_apps",
];

/// Defaults changed by `d`, then put in range the way every load and every edit does.
#[allow(
    clippy::field_reassign_with_default,
    reason = "the settings are many independent fields; assigning them one by one reads best"
)]
fn settings_of(d: &Delta) -> Settings {
    let mut s = Settings::default();
    s.theme = [Theme::System, Theme::Light, Theme::Dark][usize::from(d.theme)];
    s.language.clone_from(&d.language);
    s.panel_width = d.panel_width;
    s.backups_keep = d.backups_keep;
    s.trash_days = d.trash_days;
    s.clipboard_clear_secs = d.clipboard_clear_secs;
    s.recent_max_entries = d.recent_max_entries;
    s.idle_lock_minutes = d.idle_lock_minutes;
    let f = d.flags;
    s.autostart = f[0];
    s.close_to_tray = f[1];
    s.panel_hide_on_blur = f[2];
    s.panel_pinned = f[3];
    s.reduce_motion = f[4];
    s.expand_triggers = f[5];
    s.suggest_triggers = f[6];
    s.main_sidebar_collapsed = f[7];
    s.show_numbers = f[8];
    s.recent_paused = f[9];
    s.editor_more_open = f[10];
    s.onboarded = f[11];
    s.start_board.clone_from(&d.start_board);
    s.backup_folder.clone_from(&d.backup_folder);
    s.hints_seen.clone_from(&d.hints_seen);
    s.section_sorts = d.sorts.clone();
    s.later = d.later.clone();
    s.sanitize();
    s
}

fn save_and_load(s: &Settings) -> snipdeck_app::paths::Loaded {
    let dir = tempfile::tempdir().unwrap();
    write_atomic(dir.path(), s).unwrap();
    read_settings(dir.path())
}

fn object(s: &Settings) -> Map<String, Value> {
    match serde_json::from_str(&s.to_json()).unwrap() {
        Value::Object(map) => map,
        other => panic!("settings are a JSON object, got {other}"),
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Save then load is the identity (for settings that are in range, as every saved one is),
    /// and the file is read as it stands: nothing is set aside.
    #[test]
    fn save_then_load_is_the_identity(d in delta()) {
        let s = settings_of(&d);
        let loaded = save_and_load(&s);
        prop_assert_eq!(loaded.outcome, LoadOutcome::Read);
        prop_assert_eq!(&loaded.settings, &s);
        prop_assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    /// Whatever numbers a file holds, loading puts them in range once: a second save and load
    /// changes nothing more.
    #[test]
    fn loading_settles_in_one_step(mut d in delta(), wild in any::<[u32; 6]>()) {
        d.panel_width = wild[0];
        d.backups_keep = wild[1];
        d.trash_days = wild[2];
        d.clipboard_clear_secs = wild[3];
        d.recent_max_entries = wild[4];
        d.idle_lock_minutes = wild[5];
        let mut s = settings_of(&d);
        // Put the raw wild numbers back after the sanitizing above.
        s.panel_width = wild[0];
        s.backups_keep = wild[1];
        s.trash_days = wild[2];
        s.clipboard_clear_secs = wild[3];
        s.recent_max_entries = wild[4];
        s.idle_lock_minutes = wild[5];
        let once = Settings::from_json(&s.to_json());
        let twice = Settings::from_json(&once.to_json());
        prop_assert_eq!(twice, once);
    }

    /// A field this build does not know never fails the load, is kept, and is written back.
    #[test]
    fn an_unknown_field_never_fails_load(
        d in delta(),
        extra in proptest::collection::btree_map(unknown_key(), json_value(), 1..4),
    ) {
        let s = settings_of(&d);
        let mut obj = object(&s);
        for (k, v) in &extra {
            obj.insert(k.clone(), v.clone());
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(SETTINGS_FILE), Value::Object(obj).to_string()).unwrap();
        let loaded = read_settings(dir.path());
        prop_assert_eq!(loaded.outcome, LoadOutcome::Read);
        // Every known field is as it was...
        let mut expected = s.clone();
        expected.later.extend(extra.clone());
        prop_assert_eq!(&loaded.settings, &expected);
        // ...and saving again keeps the unknown ones.
        let again = object(&loaded.settings);
        for (k, v) in &extra {
            prop_assert_eq!(again.get(k), Some(v), "{} was lost on the next save", k);
        }
    }

    /// A field missing from the file takes its default; the rest are as they were. Nothing fails.
    #[test]
    fn a_missing_field_never_fails_load(d in delta(), drop in proptest::collection::vec(any::<prop::sample::Index>(), 1..8)) {
        let s = settings_of(&d);
        let full = object(&s);
        let default = object(&Settings::default());
        // Only fields that differ from their default can show a drop: one that already holds the
        // default reads the same whether it was dropped or kept.
        let keys: Vec<String> = full.keys().cloned().collect();
        let droppable: Vec<String> = keys
            .iter()
            .filter(|k| full.get(*k) != default.get(*k) && !COUPLED.contains(&k.as_str()))
            .cloned()
            .collect();
        prop_assume!(!droppable.is_empty());
        let dropped: Vec<String> = drop.iter().map(|i| droppable[i.index(droppable.len())].clone()).collect();
        let mut obj = full.clone();
        for k in &dropped {
            obj.remove(k);
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(SETTINGS_FILE), Value::Object(obj).to_string()).unwrap();
        let loaded = read_settings(dir.path());
        prop_assert_eq!(loaded.outcome, LoadOutcome::Read);
        let got = object(&loaded.settings);
        // Fields that load derives from others (a safety switch needing its question answered,
        // chords de-duplicated against each other, the legacy exclusion list folded in) are
        // not compared one by one.
        for k in &keys {
            if COUPLED.contains(&k.as_str()) {
                continue;
            }
            let want = if dropped.contains(k) { default.get(k) } else { full.get(k) };
            prop_assert_eq!(got.get(k), want, "field {}", k);
        }
    }
}
