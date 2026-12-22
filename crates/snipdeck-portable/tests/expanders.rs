//! The text-expander importers: Beeftext, `TextExpander`, `PhraseExpress` and Espanso.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]
#![allow(
    unknown_lints,
    clippy::assert_is_empty,
    reason = "`assert!(x.is_empty())` reads fine; the lint is newer than our pinned toolchain"
)]

mod common;

use std::fmt::Write as _;
use std::fs;

use common::*;
use snipdeck_core::{CaseMode, ItemKind, Trigger, TriggerEnd, TriggerOptions};
use snipdeck_portable::{Error, ImportOptions, ImportReport, Limits, MergeStrategy, Warning};
use snipdeck_store::{BlobStore, BoardRepo, ItemRepo, ListRepo, Store, TriggerRepo};

/// (title, trigger or "", kind key, text) of one item.
type Entry = (String, String, String, String);

/// (board, list, items) for everything in the library.
type Contents = Vec<(String, String, Vec<Entry>)>;

fn contents(store: &Store) -> Contents {
    let mut out = Vec::new();
    for board in store.boards().unwrap() {
        for list in store.lists(board.id).unwrap() {
            let items = store
                .items(list.id)
                .unwrap()
                .into_iter()
                .map(|item| {
                    let formats = store.formats(item.id).unwrap();
                    let snipdeck_core::Format::Text(c) = formats.primary() else {
                        panic!("not text")
                    };
                    (
                        item.title,
                        store
                            .trigger_of(item.id)
                            .unwrap()
                            .map(|t| t.to_string())
                            .unwrap_or_default(),
                        item.kind.key().to_owned(),
                        String::from_utf8(store.read(c).unwrap().into_owned()).unwrap(),
                    )
                })
                .collect();
            out.push((board.name.to_string(), list.name.to_string(), items));
        }
    }
    out
}

fn e(title: &str, kind: ItemKind, text: &str) -> Entry {
    et(title, "", kind, text)
}

/// An entry with a trigger.
fn et(title: &str, trigger: &str, kind: ItemKind, text: &str) -> Entry {
    (
        title.to_owned(),
        trigger.to_owned(),
        kind.key().to_owned(),
        text.to_owned(),
    )
}

fn small(max_items: usize) -> ImportOptions<'static> {
    ImportOptions {
        limits: Limits {
            max_items,
            ..Limits::default()
        },
        ..ImportOptions::default()
    }
}

fn notes(report: &ImportReport) -> Vec<String> {
    report
        .warnings
        .iter()
        .filter_map(|w| match w {
            Warning::Note(n) => Some(n.to_string()),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------- Beeftext

fn beeftext(json: &[u8], opts: &ImportOptions<'_>) -> (Store, ImportReport) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("export.json");
    fs::write(&path, json).unwrap();
    let mut s = store();
    let report = snipdeck_portable::import_beeftext(&mut s, &path, at(9), opts).unwrap();
    assert_healthy(&s);
    (s, report)
}

fn beeftext_err(json: &[u8]) -> Error {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("export.json");
    fs::write(&path, json).unwrap();
    let mut s = store();
    snipdeck_portable::import_beeftext(&mut s, &path, at(9), &ImportOptions::default()).unwrap_err()
}

const BEEFTEXT: &str = r#"{
  "version": 8,
  "groups": [
    {"uuid": "g-1", "name": "Email", "description": "", "enabled": true},
    {"uuid": "g-2", "name": "Work", "enabled": true}
  ],
  "combos": [
    {"uuid": "c-1", "name": "Greeting", "keyword": ";hi", "snippet": "Hello there,\nBest", "group": "g-1"},
    {"uuid": "c-2", "name": "", "keyword": ";sig", "snippet": "Regards, #{cursor}", "group": "g-1"},
    {"uuid": "c-3", "name": "Stamp", "keyword": ";ts", "snippet": "Today: #{date} at #{time}", "group": "g-2"},
    {"uuid": "c-4", "name": "Paste", "keyword": ";pp", "snippet": "Wrapped: #{clipboard} {braces}", "group": "g-2"},
    {"uuid": "c-5", "name": "Ask", "keyword": ";ask", "snippet": "Dear #{input:Customer name}", "group": "g-2"},
    {"uuid": "c-6", "name": "Odd", "keyword": ";odd", "snippet": "Run #{powershell:C:\\x.ps1} now {x}", "group": "g-2"},
    {"uuid": "c-7", "name": "Loose", "keyword": ";loose", "snippet": "no group", "group": "missing"},
    {"uuid": "c-8", "name": "Blank", "keyword": ";blank", "snippet": "  ", "group": "g-2"},
    "junk",
    {"uuid": "c-9", "name": "NoSnippet", "keyword": ";n"}
  ]
}"#;

#[test]
fn beeftext_maps_groups_keywords_and_variables() {
    let (s, report) = beeftext(BEEFTEXT.as_bytes(), &ImportOptions::default());
    let b = "Imported from Beeftext";
    assert_eq!(
        contents(&s),
        [
            (
                b.to_owned(),
                "Email".to_owned(),
                vec![
                    et("Greeting", ";hi", ItemKind::Text, "Hello there,\nBest"),
                    et(
                        "Regards, {cursor}",
                        ";sig",
                        ItemKind::Template,
                        "Regards, {cursor}"
                    ),
                ]
            ),
            (
                b.to_owned(),
                "Work".to_owned(),
                vec![
                    et(
                        "Stamp",
                        ";ts",
                        ItemKind::Template,
                        "Today: {date} at {time}"
                    ),
                    et(
                        "Paste",
                        ";pp",
                        ItemKind::Template,
                        "Wrapped: {clipboard} {{braces}}"
                    ),
                    et(
                        "Ask",
                        ";ask",
                        ItemKind::Template,
                        "Dear {field:Customer name}"
                    ),
                    et(
                        "Odd",
                        ";odd",
                        ItemKind::Text,
                        "Run #{powershell:C:\\x.ps1} now {x}"
                    ),
                ]
            ),
            (
                b.to_owned(),
                "Beeftext".to_owned(),
                vec![et("Loose", ";loose", ItemKind::Text, "no group")]
            ),
        ]
    );
    assert_eq!(report.items_added, 7);
    // The blank snippet, the string, and the combo without a snippet.
    assert_eq!(report.items_skipped, 3);
    assert!(
        notes(&report).iter().any(|n| n.contains("powershell")),
        "{:?}",
        report.warnings
    );
}

#[test]
fn beeftext_accepts_a_bare_array_of_combos_and_a_bom() {
    let json = "\u{feff}[{\"keyword\":\"kk\",\"snippet\":\"v\"}]";
    let (s, report) = beeftext(json.as_bytes(), &ImportOptions::default());
    assert_eq!(
        contents(&s)[0].2,
        [et("v", "kk", ItemKind::Text, "v")],
        "{report:?}"
    );
}

#[test]
fn beeftext_rejects_what_is_not_an_export() {
    for bad in [
        &b""[..],
        b"not json",
        b"42",
        b"{\"x\":1}",
        b"{\"combos\":3}",
    ] {
        assert!(
            matches!(beeftext_err(bad), Error::Malformed { .. }),
            "{}",
            String::from_utf8_lossy(bad)
        );
    }
}

#[test]
fn beeftext_deep_nesting_is_an_error_not_a_crash() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(matches!(
        beeftext_err(deep.as_bytes()),
        Error::Malformed { .. }
    ));
    let nested = format!(
        "{{\"combos\":[{{\"keyword\":\"a\",\"snippet\":\"b\",\"extra\":{}{}}}]}}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert!(matches!(
        beeftext_err(nested.as_bytes()),
        Error::Malformed { .. }
    ));
}

#[test]
fn beeftext_limits_items_size_and_bad_bytes() {
    let mut json = String::from("{\"combos\":[");
    for i in 0..20 {
        write!(json, "{{\"keyword\":\"k{i}\",\"snippet\":\"v{i}\"}},").unwrap();
    }
    json.push_str("{\"keyword\":\"last\",\"snippet\":\"v\"}]}");
    let (s, report) = beeftext(json.as_bytes(), &small(5));
    assert_eq!(contents(&s)[0].2.len(), 5);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Truncated { .. }))
    );

    // One snippet over 5 MB is skipped, the rest imported.
    let big = "x".repeat(5 * 1024 * 1024 + 1);
    let json = format!(
        "[{{\"keyword\":\"big\",\"snippet\":\"{big}\"}},{{\"keyword\":\"ok\",\"snippet\":\"fine\"}}]"
    );
    let (s, report) = beeftext(json.as_bytes(), &ImportOptions::default());
    assert_eq!(
        contents(&s)[0].2,
        [et("fine", "ok", ItemKind::Text, "fine")]
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::TooLarge { .. }))
    );

    // A file over the size limit is refused whole.
    let opts = ImportOptions {
        limits: Limits {
            max_json_bytes: 100,
            ..Limits::default()
        },
        ..ImportOptions::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("e.json");
    fs::write(&path, BEEFTEXT).unwrap();
    let mut s = store();
    assert!(matches!(
        snipdeck_portable::import_beeftext(&mut s, &path, at(9), &opts),
        Err(Error::LimitExceeded { .. })
    ));

    // Bad UTF-8 inside the JSON text is replaced, with a warning.
    let mut bytes = b"[{\"keyword\":\"k\",\"snippet\":\"a".to_vec();
    bytes.extend_from_slice(b"\xff\x81");
    bytes.extend_from_slice(b"b\"}]");
    let (s, report) = beeftext(&bytes, &ImportOptions::default());
    assert!(contents(&s)[0].2[0].3.contains('\u{fffd}'));
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::LossyText { .. }))
    );
}

#[test]
fn beeftext_two_cursors_fall_back_to_plain_text_and_duplicates_are_skipped() {
    let json = r#"[{"keyword":"cc","snippet":"a #{cursor} b #{cursor}"}]"#;
    let (s, report) = beeftext(json.as_bytes(), &ImportOptions::default());
    assert_eq!(
        contents(&s)[0].2,
        [et(
            "a #{cursor} b #{cursor}",
            "cc",
            ItemKind::Text,
            "a #{cursor} b #{cursor}"
        )]
    );
    assert!(!notes(&report).is_empty());

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("e.json");
    fs::write(&path, BEEFTEXT).unwrap();
    let mut s = store();
    let opts = ImportOptions {
        merge: MergeStrategy::SkipDuplicates,
        ..ImportOptions::default()
    };
    snipdeck_portable::import_beeftext(&mut s, &path, at(9), &opts).unwrap();
    let again = snipdeck_portable::import_beeftext(&mut s, &path, at(10), &opts).unwrap();
    assert_eq!(again.items_added, 0);
    assert_eq!(again.duplicates_skipped, 7);
}

// ---------------------------------------------------------------- CSV: TextExpander, PhraseExpress

type CsvImport = fn(
    &mut Store,
    &std::path::Path,
    snipdeck_core::Timestamp,
    &ImportOptions<'_>,
) -> snipdeck_portable::Result<ImportReport>;

fn csv_with(
    import: CsvImport,
    bytes: &[u8],
    opts: &ImportOptions<'_>,
) -> snipdeck_portable::Result<(Store, ImportReport)> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("export.csv");
    fs::write(&path, bytes).unwrap();
    let mut s = store();
    let report = import(&mut s, &path, at(9), opts)?;
    assert_healthy(&s);
    Ok((s, report))
}

fn te(bytes: &[u8]) -> (Store, ImportReport) {
    csv_with(
        snipdeck_portable::import_textexpander_csv::<Store>,
        bytes,
        &ImportOptions::default(),
    )
    .unwrap()
}

fn pe(bytes: &[u8]) -> (Store, ImportReport) {
    csv_with(
        snipdeck_portable::import_phraseexpress_csv::<Store>,
        bytes,
        &ImportOptions::default(),
    )
    .unwrap()
}

const TEXTEXPANDER: &str = "Abbreviation,Content,Label\r\n\
;hi,\"Hello,\r\nthere \"\"friend\"\"\",Greeting\r\n\
;cb,A %clipboard B %| C {x},Paste\r\n\
;fill,Hi %fillpart:name=who%,Fill-in\r\n\
;nolabel,plain text,\r\n\
,no abbreviation,Just a label\r\n\
;empty,,Empty\r\n\
\r\n";

#[test]
fn textexpander_csv_maps_abbreviation_content_and_label() {
    let (s, report) = te(TEXTEXPANDER.as_bytes());
    assert_eq!(
        contents(&s),
        [(
            "Imported from TextExpander".to_owned(),
            "TextExpander".to_owned(),
            vec![
                et(
                    "Greeting",
                    ";hi",
                    ItemKind::Text,
                    "Hello,\r\nthere \"friend\""
                ),
                et(
                    "Paste",
                    ";cb",
                    ItemKind::Template,
                    "A {clipboard} B {cursor} C {{x}}"
                ),
                et("Fill-in", ";fill", ItemKind::Text, "Hi %fillpart:name=who%"),
                et("plain text", ";nolabel", ItemKind::Text, "plain text"),
                e("Just a label", ItemKind::Text, "no abbreviation"),
            ]
        )]
    );
    assert_eq!(report.items_added, 5);
    assert_eq!(report.items_skipped, 1);
    assert!(
        notes(&report).iter().any(|n| n.contains("fill")),
        "{:?}",
        report.warnings
    );
}

#[test]
fn textexpander_csv_without_a_header_is_abbreviation_content_label_group() {
    let (s, _) = te(b";a,first,One,Mail\n;b,second,Two,Mail\n;c,third,Three,\n");
    let c = contents(&s);
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].1, "Mail");
    assert_eq!(c[0].2[1], et("Two", ";b", ItemKind::Text, "second"));
    assert_eq!(c[1].1, "TextExpander");
}

#[test]
fn textexpander_csv_groups_come_from_a_group_column() {
    let (s, _) = te(b"Group,Abbreviation,Content\nWork,;w,work\nwork ,;x,more\nHome,;h,home\n");
    let c = contents(&s);
    let names: Vec<_> = c.iter().map(|(_, l, i)| (l.as_str(), i.len())).collect();
    assert_eq!(names, [("Work", 2), ("Home", 1)]);
}

#[test]
fn textexpander_csv_reads_utf16_with_a_bom_and_tabs() {
    let text = "Abbreviation\tContent\n;t\tcafé\n";
    let bytes: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    let (s, report) = te(&bytes);
    assert_eq!(
        contents(&s)[0].2,
        [et("café", ";t", ItemKind::Text, "café")]
    );
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn csv_garbage_does_not_panic_and_imports_nothing() {
    for bad in [
        &b""[..],
        b"\n\n\n",
        b"Abbreviation,Content\n",
        b"\"unterminated,quote\nrest",
        b"\x00\x01\x02\xff\xfe",
        b",,,,,,\n,,,\n",
    ] {
        let (s, _) = te(bad);
        let (s2, _) = pe(bad);
        for st in [s, s2] {
            for (_, _, items) in contents(&st) {
                for (title, _, _, text) in items {
                    assert!(!title.is_empty() && !text.trim().is_empty());
                }
            }
        }
    }
    // An unterminated quote keeps what was read.
    let (s, _) = te(b"Abbreviation,Content\n;q,\"never closed\nstill text");
    assert_eq!(
        contents(&s)[0].2,
        [et(
            "never closed",
            ";q",
            ItemKind::Text,
            "never closed\nstill text"
        )]
    );
}

#[test]
fn csv_limits_rows_cell_size_and_file_size() {
    let mut csv = String::from("Abbreviation,Content\n");
    for i in 0..100 {
        writeln!(csv, ";a{i},body {i}").unwrap();
    }
    let (s, report) = csv_with(
        snipdeck_portable::import_textexpander_csv::<Store>,
        csv.as_bytes(),
        &small(10),
    )
    .unwrap();
    assert_eq!(contents(&s)[0].2.len(), 10);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Truncated { .. }))
    );

    let big = "x".repeat(5 * 1024 * 1024 + 1);
    let csv = format!("Abbreviation,Content\n;big,{big}\n;ok,fine\n");
    let (s, report) = te(csv.as_bytes());
    assert_eq!(
        contents(&s)[0].2,
        [et("fine", ";ok", ItemKind::Text, "fine")]
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::TooLarge { .. }))
    );

    let opts = ImportOptions {
        limits: Limits {
            max_json_bytes: 50,
            ..Limits::default()
        },
        ..ImportOptions::default()
    };
    assert!(matches!(
        csv_with(
            snipdeck_portable::import_textexpander_csv::<Store>,
            TEXTEXPANDER.as_bytes(),
            &opts
        ),
        Err(Error::LimitExceeded { .. })
    ));
}

#[test]
fn csv_many_columns_and_many_rows_stay_bounded() {
    // A million empty rows must not become a million records.
    let csv = format!("Abbreviation,Content\n{}", ",\n".repeat(1_000_000));
    let (s, _) = csv_with(
        snipdeck_portable::import_textexpander_csv::<Store>,
        csv.as_bytes(),
        &small(10),
    )
    .unwrap();
    assert!(contents(&s).is_empty());
}

const PHRASEEXPRESS: &str = "Description;Content;Autotext;Folder\n\
Greeting;\"Hello;\nthere\";hi;Mail\\Work\n\
Paste;Pasted: {#clipboard} {#caret} end;pp;Mail\\Work\n\
Stamp;On {#date} at {#time};ts;Mail\n\
Odd;Run {#shell calc} {#system}.;;\n\
Loose;no folder;;\n";

#[test]
fn phraseexpress_csv_maps_folders_autotext_and_macros() {
    let (s, report) = pe(PHRASEEXPRESS.as_bytes());
    let b = "Imported from PhraseExpress";
    assert_eq!(
        contents(&s),
        [
            (
                b.to_owned(),
                "Mail / Work".to_owned(),
                vec![
                    et("Greeting", "hi", ItemKind::Text, "Hello;\nthere"),
                    et(
                        "Paste",
                        "pp",
                        ItemKind::Template,
                        "Pasted: {clipboard} {cursor} end"
                    ),
                ]
            ),
            (
                b.to_owned(),
                "Mail".to_owned(),
                vec![et("Stamp", "ts", ItemKind::Template, "On {date} at {time}")]
            ),
            (
                b.to_owned(),
                "PhraseExpress".to_owned(),
                vec![
                    e("Odd", ItemKind::Text, "Run {#shell calc} {#system}."),
                    e("Loose", ItemKind::Text, "no folder"),
                ]
            ),
        ]
    );
    assert!(
        notes(&report).iter().any(|n| n.contains("shell")),
        "{:?}",
        report.warnings
    );
}

#[test]
fn phraseexpress_csv_without_a_header_is_description_then_content() {
    let (s, _) = pe(b"Hello,world body\nBye,see you\n");
    assert_eq!(
        contents(&s)[0].2,
        [
            e("Hello", ItemKind::Text, "world body"),
            e("Bye", ItemKind::Text, "see you")
        ]
    );
}

// ---------------------------------------------------------------- Espanso

const ESPANSO_BASE: &str = r#"
global_vars:
  - name: today
    type: date
    params:
      format: "%d/%m/%Y"
matches:
  - trigger: ":hi"
    replace: "Hello there"
  - triggers: [":sig", ":sign"]
    label: Signature
    replace: "Regards,\n$|$"
  - trigger: ":date"
    replace: "Today is {{mydate}} / {{today}}"
    vars:
      - name: mydate
        type: date
        params:
          format: "%Y-%m-%d"
  - trigger: ":clip"
    replace: "Pasted: {{clip}} {braces}"
    vars:
      - name: clip
        type: clipboard
  - trigger: ":shell"
    replace: "Out: {{out}}"
    vars:
      - name: out
        type: shell
        params:
          cmd: "echo hi"
  - trigger: ":echo"
    replace: "A{{e}}B {{clip}}"
    vars:
      - name: e
        type: echo
        params:
          echo: " {x} "
      - name: clip
        type: clipboard
  - trigger: ":echoonly"
    replace: "A{{e}}B"
    vars:
      - name: e
        type: echo
        params:
          echo: " {x} "
  - trigger: ":pick"
    replace: "Colour: {{c}}"
    vars:
      - name: c
        type: choice
        params:
          values: [red, green]
  - regex: "hello(?P<n>\\d)"
    replace: "never"
  - trigger: ":form"
    form: |
      Dear [[name]], pick [[kind]] [[plain]]
    form_fields:
      kind:
        type: choice
        values: [a, b]
      plain:
        default: "dflt"
  - trigger: ":md"
    markdown: "**bold**"
  - trigger: ":img"
    image_path: "x.png"
  - trigger: ":empty"
    replace: ""
  - trigger: ":badfmt"
    replace: "{{d}}"
    vars:
      - name: d
        type: date
        params:
          format: "%Q"
  - trigger: ":twocursors"
    replace: "a $|$ b $|$"
"#;

fn espanso_in(files: &[(&str, &str)], opts: &ImportOptions<'_>) -> (Store, ImportReport) {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let mut s = store();
    let report = snipdeck_portable::import_espanso(&mut s, dir.path(), at(9), opts).unwrap();
    assert_healthy(&s);
    (s, report)
}

#[test]
fn espanso_maps_triggers_vars_forms_and_reports_the_rest() {
    let (s, report) = espanso_in(
        &[("match/base.yml", ESPANSO_BASE)],
        &ImportOptions::default(),
    );
    let c = contents(&s);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].0, "Imported from Espanso");
    assert_eq!(c[0].1, "base");
    assert_eq!(
        c[0].2,
        [
            et("Hello there", ":hi", ItemKind::Text, "Hello there"),
            et(
                "Signature",
                ":sig",
                ItemKind::Template,
                "Regards,\n{cursor}"
            ),
            et(
                "Today is {datetime:%Y-%m-%d} / {datetime:%d/%m/%Y}",
                ":date",
                ItemKind::Template,
                "Today is {datetime:%Y-%m-%d} / {datetime:%d/%m/%Y}"
            ),
            et(
                "Pasted: {clipboard} {{braces}}",
                ":clip",
                ItemKind::Template,
                "Pasted: {clipboard} {{braces}}"
            ),
            et("Out: {{out}}", ":shell", ItemKind::Text, "Out: {{out}}"),
            et(
                "A {{x}} B {clipboard}",
                ":echo",
                ItemKind::Template,
                "A {{x}} B {clipboard}"
            ),
            et("A {x} B", ":echoonly", ItemKind::Text, "A {x} B"),
            et(
                "Colour: {choice:c|red|green}",
                ":pick",
                ItemKind::Template,
                "Colour: {choice:c|red|green}"
            ),
            et(
                "Dear {field:name}, pick {choice:kind|a|b} {field:plain|dflt}",
                ":form",
                ItemKind::Template,
                "Dear {field:name}, pick {choice:kind|a|b} {field:plain|dflt}\n"
            ),
            et("**bold**", ":md", ItemKind::Text, "**bold**"),
            et("{{d}}", ":badfmt", ItemKind::Text, "{{d}}"),
            et("a $|$ b $|$", ":twocursors", ItemKind::Text, "a $|$ b $|$"),
        ]
    );
    // regex, image, empty
    assert_eq!(report.items_skipped, 3);
    assert_eq!(report.items_added, 12);
    let all = notes(&report).join("\n");
    for needle in ["shell", "regex", "image", "markdown", "%Q", "`:sign`"] {
        assert!(all.contains(needle), "{needle} not in {all}");
    }
}

#[test]
fn espanso_takes_a_single_file_and_uses_the_file_name_as_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("emails.yaml");
    fs::write(&path, "matches:\n  - trigger: ':a'\n    replace: 'b'\n").unwrap();
    let mut s = store();
    snipdeck_portable::import_espanso(&mut s, &path, at(9), &ImportOptions::default()).unwrap();
    assert_eq!(contents(&s)[0].1, "emails");
}

#[test]
fn espanso_walks_a_config_folder_match_dir_only_and_skips_disabled_files() {
    let files = [
        ("config/default.yml", "toggle_key: ALT\n"),
        (
            "match/base.yml",
            "matches:\n  - trigger: ':a'\n    replace: 'A'\n",
        ),
        (
            "match/work/mail.yml",
            "matches:\n  - trigger: ':m'\n    replace: 'M'\n",
        ),
        (
            "match/_off.yml",
            "matches:\n  - trigger: ':o'\n    replace: 'O'\n",
        ),
        (
            "match/readme.txt",
            "matches:\n  - trigger: ':t'\n    replace: 'T'\n",
        ),
    ];
    let (s, report) = espanso_in(&files, &ImportOptions::default());
    let lists: Vec<_> = contents(&s)
        .into_iter()
        .map(|(_, l, i)| (l, i.len()))
        .collect();
    assert_eq!(
        lists,
        [("base".to_owned(), 1), ("work / mail".to_owned(), 1)]
    );
    assert!(
        notes(&report).iter().any(|n| n.contains("_off")),
        "{:?}",
        report.warnings
    );
}

#[test]
fn espanso_bad_files_do_not_stop_the_good_ones() {
    let files = [
        ("a.yml", "matches: [unclosed\n  - : :\n"),
        ("b.yml", "matches:\n  - trigger: ':ok'\n    replace: fine\n"),
        ("c.yml", "just a string\n"),
        ("d.yml", "matches: 12\n"),
        ("e.yml", "matches:\n  - 5\n  - [1]\n  - trigger: ':t'\n"),
    ];
    let (s, report) = espanso_in(&files, &ImportOptions::default());
    assert_eq!(
        contents(&s)[0].2,
        [et("fine", ":ok", ItemKind::Text, "fine")]
    );
    assert!(report.warnings.len() >= 3, "{:?}", report.warnings);
}

#[test]
fn espanso_alias_bombs_and_deep_nesting_are_refused_cheaply() {
    // The classic "billion laughs": each level refers to the one before it ten times.
    let mut bomb = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
    for i in 1..12 {
        let prev = format!("*a{}", i - 1);
        let items = vec![prev; 10].join(", ");
        writeln!(bomb, "a{i}: &a{i} [{items}]").unwrap();
    }
    bomb.push_str("matches:\n  - trigger: ':ok'\n    replace: fine\n");
    let deep = format!("matches: {}{}\n", "[".repeat(10_000), "]".repeat(10_000));
    let files = [("bomb.yml", bomb.as_str()), ("deep.yml", deep.as_str())];
    let started = std::time::Instant::now();
    let (s, report) = espanso_in(&files, &ImportOptions::default());
    assert!(started.elapsed().as_secs() < 20);
    assert!(contents(&s).is_empty(), "{:?}", contents(&s));
    assert!(report.warnings.len() >= 2, "{:?}", report.warnings);

    // A modest alias is fine.
    let ok = "base: &b {replace: shared}\nmatches:\n  - {trigger: ':x', <<: *b}\n  - {trigger: ':y', replace: *x}\n";
    let _ = espanso_in(&[("ok.yml", ok)], &ImportOptions::default());
}

#[test]
fn espanso_merge_keys_and_anchors_still_resolve() {
    let yaml = "shared: &b {replace: from merge}\nword: &w anchored text\nmatches:\n  - {trigger: ':x', <<: *b}\n  - {trigger: ':y', replace: *w}\n";
    let (s, report) = espanso_in(&[("m.yml", yaml)], &ImportOptions::default());
    let got = contents(&s);
    let all: Vec<&str> = got
        .iter()
        .flat_map(|c| c.2.iter().map(|x| x.3.as_str()))
        .collect();
    assert!(
        all.iter().any(|t| t.contains("from merge")),
        "{got:?} {:?}",
        report.warnings
    );
    assert!(all.iter().any(|t| t.contains("anchored text")), "{got:?}");
}

fn espanso_texts(yaml: &str) -> Vec<String> {
    let (s, report) = espanso_in(&[("m.yml", yaml)], &ImportOptions::default());
    let got = contents(&s);
    assert!(got.len() == 1, "{got:?} {:?}", report.warnings);
    got[0].2.iter().map(|c| c.3.clone()).collect()
}

#[test]
fn espanso_scalars_stay_text() {
    let yaml = "matches:\n  - {trigger: ':a', replace: yes}\n  - {trigger: ':b', replace: 007}\n  - {trigger: ':c', replace: 1_000}\n  - {trigger: ':d', replace: no}\n";
    assert_eq!(espanso_texts(yaml), ["yes", "007", "1_000", "no"]);
}

#[test]
fn espanso_one_anchor_merged_into_many_matches_imports() {
    let mut yaml = String::from("defaults: &d {replace: shared}\nmatches:\n");
    for i in 0..150 {
        writeln!(yaml, "  - {{trigger: ':t{i}', <<: *d}}").unwrap();
    }
    assert_eq!(espanso_texts(&yaml).len(), 150);
}

/// The old parser kept repeated keys and `get` found the first; so the first wins.
#[test]
fn espanso_duplicate_keys_first_wins() {
    let yaml = "matches:\n  - trigger: ':a'\n    replace: first\n    replace: second\n";
    assert_eq!(espanso_texts(yaml), ["first"]);
}

#[test]
fn espanso_limits_items_and_size_and_decodes_bad_bytes() {
    let mut yaml = String::from("matches:\n");
    for i in 0..50 {
        writeln!(yaml, "  - trigger: ':t{i}'\n    replace: 'v{i}'").unwrap();
    }
    let (s, report) = espanso_in(&[("m.yml", &yaml)], &small(7));
    assert_eq!(contents(&s)[0].2.len(), 7);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Truncated { .. }))
    );

    let big = "x".repeat(5 * 1024 * 1024 + 1);
    let yaml = format!(
        "matches:\n  - trigger: ':big'\n    replace: '{big}'\n  - trigger: ':ok'\n    replace: fine\n"
    );
    let (s, report) = espanso_in(&[("m.yml", &yaml)], &ImportOptions::default());
    assert_eq!(
        contents(&s)[0].2,
        [et("fine", ":ok", ItemKind::Text, "fine")]
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::TooLarge { .. }))
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("m.yml");
    fs::write(
        &path,
        b"matches:\n  - trigger: ':b'\n    replace: 'a\x81b'\n",
    )
    .unwrap();
    let mut s = store();
    let report =
        snipdeck_portable::import_espanso(&mut s, &path, at(9), &ImportOptions::default()).unwrap();
    assert!(contents(&s)[0].2[0].3.contains('\u{fffd}'));
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::LossyText { .. }))
    );

    let opts = ImportOptions {
        limits: Limits {
            max_json_bytes: 20,
            ..Limits::default()
        },
        ..ImportOptions::default()
    };
    fs::write(&path, ESPANSO_BASE).unwrap();
    let report = snipdeck_portable::import_espanso(&mut store(), &path, at(9), &opts).unwrap();
    assert_eq!(report.items_added, 0);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::TooLarge { .. }))
    );
}

#[test]
fn espanso_missing_path_and_empty_folder() {
    let mut s = store();
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        snipdeck_portable::import_espanso(
            &mut s,
            &dir.path().join("nope"),
            at(9),
            &ImportOptions::default()
        ),
        Err(Error::File { .. })
    ));
    let report =
        snipdeck_portable::import_espanso(&mut s, dir.path(), at(9), &ImportOptions::default())
            .unwrap();
    assert_eq!(report.items_added, 0);
}

#[test]
fn espanso_date_format_cannot_inject_placeholders() {
    let yaml = r#"matches:
  - trigger: ":inj"
    replace: "A {{d}} B"
    vars:
      - name: d
        type: date
        params:
          format: "%Y}{clipboard"
  - trigger: ":inj2"
    replace: "A {{d}} B"
    vars:
      - name: d
        type: date
        params:
          format: "{cursor}%Y"
  - trigger: ":lit"
    replace: "keep {clipboard} {cursor} {datetime:%Y} as text"
"#;
    let (s, report) = espanso_in(&[("m.yml", yaml)], &ImportOptions::default());
    let items = &contents(&s)[0].2;
    assert_eq!(
        items[0],
        et("A {{d}} B", ":inj", ItemKind::Text, "A {{d}} B")
    );
    assert_eq!(
        items[1],
        et("A {{d}} B", ":inj2", ItemKind::Text, "A {{d}} B")
    );
    assert_eq!(
        items[2],
        et(
            "keep {clipboard} {cursor} {datetime:%Y} as text",
            ":lit",
            ItemKind::Text,
            "keep {clipboard} {cursor} {datetime:%Y} as text"
        )
    );
    assert!(notes(&report).iter().any(|n| n.contains("date format")));
}

#[test]
fn literal_braces_stay_text_in_every_expander_importer() {
    let beef = br#"[{"name":"a","keyword":";a","snippet":"x {clipboard} {cursor} y"},
{"name":"b","keyword":";b","snippet":"x {clipboard} #{cursor}"}]"#;
    let (s, _) = beeftext(beef, &ImportOptions::default());
    let items = &contents(&s)[0].2;
    assert_eq!(
        items[0],
        et("a", ";a", ItemKind::Text, "x {clipboard} {cursor} y")
    );
    assert_eq!(
        items[1],
        et("b", ";b", ItemKind::Template, "x {{clipboard}} {cursor}")
    );
}

#[test]
fn csv_a_megabyte_of_commas_is_capped_per_row_and_noted_once() {
    let line = ",".repeat(1_000_000);
    let csv = format!("Abbreviation,Content\n;a,fine\n{line}\n{line}x\n;b,ok\n");
    let (s, report) = te(csv.as_bytes());
    assert_eq!(
        contents(&s)[0].2,
        [
            et("fine", ";a", ItemKind::Text, "fine"),
            et("ok", ";b", ItemKind::Text, "ok")
        ]
    );
    let columns = notes(&report)
        .iter()
        .filter(|n| n.contains("256 columns"))
        .count();
    assert_eq!(columns, 1);
}

#[test]
fn espanso_folder_stops_at_a_running_byte_budget() {
    let file = |n: usize| {
        format!(
            "matches:\n  - trigger: ':t{n}'\n    replace: '{}'\n",
            "x".repeat(400)
        )
    };
    let (a, b, c) = (file(1), file(2), file(3));
    let opts = ImportOptions {
        limits: Limits {
            max_total_bytes: (a.len() + b.len()) as u64 + 10,
            ..Limits::default()
        },
        ..ImportOptions::default()
    };
    let (s, report) = espanso_in(&[("a.yml", &a), ("b.yml", &b), ("c.yml", &c)], &opts);
    let lists: Vec<String> = contents(&s).into_iter().map(|c| c.1).collect();
    assert_eq!(lists, ["a", "b"]);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Truncated { .. }))
    );
}

// ---------------------------------------------------------------- Triggers

#[test]
fn espanso_triggers_become_triggers() {
    let yaml = "matches:
  - triggers: [':sig', ':sign']
    label: Signature
    replace: Regards
  - trigger: ':addr'
    replace: 1 High Street
  - trigger: ':with space'
    label: Odd one
    replace: text
";
    let (s, report) = espanso_in(&[("match/a.yml", yaml)], &ImportOptions::default());
    assert_eq!(
        contents(&s)[0].2,
        [
            et("Signature", ":sig", ItemKind::Text, "Regards"),
            et("1 High Street", ":addr", ItemKind::Text, "1 High Street"),
            // Not a valid trigger: kept in the title, with a note.
            e("Odd one (:with space)", ItemKind::Text, "text"),
        ]
    );
    let all = notes(&report).join("\n");
    assert!(all.contains("`:sign` was not kept"), "{all}");
    assert!(all.contains("`:with space` was not kept"), "{all}");
}

#[test]
fn a_clashing_trigger_is_noted() {
    let json = r#"[
      {"name": "First", "keyword": ";x", "snippet": "one"},
      {"name": "Second", "keyword": ";x", "snippet": "two"},
      {"name": "Third", "keyword": ";X", "snippet": "three"}
    ]"#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("export.json");
    fs::write(&path, json).unwrap();
    let mut s = store();
    let report =
        snipdeck_portable::import_beeftext(&mut s, &path, at(9), &ImportOptions::default())
            .unwrap();
    assert_eq!(
        contents(&s)[0].2,
        [
            et("First", ";x", ItemKind::Text, "one"),
            et("Second", "", ItemKind::Text, "two"),
            et("Third", ";X", ItemKind::Text, "three"),
        ],
        "the first keeps it; case counts"
    );
    let all = notes(&report).join("\n");
    assert!(
        all.contains("`Second`") && all.contains("`;x` is already used"),
        "{all}"
    );
    assert_eq!(report.items_added, 3);

    // A second import meets the library's own trigger.
    let again =
        snipdeck_portable::import_beeftext(&mut s, &path, at(10), &ImportOptions::default())
            .unwrap();
    assert!(
        notes(&again).iter().any(|n| n.contains("`First`")),
        "{:?}",
        again.warnings
    );
}

#[test]
fn espanso_word_in_any_capitals_waits_for_a_separator() {
    let yaml = "matches:
  - trigger: ':a'
    word: True
    label: A
    replace: one
  - trigger: ':b'
    right_word: TRUE
    label: B
    replace: two
";
    let (s, _) = espanso_in(&[("match/a.yml", yaml)], &ImportOptions::default());
    for title in ["A", "B"] {
        let options = trigger_named(&s, title).unwrap().options();
        assert_eq!(options.end, TriggerEnd::Delimiter, "{title}");
    }
    assert_eq!(
        contents(&s)[0].2,
        [
            et("A", ":a", ItemKind::Text, "one"),
            et("B", ":b", ItemKind::Text, "two"),
        ]
    );
}

#[test]
fn espanso_padded_triggers_are_not_typed_triggers() {
    let yaml = "matches:
  - trigger: ':w'
    word: true
    label: Wordy
    replace: one
  - trigger: ' :pad'
    label: Padded
    replace: two
  - trigger: ':lw'
    left_word: true
    label: Left
    replace: three
";
    let (s, report) = espanso_in(&[("match/a.yml", yaml)], &ImportOptions::default());
    assert_eq!(
        contents(&s)[0].2,
        [
            // `word` is a trigger that waits for a separator.
            et("Wordy", ":w", ItemKind::Text, "one"),
            e("Padded (:pad)", ItemKind::Text, "two"),
            // left_word fires on the last character after a boundary, as Snipdeck does.
            et("Left", ":lw", ItemKind::Text, "three"),
        ]
    );
    let all = notes(&report).join("\n");
    assert!(all.contains("`:pad` was not kept"), "{all}");
}

#[test]
fn overlapping_triggers_are_noted() {
    let json = r#"[
      {"name": "Long", "keyword": ";addr2", "snippet": "one"},
      {"name": "Short", "keyword": ";addr", "snippet": "two"}
    ]"#;
    let (_, report) = beeftext(json.as_bytes(), &ImportOptions::default());
    let all = notes(&report).join("\n");
    assert!(
        all.contains("`Short`")
            && all.contains("`;addr2`")
            && all.contains("shorter one fires first"),
        "{all}"
    );
}

// ---------------------------------------------------------------- audit round 6

/// The trigger of the item titled `title`, with its options.
fn trigger_named(store: &Store, title: &str) -> Option<Trigger> {
    for board in store.boards().unwrap() {
        for list in store.lists(board.id).unwrap() {
            for item in store.items(list.id).unwrap() {
                if item.title == title {
                    return store.trigger_of(item.id).unwrap();
                }
            }
        }
    }
    panic!("no item {title}")
}

/// Row 35: an offset is carried, or the date is left as written with a note; never today's.
#[test]
fn espanso_date_offsets_are_carried_or_left_as_written() {
    let date = |label: &str, extra: &str| {
        format!(
            "  - trigger: ':{label}'\n    label: {label}\n    replace: '{{{{d}}}}'\n    vars:\n      \
             - name: d\n        type: date\n        params:\n          format: '%d/%m/%Y'\n{extra}"
        )
    };
    let yaml = [
        "matches:\n".to_owned(),
        date("tomorrow", "          offset: 86400\n"),
        date("lastweek", "          offset: -604800\n"),
        date("soon", "          offset: 7200\n"),
        date("minutes", "          offset: 90\n          \n"),
        date("minutes90", "          offset: -5400\n"),
        date("zero", "          offset: 0\n"),
        date("zoned", "          tz: 'Asia/Tokyo'\n"),
        date("spoken", "          locale: 'ja-JP'\n"),
    ]
    .concat();
    let (s, report) = espanso_in(&[("match/a.yml", &yaml)], &ImportOptions::default());
    let text = |label: &str| {
        contents(&s)[0]
            .2
            .iter()
            .find(|e| e.0 == label)
            .unwrap()
            .3
            .clone()
    };
    assert_eq!(text("tomorrow"), "{datetime+1d:%d/%m/%Y}");
    assert_eq!(text("lastweek"), "{datetime-7d:%d/%m/%Y}");
    assert_eq!(text("soon"), "{datetime+2h:%d/%m/%Y}");
    assert_eq!(text("minutes90"), "{datetime-90min:%d/%m/%Y}");
    assert_eq!(text("zero"), "{datetime:%d/%m/%Y}");
    // Not a whole number of minutes, or another time zone: a wrong date is worse than none.
    assert_eq!(text("minutes"), "{{d}}");
    assert_eq!(text("zoned"), "{{d}}");
    assert_eq!(text("spoken"), "{datetime:%d/%m/%Y}");
    let all = notes(&report).join("\n");
    assert_eq!(all.matches("offset or time zone").count(), 2, "{all}");
    assert!(all.contains("match 4:"), "{all}");
    assert!(all.contains("match 7:"), "{all}");
    assert!(all.contains("ja-JP"), "{all}");
}

/// Row 45: `word` and `right_word` wait for a separator, `propagate_case` adapts, and a match
/// limited to some apps says so.
#[test]
fn espanso_options_snipdeck_has_are_kept_and_the_rest_named() {
    let yaml = "matches:
  - trigger: ':w'
    word: true
    label: Word
    replace: one
  - trigger: ':r'
    right_word: true
    label: Right
    replace: two
  - trigger: ':c'
    propagate_case: true
    label: Case
    replace: three
  - trigger: ':app'
    filter_exec: 'slack.exe'
    label: App
    replace: four
";
    let (s, report) = espanso_in(&[("match/a.yml", yaml)], &ImportOptions::default());
    let options = |title: &str| trigger_named(&s, title).unwrap().options();
    assert_eq!(options("Word").end, TriggerEnd::Delimiter);
    assert_eq!(options("Right").end, TriggerEnd::Delimiter);
    assert_eq!(options("Case").case, CaseMode::Adapt);
    assert_eq!(options("Case").end, TriggerEnd::Immediate);
    assert_eq!(options("App"), TriggerOptions::default());
    let all = notes(&report).join("\n");
    assert!(all.contains("slack.exe"), "{all}");
    assert_eq!(notes(&report).len(), 1, "{all}");
}

/// Row 23: a combo or group switched off in Beeftext gets no live trigger.
#[test]
fn beeftext_switched_off_combos_come_in_without_a_trigger() {
    let json = br#"{
      "groups": [
        {"uuid": "on", "name": "On", "enabled": true},
        {"uuid": "off", "name": "Off", "enabled": false}
      ],
      "combos": [
        {"name": "Live", "keyword": ";live", "snippet": "a", "group": "on", "enabled": true},
        {"name": "Old", "keyword": ";old", "snippet": "b", "group": "on", "enabled": false},
        {"name": "Grouped", "keyword": ";grp", "snippet": "c", "group": "off", "enabled": true}
      ]
    }"#;
    let (s, report) = beeftext(json, &ImportOptions::default());
    assert_eq!(report.items_added, 3);
    assert!(trigger_named(&s, "Live").is_some());
    assert!(trigger_named(&s, "Old (;old)").is_none());
    assert!(trigger_named(&s, "Grouped (;grp)").is_none());
    let all = notes(&report).join("\n");
    assert!(all.contains("Old") && all.contains("switched off"), "{all}");
    assert!(all.contains("Grouped"), "{all}");
}

/// Row 83: a one-character trigger the editor accepts survives an import.
#[test]
fn a_one_character_trigger_that_cannot_fire_in_words_is_kept() {
    let json = br#"[
      {"name": "Semi", "keyword": ";", "snippet": "a"},
      {"name": "Letter", "keyword": "q", "snippet": "b"}
    ]"#;
    let (s, report) = beeftext(json, &ImportOptions::default());
    assert_eq!(trigger_named(&s, "Semi").unwrap().as_str(), ";");
    assert!(trigger_named(&s, "Letter").is_none());
    assert_eq!(notes(&report).len(), 1, "{:?}", report.warnings);
}

/// Beeftext's own choices per combo: case-insensitive is kept, loose matching is named.
#[test]
fn beeftext_case_is_kept_and_loose_matching_named() {
    let (s, r) = beeftext(
        br#"[
          {"name": "Any", "keyword": ";any", "snippet": "x", "caseSensitivity": 2},
          {"name": "Same", "keyword": ";same", "snippet": "y", "caseSensitivity": 1,
           "matchingMode": 1},
          {"name": "Loose", "keyword": ";loose", "snippet": "z", "matchingMode": 2}
        ]"#,
        &ImportOptions::default(),
    );
    let case = |title: &str| trigger_named(&s, title).unwrap().options().case;
    assert_eq!(case("Any"), CaseMode::Ignore);
    assert_eq!(case("Same"), CaseMode::Exact);
    let all = notes(&r);
    assert_eq!(all.len(), 1, "{all:?}");
    assert!(
        all[0].contains("Loose") && all[0].contains("loose matching"),
        "{all:?}"
    );
}

/// One note for one thing: a date used twice, and a switched-off combo with nothing in it.
#[test]
fn a_note_is_not_repeated_and_a_dropped_style_is_named() {
    let (_, r) = espanso_in(
        &[(
            "base.yml",
            "matches:\n  - trigger: \":d\"\n    replace: \"{{d}} and {{d}}\"\n    propagate_case: true\n    uppercase_style: capitalize_words\n    vars:\n      - name: d\n        type: date\n        params:\n          format: \"%d\"\n          locale: ja-JP\n",
        )],
        &ImportOptions::default(),
    );
    let all = notes(&r);
    assert_eq!(
        all.iter().filter(|n| n.contains("ja-JP")).count(),
        1,
        "{all:?}"
    );
    assert!(
        all.iter().any(|n| n.contains("capitalize words")),
        "{all:?}"
    );

    let (_, r) = beeftext(
        br#"[{"name": "Gone", "keyword": ";g", "snippet": " ", "enabled": false}]"#,
        &ImportOptions::default(),
    );
    assert_eq!(notes(&r), Vec::<String>::new());
    assert_eq!(r.items_skipped, 1);
}
