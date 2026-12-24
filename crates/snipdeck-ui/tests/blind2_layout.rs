//! Blind user test 2 (`.claude/audit/blind2.md`): layout checks measured from the element tree.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers: a failure here is a failed test"
)]

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, Global as _, ModelRc, VecModel};
use snipdeck_ui::{
    BackupRow, MainWindow, SettingsFilter, SettingsPage, SystemLook, testing::Harness,
};

#[path = "support/editor_fixture.rs"]
mod fixture;
#[path = "support/main_fixture.rs"]
mod main_fixture;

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
    // Tall enough that the whole page is on screen: the testing backend only lists what is visible.
    let h = Harness::new(SettingsPage::new, 640, 12000);
    fixture::settings(&h.component);
    // The host's "contains"; Slint has none.
    SettingsFilter::get(&h.component)
        .on_matches(|text, query| text.to_lowercase().contains(&query.to_lowercase()));
    let rows = [
        ("2026-11-30 14:05", 4),
        ("2026-11-30", 1),
        ("2026-11-29", 1),
    ];
    h.component.set_backups(ModelRc::new(VecModel::from(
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
        h.component.window().request_redraw();
        let _ = h.render_settled();
        let mut all = Vec::new();
        for (n, (date, _)) in rows.into_iter().enumerate() {
            // The newest row's Delete button says so.
            let delete = if n == 0 {
                format!("Delete the newest backup, {date}")
            } else {
                format!("Delete the backup of {date}")
            };
            for label in [format!("Restore the backup of {date}"), delete] {
                let found = boxes(&h.component, &label);
                assert_eq!(
                    found.len(),
                    1,
                    "{label} at {scale}: {found:?}; buttons: {:?}",
                    i_slint_backend_testing::ElementQuery::from_root(&h.component)
                        .match_descendants()
                        .match_accessible_role(AccessibleRole::Button)
                        .find_all()
                        .iter()
                        .filter_map(i_slint_backend_testing::ElementHandle::accessible_label)
                        .filter(|l| l.contains("ackup"))
                        .collect::<Vec<_>>()
                );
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

/// L6: a long board name ran 32 px under "Collapse sidebar". The name elides before the button, at any text size.
#[test]
fn a_long_board_name_stops_before_the_sidebar_button() {
    for scale in [1.0_f32, 1.5, 2.25] {
        // Wide enough that the sidebar is not a rail at any of these sizes (720 px per text scale).
        let h = Harness::new(MainWindow::new, 1700, 640);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        let _ = main_fixture::populate(&h.component);
        let name = "Client correspondence and the quarterly archive";
        h.component.set_board_name(name.into());
        h.advance(Duration::from_millis(50));
        h.component.window().request_redraw();
        let _ = h.render_settled();
        let board = boxes(&h.component, &format!("Board: {name}"));
        let fold = boxes(&h.component, "Collapse sidebar (Ctrl+B)");
        assert_eq!(
            (board.len(), fold.len()),
            (1, 1),
            "{scale}: {board:?} {fold:?}"
        );
        assert!(
            !overlap(board[0], fold[0]),
            "at text size {scale}: board {:?} overlaps the fold button {:?}",
            board[0],
            fold[0]
        );
    }
}
