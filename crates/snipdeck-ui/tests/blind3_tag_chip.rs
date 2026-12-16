//! Blind test 3, M1: a tag was saved but never shown on the card. A row with tags draws them in a quiet chip.

#![allow(clippy::expect_used, reason = "test frame")]

use i_slint_backend_testing::ElementQuery;
use slint::{ModelRc, VecModel};
use snipdeck_ui::{MainSection, MainWindow, testing::Harness};

#[path = "support/main_fixture.rs"]
mod fixture;

/// The width of the one drawn tag chip (a card without tags draws none).
fn chip_width(h: &Harness<MainWindow>) -> Option<f32> {
    ElementQuery::from_root(&h.component)
        .match_id("ItemCard::tag-chip")
        .find_all()
        .into_iter()
        .map(|e| e.size().width)
        .filter(|w| *w > 0.0)
        .reduce(|a, b| {
            if (a - b).abs() < f32::EPSILON {
                a
            } else {
                -1.0
            }
        })
}

#[test]
fn a_rows_tags_are_drawn_on_the_card() {
    let h = Harness::new(MainWindow::new, 1300, 640);
    let _ = fixture::populate(&h.component);
    let mut rows = fixture::sample_rows();
    rows[0].tags = "billing, sql".into();
    h.component.set_rows(ModelRc::new(VecModel::from(rows)));
    h.component.set_section(MainSection::List);
    h.component.set_section_index(1);
    let _ = h.render_settled();
    let width = chip_width(&h).expect("the tags are drawn in a chip");
    assert!(
        width > 20.0,
        "chip width {width}: one chip, wide enough for its text"
    );
}
