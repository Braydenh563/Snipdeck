//! The palette list's controller half: using a swatch, the palette menu (Copy all as …,
//! Export …), the files it saves, and the RGB/HSL words under each colour row.

use std::path::PathBuf;

use snipdeck_colour::{PaletteCopy, PaletteFile, Rgba8, palette_text};
use snipdeck_platform::file_dialog::{FakeFilePicker, SaveKind};

use super::*;
use crate::controller::{ChooseLabel, colour_ctl::SaveTarget, symbol_ctl::SaveOutcome};

const BLUE: Rgba8 = Rgba8::rgb(58, 123, 213);
const GREEN: Rgba8 = Rgba8::rgb(0, 255, 0);

/// A world showing a two-colour palette list ("Palette 1": BLUE then GREEN).
fn palette_world() -> World {
    let mut w = world();
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewPalette));
    let list = w.ctl.colour_save_targets().last().expect("palette").id;
    assert!(w.ctl.save_colour(GREEN, SaveTarget::List(list)));
    let index = w
        .ctl
        .view()
        .tabs
        .iter()
        .position(|t| t.palette)
        .expect("the palette's tab");
    w.ctl.select_tab(index);
    assert_eq!(
        w.ctl.view().palette.len(),
        2,
        "both colours are in the strip"
    );
    w
}

fn last_written(w: &World) -> String {
    match &w
        .ctl
        .services()
        .clipboard
        .written
        .last()
        .expect("a write")
        .data()[0]
    {
        Data::Text(t) => t.clone(),
        other => panic!("not text: {other:?}"),
    }
}

fn with_picker(w: &mut World, answer: Option<PathBuf>) -> FakeFilePicker {
    let picker = FakeFilePicker::default();
    picker.push_save(Ok(answer));
    w.ctl.set_file_picker(Box::new(picker.clone()));
    picker
}

#[test]
fn a_swatch_shows_its_title_and_hex_and_the_row_shows_rgb_and_hsl() {
    let w = palette_world();
    let view = w.ctl.view();
    assert_eq!(view.palette[0].colour, [58, 123, 213, 255]);
    assert!(
        view.palette[0].tip.contains("#3a7bd5"),
        "{}",
        view.palette[0].tip
    );
    let subtitle = view.rows[0]
        .subtitle
        .as_deref()
        .expect("words under the row");
    assert!(subtitle.starts_with("rgb(58, 123, 213)"), "{subtitle}");
    assert!(subtitle.contains("hsl("), "{subtitle}");
}

#[test]
fn rows_of_a_plain_list_have_no_subtitle() {
    let w = world();
    assert!(w.ctl.view().rows.iter().all(|r| r.subtitle.is_none()));
}

#[test]
fn shift_clicking_a_swatch_copies_its_colour() {
    let mut w = palette_world();
    w.ctl.use_palette_swatch(1, true);
    assert_eq!(last_written(&w), "#00ff00");
}

#[test]
fn clicking_a_swatch_pastes_its_colour_into_the_target() {
    let mut w = palette_world();
    w.ctl.use_palette_swatch(0, false);
    assert_eq!(last_written(&w), "#3a7bd5");
    assert_eq!(
        w.ctl.services().keyboard.sent.len(),
        1,
        "the colour went into the Target as a paste"
    );
}

#[test]
fn a_swatch_past_the_end_does_nothing() {
    let mut w = palette_world();
    let before = w.ctl.services().clipboard.written.len();
    assert_eq!(w.ctl.use_palette_swatch(9, false), Vec::new());
    assert_eq!(w.ctl.services().clipboard.written.len(), before);
}

#[test]
fn copy_all_writes_the_palette_in_each_format() {
    for how in PaletteCopy::ALL {
        let mut w = palette_world();
        let before = w.ctl.services().clipboard.written.len();
        assert!(w.ctl.copy_palette(how));
        assert_eq!(w.ctl.services().clipboard.written.len(), before + 1);
        assert_eq!(
            last_written(&w),
            palette_text(&w.ctl.palette_colours(), how),
            "{how:?}"
        );
        assert_eq!(
            w.ctl.view().toast.expect("toast").message,
            ToastMessage::PaletteCopied {
                count: w.ctl.palette_colours().len(),
                how
            }
        );
    }
}

#[test]
fn copy_all_as_hex_lists_both_colours() {
    let mut w = palette_world();
    assert!(w.ctl.copy_palette(PaletteCopy::Hex));
    let text = last_written(&w);
    assert!(
        text.contains("#3a7bd5") && text.contains("#00ff00"),
        "{text}"
    );
}

#[test]
fn copy_all_on_a_plain_list_does_nothing() {
    let mut w = world();
    assert!(!w.ctl.copy_palette(PaletteCopy::Hex));
    assert_eq!(w.ctl.services().clipboard.written.len(), 0);
}

#[test]
fn a_right_click_on_the_strip_opens_the_palette_menu_with_every_row() {
    let mut w = palette_world();
    w.ctl.open_palette_menu();
    let menu = w.ctl.view().choose_menu.expect("the palette menu");
    let copies = menu
        .entries
        .iter()
        .filter(|e| matches!(e.label, ChooseLabel::PaletteCopy(_)))
        .count();
    let files = menu
        .entries
        .iter()
        .filter(|e| matches!(e.label, ChooseLabel::PaletteFile(_)))
        .count();
    assert_eq!(
        (copies, files),
        (PaletteCopy::ALL.len(), PaletteFile::ALL.len())
    );
    assert_eq!(menu.entries.len(), 11);
    assert!(matches!(menu.entries[9].label, ChooseLabel::PaletteGrid));
    assert!(matches!(menu.entries[10].label, ChooseLabel::PaletteShades));
}

#[test]
fn the_palette_menu_does_not_open_on_a_plain_list() {
    let mut w = world();
    w.ctl.open_palette_menu();
    assert!(w.ctl.view().choose_menu.is_none());
}

#[test]
fn choosing_a_copy_row_copies_and_closes_the_menu() {
    let mut w = palette_world();
    w.ctl.open_palette_menu();
    let effects = w.ctl.choose_item_menu(1);
    assert_eq!(effects, Vec::new());
    assert_eq!(
        last_written(&w),
        palette_text(&w.ctl.palette_colours(), PaletteCopy::ALL[1])
    );
    assert!(w.ctl.view().choose_menu.is_none());
}

#[test]
fn choosing_an_export_row_asks_the_host_to_save_that_file() {
    let mut w = palette_world();
    for (n, file) in PaletteFile::ALL.into_iter().enumerate() {
        w.ctl.open_palette_menu();
        let effects = w.ctl.choose_item_menu(PaletteCopy::ALL.len() + n);
        assert!(
            matches!(effects.as_slice(), [Effect::SavePalette(f)] if *f == file),
            "{file:?}: {effects:?}"
        );
    }
}

#[test]
fn a_colour_rows_item_menu_has_a_palette_row_that_opens_the_same_menu() {
    use crate::controller::ItemMenuEntry;
    let mut w = palette_world();
    w.ctl.open_item_menu(0, false);
    let entries = w.ctl.view().item_menu.expect("item menu");
    let at = entries
        .iter()
        .position(|e| *e == ItemMenuEntry::Palette)
        .expect("a Palette row");
    w.ctl.choose_item_menu(at);
    let menu = w.ctl.view().choose_menu.expect("the palette menu opens");
    assert_eq!(menu.entries.len(), 11);
}

#[test]
fn a_plain_lists_item_menu_has_no_palette_row() {
    use crate::controller::ItemMenuEntry;
    let mut w = world();
    w.ctl.open_item_menu(0, false);
    let entries = w.ctl.view().item_menu.expect("item menu");
    assert!(!entries.contains(&ItemMenuEntry::Palette));
}

/// The host's three steps for a palette file: prepare, ask with the controller released, finish.
fn save(w: &mut World, file: PaletteFile) -> SaveOutcome {
    let prepared = match w.ctl.prepare_palette_save(file) {
        Ok(prepared) => prepared,
        Err(outcome) => return outcome,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    prepared.ask(
        Some(7),
        Box::new(move |answer| {
            let _ = tx.send(answer);
        }),
    );
    let answer = rx.recv().expect("the fake answers at once");
    w.ctl.finish_icon_save(&prepared, answer)
}

#[test]
fn export_writes_each_file_the_picker_returns_and_suggests_the_list_name() {
    let dir = tempfile::tempdir().expect("dir");
    for (file, kind, name) in [
        (PaletteFile::Png, SaveKind::Png, "p.png"),
        (PaletteFile::Gpl, SaveKind::Gpl, "p.gpl"),
        (PaletteFile::Txt, SaveKind::Txt, "p.txt"),
    ] {
        let mut w = palette_world();
        let target = dir.path().join(name);
        let picker = with_picker(&mut w, Some(target.clone()));
        let list_name = w
            .ctl
            .view()
            .tabs
            .iter()
            .find(|t| t.palette)
            .expect("tab")
            .name
            .clone();
        assert_eq!(save(&mut w, file), SaveOutcome::Saved(target.clone()));
        let bytes = std::fs::read(&target).expect("file");
        match file {
            PaletteFile::Png => assert_eq!(&bytes[1..4], b"PNG"),
            PaletteFile::Gpl => {
                let text = String::from_utf8(bytes).expect("utf8");
                assert!(text.starts_with("GIMP Palette"), "{text}");
                assert!(text.contains("58 123 213"), "{text}");
            }
            PaletteFile::Txt => {
                let text = String::from_utf8(bytes).expect("utf8");
                assert!(text.contains("#3a7bd5"), "{text}");
            }
        }
        assert_eq!(picker.asked_save(), [(kind, list_name, Some(7))]);
    }
}

#[test]
fn cancelling_the_save_dialog_writes_nothing() {
    let mut w = palette_world();
    with_picker(&mut w, None);
    assert_eq!(save(&mut w, PaletteFile::Gpl), SaveOutcome::Cancelled);
}

#[test]
fn export_without_a_file_dialog_is_unavailable() {
    let mut w = palette_world();
    assert_eq!(save(&mut w, PaletteFile::Png), SaveOutcome::Unavailable);
}

#[test]
fn export_of_an_empty_palette_fails_with_a_toast() {
    let mut w = world();
    with_picker(&mut w, None);
    assert_eq!(save(&mut w, PaletteFile::Gpl), SaveOutcome::Failed);
    assert!(w.ctl.view().toast.is_some());
}

#[test]
fn a_search_hit_from_another_list_has_no_palette_words_or_palette_row() {
    use crate::controller::ItemMenuEntry;
    let mut w = palette_world();
    // "first" is the text of an item in the Replies list, which is not the shown palette.
    w.ctl.set_query("One");
    let view = w.ctl.view();
    assert!(
        !view.rows.is_empty(),
        "the search finds the item of another list"
    );
    assert!(view.rows.iter().all(|r| r.subtitle.is_none()));
    w.ctl.open_item_menu(0, false);
    let entries = w.ctl.view().item_menu.expect("item menu");
    assert!(!entries.contains(&ItemMenuEntry::Palette));
}

#[test]
fn the_contrast_grid_opens_in_the_viewer_with_each_colour_on_each_other() {
    let mut w = palette_world();
    w.ctl.open_palette_menu();
    assert_eq!(w.ctl.choose_item_menu(9), Vec::new());
    assert!(w.ctl.view().choose_menu.is_none(), "the menu closed");
    let viewer = w.ctl.view().viewer.expect("the viewer is open");
    assert_eq!(viewer.title, "New palette 1");
    let grid = viewer.grid.expect("the grid");
    assert_eq!(grid.colours, [BLUE, GREEN]);
    assert_eq!(grid.total, 2);
    assert_eq!(grid.ratios.len(), 4);
    assert_eq!(grid.ratio(0, 1), grid.ratio(1, 0));
}

#[test]
fn the_contrast_grid_closes_with_the_viewer_and_with_the_panel() {
    let mut w = palette_world();
    w.ctl.open_palette_grid();
    assert!(w.ctl.view().viewer.is_some());
    w.ctl.close_panel_viewer();
    assert!(w.ctl.view().viewer.is_none());
    w.ctl.open_palette_grid();
    w.ctl.hide();
    w.ctl.show();
    assert!(w.ctl.view().viewer.is_none());
}

#[test]
fn a_plain_list_has_no_contrast_grid() {
    let mut w = world();
    w.ctl.open_palette_grid();
    assert!(w.ctl.view().viewer.is_none());
}

#[test]
fn shades_of_a_colour_lists_the_colours_and_opens_the_one_chosen_in_the_colours_tab() {
    let mut w = palette_world();
    w.ctl.open_palette_menu();
    assert_eq!(w.ctl.choose_item_menu(10), Vec::new());
    let menu = w.ctl.view().choose_menu.expect("the colour list");
    let tips: Vec<&str> = menu
        .entries
        .iter()
        .map(|e| match &e.label {
            ChooseLabel::PaletteColour(t) => t.as_str(),
            other => panic!("not a colour row: {other:?}"),
        })
        .collect();
    assert_eq!(tips.len(), 2);
    assert!(tips[1].contains("#00ff00"), "{tips:?}");
    let effects = w.ctl.choose_item_menu(1);
    assert_eq!(effects, [Effect::ShowPanel, Effect::ShowColours]);
    assert_eq!(w.ctl.colour_view().current, GREEN);
    assert_eq!(
        w.ctl.settings().colour_scheme,
        snipdeck_colour::Scheme::TintsShades
    );
    assert!(w.ctl.view().choose_menu.is_none());
}

#[test]
fn escape_closes_the_shades_list() {
    let mut w = palette_world();
    w.ctl.open_palette_menu();
    w.ctl.choose_item_menu(10);
    w.ctl.close_item_menu();
    assert!(w.ctl.view().choose_menu.is_none());
}

#[test]
fn back_from_the_shades_list_returns_to_the_palette_menu() {
    let mut w = palette_world();
    w.ctl.open_palette_menu();
    w.ctl.choose_item_menu(10);
    assert!(matches!(
        w.ctl.view().choose_menu.expect("shades").entries[0].label,
        ChooseLabel::PaletteColour(_)
    ));
    w.ctl.back_item_menu();
    let menu = w.ctl.view().choose_menu.expect("the palette menu");
    assert!(matches!(menu.entries[10].label, ChooseLabel::PaletteShades));
    w.ctl.back_item_menu();
    assert!(w.ctl.view().choose_menu.is_none());
}

#[test]
fn a_tuck_or_a_lock_drops_the_contrast_grid() {
    let mut w = palette_world();
    w.ctl.open_palette_grid();
    assert!(w.ctl.panel_grid);
    let _ = w.ctl.dock_tuck();
    assert!(!w.ctl.panel_grid);
    w.ctl.open_palette_grid();
    w.ctl.lock.set = true;
    w.ctl.lock_now();
    assert!(!w.ctl.panel_grid);
}

#[test]
fn a_palette_list_is_told_from_a_plain_list_by_its_colours_in_the_sidebar_and_the_manager() {
    let mut w = palette_world();
    // Plain lists carry no colours and are not palettes; the palette carries its colours in order.
    let lists = w.ctl.main_screen().lists;
    let palettes: Vec<_> = lists.iter().filter(|l| l.palette).collect();
    assert_eq!(palettes.len(), 1, "one palette");
    assert_eq!(
        palettes[0].swatches,
        vec![[58, 123, 213, 255], [0, 255, 0, 255]]
    );
    assert!(
        lists
            .iter()
            .filter(|l| !l.palette)
            .all(|l| l.swatches.is_empty())
    );
    // The Manage lists window gets the same facts.
    w.ctl.main_manage_lists_open();
    let rows = w.ctl.main_screen().list_rows.expect("the manager's rows");
    assert_eq!(rows.iter().filter(|r| r.palette).count(), 1);
    assert!(
        rows.iter()
            .filter(|r| r.palette)
            .all(|r| r.swatches.len() == 2)
    );
}

#[test]
fn a_palette_row_keeps_at_most_six_colours() {
    let mut w = world();
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewPalette));
    let list = w.ctl.colour_save_targets().last().expect("palette").id;
    for n in 0..8u8 {
        assert!(
            w.ctl
                .save_colour(Rgba8::rgb(n * 10, 0, 0), SaveTarget::List(list))
        );
    }
    let screen = w.ctl.main_screen();
    let palette = screen.lists.iter().find(|l| l.palette).expect("palette");
    assert_eq!(palette.swatches.len(), crate::main_window::LIST_SWATCHES);
}

#[test]
fn the_list_menu_of_the_shown_palette_opens_the_palette_menu_from_the_keyboard() {
    let mut w = palette_world();
    let index = w
        .ctl
        .view()
        .tabs
        .iter()
        .position(|t| t.active)
        .expect("tab");
    // Menu key or Shift+F10 on the tab opens the list menu, whose last row is the palette's.
    w.ctl.open_list_menu(index);
    assert!(w.ctl.view().list_menu_palette);
    assert!(w.ctl.view().choose_menu.is_none());
    let last = crate::controller::panel::LIST_MENU.len() - 1;
    let _ = w.ctl.choose_list_menu(last);
    let menu = w.ctl.view().choose_menu.expect("the palette menu");
    assert_eq!(menu.entries.len(), 11, "the same menu as the right click");
}

#[test]
fn the_list_menu_of_a_plain_list_has_no_palette_row() {
    let mut w = world();
    w.ctl.open_list_menu(0);
    assert!(!w.ctl.view().list_menu_palette);
    // The row is inert there: choosing it opens nothing.
    let last = crate::controller::panel::LIST_MENU.len() - 1;
    let _ = w.ctl.choose_list_menu(last);
    assert!(w.ctl.view().choose_menu.is_none());
}

#[test]
fn saving_to_a_new_palette_offers_to_rename_it_and_other_saves_do_not() {
    let mut w = world();
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewList));
    assert_eq!(
        w.ctl.take_palette_rename_offer(),
        None,
        "a new plain list is not offered"
    );
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewPalette));
    let made = w
        .ctl
        .colour_save_targets()
        .last()
        .expect("the palette")
        .clone();
    assert_eq!(
        w.ctl.take_palette_rename_offer(),
        Some((made.id, made.name.clone())),
        "the new palette is offered, under its default name"
    );
    assert_eq!(
        w.ctl.take_palette_rename_offer(),
        None,
        "the offer is made once"
    );
    assert!(w.ctl.save_colour(GREEN, SaveTarget::List(made.id)));
    assert_eq!(
        w.ctl.take_palette_rename_offer(),
        None,
        "saving into it again offers nothing"
    );
}

#[test]
fn renaming_the_new_palette_keeps_the_default_when_the_name_is_blank_or_unchanged() {
    let mut w = world();
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewPalette));
    let (id, default) = w.ctl.take_palette_rename_offer().expect("offered");
    let name_of = |w: &World| {
        w.ctl
            .store()
            .list(id)
            .expect("list")
            .name
            .as_str()
            .to_owned()
    };
    assert!(!w.ctl.rename_palette(id, "   "), "blank keeps the default");
    assert!(
        !w.ctl.rename_palette(id, &default),
        "unchanged keeps the default"
    );
    assert_eq!(name_of(&w), default);
    assert!(
        w.ctl.rename_palette(id, "  Brand blues "),
        "a name is trimmed and kept"
    );
    assert_eq!(name_of(&w), "Brand blues");
    let tabs: Vec<String> = w.ctl.view().tabs.iter().map(|t| t.name.clone()).collect();
    assert!(
        tabs.iter().any(|t| t == "Brand blues"),
        "the tab shows it: {tabs:?}"
    );
}
