//! Blind user test 2 (`.claude/audit/blind2.md`): layout checks measured from the element tree.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers: a failure here is a failed test"
)]

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, ModelRc, VecModel};
use snipdeck_ui::{BackupRow, SettingsPage, SystemLook, testing::Harness};

#[path = "support/editor_fixture.rs"]
mod fixture;

type Box2 = (f32, f32, f32, f32);

fn boxes(root: &impl ComponentHandle, label: &str) -> Vec<Box2> {
    ElementHandle::find_by_accessible_label(root, label)
        .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .map(|e| {
            let p = e.absolute_position();
            let s = e.size();
            (p.x, p.y, s.width, s.height)
        })
        .collect()
}

fn overlap(a: Box2, b: Box2) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// H12: "Delete" of one backup sat on "Restore" of the next (20 px shared). No two backup buttons may overlap, at
/// any text size.
#[test]
fn backup_rows_buttons_never_overlap() {
    let h = Harness::new(SettingsPage::new, 640, 2400);
    fixture::settings(&h.component);
    let rows = [
        ("2026-11-30 14:05", 4),
        ("2026-11-30", 1),
        ("2026-11-29", 1),
    ];
    h.component
        .set_backups(ModelRc::new(VecModel::from(
            rows.iter()
                .map(|&(date, kind)| BackupRow {
                    date: date.into(),
                    size: "3 KB".into(),
                    kind,
                })
                .collect::<Vec<_>>(),
        )));
    for scale in [1.0_f32, 1.5, 2.25] {
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        h.advance(Duration::from_millis(50));
        let mut all = Vec::new();
        for (date, _) in rows {
            for label in [
                format!("Restore the backup of {date}"),
                format!("Delete the backup of {date}"),
            ] {
                let found = boxes(&h.component, &label);
                assert_eq!(found.len(), 1, "{label} at {scale}: {found:?}");
                all.push((label, found[0]));
            }
        }
        for (i, (la, a)) in all.iter().enumerate() {
            for (lb, b) in &all[i + 1..] {
                assert!(
                    !overlap(*a, *b),
                    "at text size {scale}: {la} {a:?} overlaps {lb} {b:?}"
                );
            }
        }
    }
}
