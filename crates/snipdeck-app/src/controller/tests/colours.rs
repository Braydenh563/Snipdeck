//! The Colours controller: current colour, use (paste or copy), recents, saving to the home
//! list or any list, the CSS variables export, and a colour picked from the screen.

use snipdeck_colour::{Format as Fmt, Rgba8, title_for};

use crate::item_editor::EditorInput;

use super::*;
use crate::controller::colour_ctl::SaveTarget;
use crate::controller::main_ctl::boards::ListContents;

const BLUE: Rgba8 = Rgba8::rgb(58, 123, 213);

fn written(w: &World, n: usize) -> String {
    match &w.ctl.services().clipboard.written[n].data()[0] {
        Data::Text(t) => t.clone(),
        other => panic!("not text: {other:?}"),
    }
}

fn items_of(w: &World, list: snipdeck_core::ListId) -> Vec<(String, String)> {
    w.ctl
        .store()
        .items(list)
        .expect("items")
        .into_iter()
        .map(|i| {
            let text = crate::usecase::item_text(w.ctl.store(), i.id)
                .expect("text")
                .unwrap_or_default();
            (i.title, text)
        })
        .collect()
}

fn colours_list(w: &World) -> Option<snipdeck_core::ListId> {
    let id = w.ctl.settings().colour_save_list.as_deref()?;
    id.parse().ok()
}

/// Adds a snippet through the quick-add box and returns its id.
fn quick(w: &mut World, text: &str) -> ItemId {
    assert!(w.ctl.quick_add(
        text,
        "",
        Some(ItemKind::Text),
        false,
        crate::item_editor::Origin::Panel
    ));
    w.ctl
        .store()
        .all_items()
        .expect("items")
        .into_iter()
        .find(|i| {
            crate::usecase::item_text(w.ctl.store(), i.id)
                .ok()
                .flatten()
                .as_deref()
                == Some(text)
        })
        .expect("the new item")
        .id
}

#[test]
fn the_tab_starts_on_the_saved_colour_and_setting_it_pushes_no_recent() {
    let mut w = world();
    assert_eq!(w.ctl.colour_view().current, Rgba8::rgb(0x28, 0x70, 0xd4));
    w.ctl.set_colour(BLUE);
    assert_eq!(w.ctl.colour_view().current, BLUE);
    assert_eq!(w.ctl.settings().colour_current, "#3a7bd5");
    assert_eq!(w.ctl.colour_view().recents.len(), 0);
}

#[test]
fn a_format_row_pastes_with_a_target_and_remembers_the_colour_at_the_fixed_time() {
    let mut w = world();
    let result = w.ctl.use_colour(BLUE, Fmt::Rgb, UseMode::Paste);
    assert_eq!(result, UseResult::Done(UseOutcome::Pasted));
    assert_eq!(written(&w, 0), "rgb(58, 123, 213)");
    assert_eq!(w.ctl.services().keyboard.sent.len(), 1, "Ctrl+V went out");
    assert_eq!(w.ctl.colour_view().recents, [BLUE]);
    let saved = &w.ctl.settings().colours_recent;
    assert_eq!(saved[0].hex, "#3a7bd5");
    assert_eq!(
        saved[0].used_at,
        at("2026-10-17T10:30:00Z").as_millisecond(),
        "stamped by the injected clock"
    );
}

#[test]
fn shift_or_no_target_copies_without_pressing_keys() {
    let mut w = world();
    assert_eq!(
        w.ctl.use_colour(BLUE, Fmt::Hex, UseMode::Copy),
        UseResult::Done(UseOutcome::Copied)
    );
    assert_eq!(written(&w, 0), "#3a7bd5");
    assert_eq!(w.ctl.services().keyboard.sent.len(), 0);

    let mut w = world_with(None, Settings::default());
    assert_eq!(
        w.ctl.use_colour(BLUE, Fmt::Oklch, UseMode::Paste),
        UseResult::Done(UseOutcome::Copied)
    );
    assert_eq!(written(&w, 0), "oklch(58.62% 0.1533 257.23)");
    assert_eq!(w.ctl.services().keyboard.sent.len(), 0);
}

#[test]
fn the_name_row_copies_the_bare_keyword() {
    let mut w = world();
    w.ctl
        .use_colour(Rgba8::rgb(0x41, 0x69, 0xe1), Fmt::Name, UseMode::Copy);
    assert_eq!(written(&w, 0), "royalblue");
}

#[test]
fn more_formats_copy_the_current_colour_as_code_and_never_press_keys() {
    let mut w = world();
    let c = Rgba8::rgb(0x41, 0x69, 0xe1);
    w.ctl.set_colour(c);
    for (i, f) in snipdeck_colour::ExtraFormat::ALL.iter().enumerate() {
        w.ctl.copy_extra_format(i);
        assert_eq!(written(&w, i), snipdeck_colour::extra_text(c, *f));
    }
    assert_eq!(w.ctl.services().keyboard.sent.len(), 0);
    let n = w.ctl.services().clipboard.written.len();
    w.ctl.copy_extra_format(999);
    assert_eq!(w.ctl.services().clipboard.written.len(), n);
}

#[test]
fn recents_dedupe_newest_first_and_can_be_forgotten() {
    let mut w = world();
    let red = Rgba8::rgb(255, 0, 0);
    w.ctl.use_colour(BLUE, Fmt::Hex, UseMode::Copy);
    w.ctl.use_colour(red, Fmt::Hex, UseMode::Copy);
    w.ctl.use_colour(BLUE, Fmt::Hex, UseMode::Copy);
    assert_eq!(w.ctl.colour_view().recents, [BLUE, red]);
    w.ctl.forget_recent_colour(BLUE);
    assert_eq!(w.ctl.colour_view().recents, [red]);
}

/// Owner playtest 2026-12-20, #17: "no easy way to clear recent colours or saved etc."
#[test]
fn clear_forgets_every_recent_colour_and_its_toast_undo_brings_them_back() {
    let mut w = world();
    let red = Rgba8::rgb(255, 0, 0);
    w.ctl.use_colour(BLUE, Fmt::Hex, UseMode::Copy);
    w.ctl.use_colour(red, Fmt::Hex, UseMode::Copy);
    w.ctl.clear_recent_colours();
    assert_eq!(w.ctl.colour_view().recents, []);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::ColourRecentsCleared
    );
    w.ctl.toast_action();
    assert_eq!(w.ctl.colour_view().recents, [red, BLUE]);
    assert!(w.ctl.view().toast.is_none(), "the toast goes with its Undo");
}

#[test]
fn the_undo_of_a_recents_clear_ends_with_its_toast_and_an_empty_clear_says_nothing() {
    let mut w = world();
    w.ctl.clear_recent_colours();
    assert!(w.ctl.view().toast.is_none(), "nothing to clear");
    w.ctl.use_colour(BLUE, Fmt::Hex, UseMode::Copy);
    w.ctl.clear_recent_colours();
    // Another toast replaces the offer: its button must not bring the colours back.
    w.ctl
        .use_colour(Rgba8::rgb(255, 0, 0), Fmt::Hex, UseMode::Copy);
    w.ctl.toast_action();
    assert_eq!(w.ctl.colour_view().recents, [Rgba8::rgb(255, 0, 0)]);
}

#[test]
fn remove_all_trashes_every_saved_colour_as_one_undo_step() {
    let mut w = world();
    let red = Rgba8::rgb(255, 0, 0);
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    w.ctl.save_colour(red, SaveTarget::Home);
    let list = colours_list(&w).unwrap();
    w.ctl.delete_all_saved_colours();
    assert_eq!(w.ctl.colour_view().saved, []);
    assert_eq!(items_of(&w, list).len(), 0);
    let toast = w.ctl.view().toast.expect("toast");
    assert!(toast.undo, "one Undo for the lot");
    assert_eq!(
        toast.message,
        ToastMessage::SavedColoursTrashed { count: 2 }
    );
    w.ctl.undo();
    assert_eq!(w.ctl.colour_view().saved, [red, BLUE]);
    // Nothing saved: nothing happens.
    w.ctl.delete_all_saved_colours();
    w.ctl.delete_all_saved_colours();
    assert_eq!(w.ctl.colour_view().saved, []);
}

/// The strip shows the newest 24, but Remove all takes every colour: the view counts them all and the toast says how
/// many went (owner decision 2026-12-21).
#[test]
fn remove_all_counts_every_saved_colour_not_only_the_strip() {
    let mut w = world();
    assert_eq!(w.ctl.colour_view().saved_total, 0);
    for red in 0..30u8 {
        assert!(w.ctl.save_colour(Rgba8::rgb(red, 0, 0), SaveTarget::Home));
    }
    let view = w.ctl.colour_view();
    assert_eq!((view.saved.len(), view.saved_total), (24, 30));
    w.ctl.delete_all_saved_colours();
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::SavedColoursTrashed { count: 30 }
    );
    assert_eq!(w.ctl.colour_view().saved_total, 0);
    w.ctl.undo();
    assert_eq!(w.ctl.colour_view().saved_total, 30);
}

/// A list holds what the user put there: Remove all takes the colours and nothing else (review of #17).
#[test]
fn remove_all_leaves_a_snippet_that_is_not_a_colour_in_the_list() {
    let mut w = world();
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    let list = colours_list(&w).unwrap();
    w.ctl.open_saved_colours();
    quick(&mut w, "a plain note");
    assert_eq!(items_of(&w, list).len(), 2, "the note went to the list");
    w.ctl.delete_all_saved_colours();
    let left: Vec<String> = items_of(&w, list).into_iter().map(|(_, t)| t).collect();
    assert_eq!(left, ["a plain note"]);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::SavedColoursTrashed { count: 1 }
    );
    w.ctl.undo();
    assert_eq!(items_of(&w, list).len(), 2);
    assert_eq!(w.ctl.colour_view().saved, [BLUE]);
}

#[test]
fn a_busy_clipboard_toasts_and_remembers_nothing() {
    let mut w = build(Opts {
        clipboard_busy: true,
        ..Opts::default()
    });
    assert_eq!(
        w.ctl.use_colour(BLUE, Fmt::Hex, UseMode::Copy),
        UseResult::Failed
    );
    assert_eq!(w.ctl.colour_view().recents.len(), 0);
}

#[test]
fn the_other_colour_swaps_and_the_choices_are_remembered() {
    let mut w = world();
    w.ctl.set_colour(BLUE);
    w.ctl.set_contrast_with(Rgba8::rgb(0, 0, 0));
    w.ctl.swap_contrast();
    let v = w.ctl.colour_view();
    assert_eq!((v.current, v.other), (Rgba8::rgb(0, 0, 0), BLUE));
    w.ctl.set_colour_format(Fmt::Hsl);
    w.ctl.set_colour_format(Fmt::Name);
    assert_eq!(
        w.ctl.colour_view().format,
        Fmt::Hsl,
        "Name cannot be the default"
    );
    w.ctl.set_colour_scheme(snipdeck_colour::Scheme::Triadic);
    assert_eq!(
        w.ctl.settings().colour_scheme,
        snipdeck_colour::Scheme::Triadic
    );
}

#[test]
fn ctrl_s_makes_the_colours_list_once_at_the_end_and_titles_an_exact_name() {
    let mut w = world();
    let before = w
        .ctl
        .store()
        .lists(w.ctl.store().boards().unwrap()[0].id)
        .unwrap()
        .len();
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let list = colours_list(&w).expect("remembered by id");
    let lists = w
        .ctl
        .store()
        .lists(w.ctl.store().boards().unwrap()[0].id)
        .unwrap();
    assert_eq!(lists.len(), before + 1);
    assert_eq!(lists.last().unwrap().id, list, "at the end of the board");
    assert_eq!(lists.last().unwrap().name.as_str(), "Saved colours");
    assert_eq!(
        items_of(&w, list),
        [("#3a7bd5 ≈ royalblue".to_owned(), "#3a7bd5".to_owned())]
    );

    assert!(
        w.ctl
            .save_colour(Rgba8::rgb(0x41, 0x69, 0xe1), SaveTarget::Home)
    );
    assert_eq!(colours_list(&w), Some(list), "the same list again");
    assert_eq!(
        items_of(&w, list)[1],
        ("royalblue".to_owned(), "#4169e1".to_owned())
    );
    assert_eq!(w.ctl.colour_view().recents[0], Rgba8::rgb(0x41, 0x69, 0xe1));
}

#[test]
fn a_default_format_is_saved_with_the_digits_that_read_back_exactly() {
    let mut w = world();
    w.ctl.set_colour_format(Fmt::Hsl);
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let list = colours_list(&w).unwrap();
    assert_eq!(
        items_of(&w, list)[0].1,
        "hsl(214.8, 64.9%, 53.1%)",
        "the shortest digits that still read back as #3a7bd5"
    );
    // An exact format is kept as chosen.
    w.ctl.set_colour_format(Fmt::Rgb);
    assert!(
        w.ctl
            .save_colour(Rgba8::rgb(0x41, 0x69, 0xe1), SaveTarget::Home)
    );
    assert_eq!(items_of(&w, list)[1].1, "rgb(65, 105, 225)");
}

#[test]
fn a_deleted_home_list_is_made_again_on_the_next_save() {
    let mut w = world();
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    let first = colours_list(&w).unwrap();
    w.ctl.main_delete_list(first, ListContents::Delete);
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let second = colours_list(&w).unwrap();
    assert_ne!(first, second);
    assert_eq!(items_of(&w, second).len(), 1);
}

#[test]
fn save_to_any_list_puts_the_colour_at_the_end_of_that_list() {
    let mut w = world();
    let links = w.links_list;
    assert!(w.ctl.save_colour(BLUE, SaveTarget::List(links)));
    let items = items_of(&w, links);
    assert_eq!(items.last().unwrap().1, "#3a7bd5");
    assert_eq!(colours_list(&w), None, "the home list was not made");
}

#[test]
fn saved_colours_are_the_colour_items_of_the_home_list() {
    let mut w = world();
    let red = Rgba8::rgb(255, 0, 0);
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    w.ctl.save_colour(red, SaveTarget::Home);
    let saved = w.ctl.saved_colours();
    assert_eq!(
        saved.iter().map(|(_, c)| *c).collect::<Vec<_>>(),
        [red, BLUE],
        "newest first"
    );
    assert_eq!(w.ctl.colour_of_item(saved[1].0), Some(BLUE));
    // A plain snippet is not a colour.
    assert_eq!(w.ctl.colour_of_item(w.ids[0]), None);
    assert_eq!(w.ctl.colour_view().saved, [red, BLUE]);
}

#[test]
fn a_snippet_that_is_only_a_colour_literal_is_a_colour_anywhere() {
    let mut w = world();
    let id = quick(&mut w, "  rgb(10, 20, 30) ");
    assert_eq!(w.ctl.colour_of_item(id), Some(Rgba8::rgb(10, 20, 30)));
    let bare = quick(&mut w, "red");
    assert_eq!(
        w.ctl.colour_of_item(bare),
        None,
        "a bare keyword is a word, not a swatch"
    );
}

#[test]
fn open_in_colours_makes_it_current_and_shows_the_tab() {
    let mut w = world();
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    w.ctl.set_colour(Rgba8::rgb(1, 2, 3));
    let id = w.ctl.saved_colours()[0].0;
    let effects = w.ctl.open_item_in_colours(id);
    assert_eq!(effects, [Effect::ShowPanel, Effect::ShowColours]);
    assert_eq!(w.ctl.colour_view().current, BLUE);
    assert_eq!(w.ctl.open_item_in_colours(w.ids[0]).len(), 0);
}

#[test]
fn view_list_leaves_the_tab_and_is_off_until_a_list_exists() {
    let mut w = world();
    assert!(!w.ctl.colour_view().has_saved_list);
    assert_eq!(w.ctl.open_saved_colours().len(), 0);
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    assert!(w.ctl.colour_view().has_saved_list);
    let list = colours_list(&w).unwrap();
    let links = w.ctl.view().tabs.iter().position(|t| t.id == w.links_list);
    w.ctl.select_tab(links.expect("the Links tab"));
    let effects = w.ctl.open_saved_colours();
    assert_eq!(effects, [Effect::ShowPanel, Effect::HideColours]);
    let view = w.ctl.view();
    assert_eq!(view.tabs[view.current_tab].id, list);
}

/// Owner decision 2026-12-21: a library that already has the list "Colours" gets it renamed once to "Saved colours".
#[test]
fn a_home_list_an_older_version_named_colours_is_renamed_once_at_upgrade() {
    let mut w = world();
    // An older version made the home list under "Colours".
    w.ctl.set_colours_list_name("Colours", "");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let old = colours_list(&w).unwrap();
    let name_of = |w: &World| {
        let board = w.ctl.store().boards().unwrap()[0].id;
        w.ctl
            .store()
            .lists(board)
            .unwrap()
            .into_iter()
            .filter(|l| l.id == old)
            .map(|l| l.name.as_str().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(name_of(&w), ["Colours"]);
    w.ctl.update_settings(|s| s.colours_list_renamed = false);
    let toast_before = w.ctl.view().toast;
    // The upgrade: the words arrive, the list is renamed, still the home, no second list.
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert_eq!(name_of(&w), ["Saved colours"]);
    assert!(w.ctl.settings().colours_list_renamed);
    assert_eq!(colours_list(&w), Some(old));
    assert_eq!(w.ctl.colour_view().saved, [BLUE]);
    assert_eq!(w.ctl.view().toast, toast_before, "a migration says nothing");
    // A second open changes nothing (the stamp did not move either).
    let stamp = |w: &World| w.ctl.store().list(old).unwrap().updated_at;
    let before = stamp(&w);
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert_eq!(name_of(&w), ["Saved colours"]);
    assert_eq!(stamp(&w), before);
    // Saving still goes to the same list.
    assert!(w.ctl.save_colour(Rgba8::rgb(255, 0, 0), SaveTarget::Home));
    assert_eq!(colours_list(&w), Some(old));
    assert_eq!(items_of(&w, old).len(), 2);
}

/// Only the exact old default of the home list: a list the user renamed, a list called "Colours" that is not the
/// home, and a name the user gave back to "Colours" after the one rename are all left alone.
#[test]
fn the_one_time_rename_leaves_a_renamed_list_and_a_non_home_colours_list_alone() {
    // The home list was renamed by the user: found by id, not touched.
    let mut w = world();
    w.ctl.set_colours_list_name("Colours", "");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let home = colours_list(&w).unwrap();
    assert!(w.ctl.rename_palette(home, "Brand blues"));
    w.ctl.update_settings(|s| s.colours_list_renamed = false);
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert_eq!(
        w.ctl.store().list(home).unwrap().name.as_str(),
        "Brand blues"
    );
    assert!(w.ctl.settings().colours_list_renamed);

    // A user who gives the home list the old name back after the one rename keeps it.
    assert!(w.ctl.rename_palette(home, "Colours"));
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert_eq!(w.ctl.store().list(home).unwrap().name.as_str(), "Colours");

    // A "Colours" list that is not the home list (the setting points at another list): left alone.
    let mut w = world();
    w.ctl.set_colours_list_name("Colours", "");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let colours = colours_list(&w).unwrap();
    let links = w.links_list.to_string();
    w.ctl.update_settings(|s| {
        s.colour_save_list = Some(links);
        s.colours_list_renamed = false;
    });
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert_eq!(
        w.ctl.store().list(colours).unwrap().name.as_str(),
        "Colours"
    );
}

/// Review of the rename: a list the user made and called "Colours" for notes is not a colours home list, two lists
/// never end up with the same name, a library made in English and opened in another language is still renamed, and a
/// library with no home list yet is checked again next time.
#[test]
fn the_one_time_rename_needs_a_colour_a_free_name_and_a_home_list() {
    let name_of = |w: &World, id| w.ctl.store().list(id).unwrap().name.as_str().to_owned();
    // The user's own "Colours" list holds no colour and no setting names it: left alone, but looked at.
    let mut w = world();
    assert!(w.ctl.rename_palette(w.links_list, "Colours"));
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert_eq!(name_of(&w, w.links_list), "Colours");
    assert!(w.ctl.settings().colours_list_renamed);

    // The new name is taken by another list: no two lists with one name.
    let mut w = world();
    w.ctl.set_colours_list_name("Colours", "");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let old = colours_list(&w).unwrap();
    w.ctl.update_settings(|s| s.colour_save_list = None);
    w.ctl.set_colours_list_name("Saved colours", "");
    assert!(w.ctl.save_colour(Rgba8::rgb(255, 0, 0), SaveTarget::Home));
    w.ctl.update_settings(|s| {
        s.colour_save_list = Some(old.to_string());
        s.colours_list_renamed = false;
    });
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert_eq!(name_of(&w, old), "Colours");
    assert!(w.ctl.settings().colours_list_renamed);

    // Made as "Colours" in English, opened in German: still the exact old default, renamed to the German words.
    let mut w = world();
    w.ctl.set_colours_list_name("Colours", "");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let home = colours_list(&w).unwrap();
    w.ctl.update_settings(|s| s.colours_list_renamed = false);
    w.ctl.set_colours_list_name("Gespeicherte Farben", "Farben");
    assert_eq!(name_of(&w, home), "Gespeicherte Farben");

    // No home list yet: nothing to rename and the check is not used up.
    let mut w = world();
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert!(!w.ctl.settings().colours_list_renamed);

    // Flag set, setting gone, a list still named "Colours": found by the old name, no second list.
    let mut w = world();
    w.ctl.set_colours_list_name("Colours", "");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let old = colours_list(&w).unwrap();
    w.ctl.update_settings(|s| s.colours_list_renamed = true);
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    w.ctl.update_settings(|s| s.colour_save_list = None);
    assert!(w.ctl.save_colour(Rgba8::rgb(255, 0, 0), SaveTarget::Home));
    assert_eq!(colours_list(&w), Some(old));
    assert_eq!(items_of(&w, old).len(), 2);
}

/// Both names exist (an old "Colours" list and a newer "Saved colours" one) and the setting is gone: the current name
/// wins, and the old list is left as it is (review: the precedence had no test).
#[test]
fn with_both_names_and_no_setting_the_list_named_saved_colours_is_the_home() {
    let mut w = world();
    w.ctl.set_colours_list_name("Colours", "");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let old = colours_list(&w).unwrap();
    w.ctl.update_settings(|s| s.colour_save_list = None);
    // No list has the new name yet and the legacy name is not known: a "Saved colours" list is made.
    w.ctl.set_colours_list_name("Saved colours", "");
    let red = Rgba8::rgb(255, 0, 0);
    assert!(w.ctl.save_colour(red, SaveTarget::Home));
    let new = colours_list(&w).unwrap();
    assert_ne!(new, old);
    // Now both exist, the legacy name is known and the setting is gone.
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    w.ctl.update_settings(|s| s.colour_save_list = None);
    assert!(w.ctl.save_colour(Rgba8::rgb(0, 255, 0), SaveTarget::Home));
    assert_eq!(colours_list(&w), Some(new));
    assert_eq!(items_of(&w, new).len(), 2);
    assert_eq!(items_of(&w, old).len(), 1, "the old list is untouched");
}

#[test]
fn an_existing_list_named_colours_is_the_home_when_the_setting_is_gone() {
    let mut w = world();
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let made = colours_list(&w).unwrap();
    w.ctl.update_settings(|s| s.colour_save_list = None);
    assert_eq!(w.ctl.colour_view().saved, [BLUE], "found by its name");
    assert!(w.ctl.save_colour(Rgba8::rgb(255, 0, 0), SaveTarget::Home));
    assert_eq!(colours_list(&w), Some(made), "no second Saved colours list");
    assert_eq!(items_of(&w, made).len(), 2);
}

#[test]
fn copy_list_as_css_variables_names_each_colour_and_dedupes() {
    let mut w = world();
    w.ctl
        .save_colour(Rgba8::rgb(0x41, 0x69, 0xe1), SaveTarget::Home);
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    let list = colours_list(&w).unwrap();
    assert!(w.ctl.copy_list_as_css(list));
    assert_eq!(
        written(&w, 0),
        ":root {\n  --royalblue: #4169e1;\n  --royalblue-2: #3a7bd5;\n}"
    );
    // A list with no colour in it copies nothing.
    let n = w.ctl.services().clipboard.written.len();
    assert!(!w.ctl.copy_list_as_css(w.links_list));
    assert_eq!(w.ctl.services().clipboard.written.len(), n);
}

#[test]
fn a_colour_picked_from_the_screen_is_current_remembered_and_copied_when_asked() {
    let mut w = world();
    let effects = w.ctl.colour_picked(BLUE, false, &[]);
    assert_eq!(effects, [Effect::ShowPanel, Effect::ShowColours]);
    assert_eq!(w.ctl.colour_view().current, BLUE);
    assert_eq!(w.ctl.colour_view().recents, [BLUE]);
    assert_eq!(written(&w, 0), "#3a7bd5", "copied in the default format");
    assert_eq!(w.ctl.services().keyboard.sent.len(), 0, "never pasted");

    let mut w = world_with(
        outlook().into(),
        Settings {
            colour_copy_on_pick: false,
            ..Settings::default()
        },
    );
    w.ctl.colour_picked(BLUE, false, &[]);
    assert_eq!(w.ctl.services().clipboard.written.len(), 0);
    assert_eq!(w.ctl.colour_view().recents, [BLUE], "still remembered");
}

// ---- The screen eyedropper ---------------------------------------------------------------

mod eyedropper {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use snipdeck_platform::eyedrop::{
        EndReason, EyedropNote, EyedropOutcome, FailReason, FakeEyedropper, KeyName,
    };

    use super::*;

    /// A world whose eyedropper is `fake`; the second value counts the wake-ups.
    fn with(fake: &FakeEyedropper) -> (World, Arc<AtomicUsize>) {
        let mut w = world();
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        w.ctl.set_eyedropper(
            Some(Box::new(fake.clone())),
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );
        (w, wakes)
    }

    #[test]
    fn start_hides_the_panel_and_a_pick_comes_back_as_the_current_colour() {
        let fake = FakeEyedropper::answering(EyedropOutcome::Picked {
            rgb: [58, 123, 213],
            hdr: false,
            also: vec![],
        });
        let (mut w, wakes) = with(&fake);
        assert_eq!(
            w.ctl.start_eyedropper(),
            vec![Effect::HidePanel, Effect::HideMainForEyedropper]
        );
        assert_eq!(fake.starts().len(), 1);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        let effects = w.ctl.poll_eyedropper();
        assert_eq!(
            effects,
            vec![
                Effect::ShowPanel,
                Effect::ShowColours,
                Effect::RestoreMainAfterEyedropper
            ]
        );
        assert_eq!(w.ctl.colour_view().current, BLUE);
        assert_eq!(w.ctl.colour_view().recents.first(), Some(&BLUE));
        assert!(w.ctl.poll_eyedropper().is_empty(), "taken once");
    }

    #[test]
    fn a_pick_is_copied_in_the_default_format_when_the_setting_says_so() {
        let fake = FakeEyedropper::answering(EyedropOutcome::Picked {
            rgb: [58, 123, 213],
            hdr: false,
            also: vec![],
        });
        let (mut w, _) = with(&fake);
        w.ctl.start_eyedropper();
        w.ctl.poll_eyedropper();
        assert_eq!(written(&w, 0), "#3a7bd5");
    }

    #[test]
    fn a_cancel_brings_the_panel_back_and_changes_nothing() {
        let fake = FakeEyedropper::answering(EyedropOutcome::Cancelled);
        let (mut w, _) = with(&fake);
        let before = w.ctl.colour_view().current;
        w.ctl.start_eyedropper();
        assert_eq!(
            w.ctl.poll_eyedropper(),
            vec![
                Effect::ShowPanel,
                Effect::ShowColours,
                Effect::RestoreMainAfterEyedropper
            ]
        );
        assert_eq!(w.ctl.colour_view().current, before);
    }

    #[test]
    fn a_failure_says_so_and_brings_the_panel_back() {
        let fake =
            FakeEyedropper::answering(EyedropOutcome::Failed(FailReason::Other("BitBlt 5".into())));
        let (mut w, _) = with(&fake);
        w.ctl.start_eyedropper();
        assert_eq!(
            w.ctl.poll_eyedropper(),
            vec![
                Effect::ShowPanel,
                Effect::ShowColours,
                Effect::RestoreMainAfterEyedropper
            ]
        );
        assert!(matches!(
            w.ctl.view().toast.map(|t| t.message),
            Some(ToastMessage::EyedropFailed)
        ));
    }

    #[test]
    fn collected_colours_join_the_recents_oldest_first_and_the_last_is_current() {
        let red = Rgba8::rgb(255, 0, 0);
        let fake = FakeEyedropper::answering(EyedropOutcome::Picked {
            rgb: [58, 123, 213],
            hdr: false,
            also: vec![[255, 0, 0]],
        });
        let (mut w, _) = with(&fake);
        w.ctl.start_eyedropper();
        w.ctl.poll_eyedropper();
        assert_eq!(w.ctl.colour_view().current, BLUE);
        assert_eq!(w.ctl.colour_view().recents, [BLUE, red]);
    }

    #[test]
    fn a_pick_for_the_other_colour_sets_only_that_and_copies_nothing() {
        let fake = FakeEyedropper::answering(EyedropOutcome::Picked {
            rgb: [255, 0, 0],
            hdr: false,
            also: vec![],
        });
        let (mut w, _) = with(&fake);
        let before = w.ctl.colour_view().current;
        w.ctl.start_eyedropper_for_other();
        w.ctl.poll_eyedropper();
        let view = w.ctl.colour_view();
        assert_eq!(view.other, Rgba8::rgb(255, 0, 0));
        assert_eq!(view.current, before);
        assert_eq!(view.recents.len(), 0, "{:?}", view.recents);
        assert_eq!(w.ctl.services().clipboard.written.len(), 0);
        // The next pick is an ordinary one again.
        w.ctl.colour_picked(BLUE, false, &[]);
        assert_eq!(w.ctl.colour_view().current, BLUE);
    }

    #[test]
    fn an_hdr_pick_that_was_copied_is_one_toast_saying_both() {
        let fake = FakeEyedropper::answering(EyedropOutcome::Picked {
            rgb: [58, 123, 213],
            hdr: true,
            also: vec![],
        });
        let (mut w, _) = with(&fake);
        w.ctl.start_eyedropper();
        w.ctl.poll_eyedropper();
        assert_eq!(
            w.ctl.view().toast.map(|t| t.message),
            Some(ToastMessage::EyedropHdrCopied {
                hex: "#3a7bd5".into()
            })
        );
    }

    #[test]
    fn a_run_the_system_ended_says_why_and_a_refused_capture_says_so() {
        for (outcome, want) in [
            (
                EyedropOutcome::Ended(EndReason::TimedOut),
                ToastMessage::EyedropEnded { timed_out: true },
            ),
            (
                EyedropOutcome::Ended(EndReason::DisplayChanged),
                ToastMessage::EyedropEnded { timed_out: false },
            ),
            (
                EyedropOutcome::Failed(FailReason::CaptureRefused),
                ToastMessage::EyedropRefused,
            ),
        ] {
            let fake = FakeEyedropper::answering(outcome);
            let (mut w, _) = with(&fake);
            w.ctl.start_eyedropper();
            let effects = w.ctl.poll_eyedropper();
            assert!(effects.contains(&Effect::ShowPanel));
            assert_eq!(w.ctl.view().toast.map(|t| t.message), Some(want));
        }
    }

    #[test]
    fn hotkeys_another_app_owns_are_named_in_a_toast() {
        let fake = FakeEyedropper::answering(EyedropOutcome::Cancelled);
        fake.set_notes(vec![EyedropNote::KeysNotRegistered(vec![
            KeyName::Plus,
            KeyName::Escape,
        ])]);
        let (mut w, _) = with(&fake);
        w.ctl.start_eyedropper();
        w.ctl.poll_eyedropper();
        assert_eq!(
            w.ctl.view().toast.map(|t| t.message),
            Some(ToastMessage::EyedropKeysBusy {
                keys: vec![KeyName::Plus, KeyName::Escape]
            })
        );
    }

    #[test]
    fn a_second_start_while_one_runs_does_nothing() {
        let fake = FakeEyedropper::default();
        let (mut w, _) = with(&fake);
        assert_eq!(
            w.ctl.start_eyedropper(),
            vec![Effect::HidePanel, Effect::HideMainForEyedropper]
        );
        assert_eq!(w.ctl.eyedropper_state(), (true, true));
        assert_eq!(w.ctl.start_eyedropper().len(), 0);
        assert_eq!(fake.starts().len(), 1);
        assert!(fake.complete(EyedropOutcome::Cancelled));
        assert_eq!(w.ctl.eyedropper_state(), (true, false));
    }

    #[test]
    fn without_an_eyedropper_the_button_is_absent_and_start_does_nothing() {
        let mut w = world();
        assert_eq!(w.ctl.eyedropper_state(), (false, false));
        assert_eq!(w.ctl.start_eyedropper().len(), 0);
    }
}

mod commands {
    use snipdeck_platform::eyedrop::FakeEyedropper;

    use super::*;
    use crate::commands::Command;

    #[test]
    fn the_colours_command_shows_the_panel_on_the_tab() {
        let mut w = world();
        w.ctl.run_command(Command::Colours, 0);
        let effects = w.ctl.take_pending();
        assert!(effects.contains(&Effect::ShowPanel));
        assert!(effects.contains(&Effect::ShowColours));
        assert!(!effects.contains(&Effect::HidePanel));
    }

    #[test]
    fn the_saved_colours_command_shows_the_home_list_and_leaves_the_tab() {
        let mut w = world();
        w.ctl.save_colour(BLUE, SaveTarget::Home);
        w.ctl.run_command(Command::SavedColours, 0);
        let effects = w.ctl.take_pending();
        assert!(effects.contains(&Effect::ShowPanel));
        assert!(effects.contains(&Effect::HideColours));
        assert!(!effects.contains(&Effect::ShowColours));
    }

    #[test]
    fn the_pick_command_starts_the_eyedropper_after_showing_the_tab() {
        let mut w = world();
        let fake = FakeEyedropper::default();
        w.ctl
            .set_eyedropper(Some(Box::new(fake.clone())), std::sync::Arc::new(|| {}));
        w.ctl.run_command(Command::PickColour, 0);
        let effects = w.ctl.take_pending();
        assert!(effects.contains(&Effect::HidePanel));
        assert_eq!(effects.last(), Some(&Effect::HideMainForEyedropper));
        assert_eq!(fake.starts().len(), 1);
    }

    #[test]
    fn both_do_nothing_while_the_tab_is_off() {
        let mut w = world();
        w.ctl.update_settings(|s| s.show_colours_tab = false);
        w.ctl.run_command(Command::Colours, 0);
        w.ctl.run_command(Command::PickColour, 0);
        assert_eq!(w.ctl.take_pending().len(), 0);
    }
}

mod item_menu {
    use super::*;
    use crate::controller::{ChooseLabel, ItemMenuEntry};

    fn row_of(w: &World, id: ItemId) -> usize {
        w.ctl
            .model()
            .rows()
            .iter()
            .position(|r| r.id == id)
            .expect("the new item is in the Panel's list")
    }

    #[test]
    fn a_colour_item_offers_open_in_colours_and_formats_in_paste_as() {
        let mut w = world();
        let id = quick(&mut w, "#3a7bd5");
        let at = row_of(&w, id);
        w.ctl.open_item_menu(at, false);
        let entries = w.ctl.view().item_menu.expect("menu");
        assert!(entries.contains(&ItemMenuEntry::OpenInColours));
        let paste_as = entries
            .iter()
            .position(|e| *e == ItemMenuEntry::PasteAs)
            .expect("Paste as");
        assert_eq!(w.ctl.choose_item_menu(paste_as).len(), 0);
        let choose = w.ctl.view().choose_menu.expect("the second level");
        assert_eq!(choose.entries.len(), Fmt::ALL.len());
        assert_eq!(
            choose.entries[1].label,
            ChooseLabel::ColourFormat(Fmt::Rgb, "rgb(58, 123, 213)".into())
        );
        // Choosing RGB pastes it that way, and it counts as a use of the item.
        assert_eq!(uses(&w, id), 0);
        w.ctl.choose_item_menu(1);
        assert_eq!(uses(&w, id), 1);
        assert!(
            w.ctl.services().keyboard.sent.len() + w.ctl.services().clipboard.written.len() > 0,
            "the use went to the keyboard or the clipboard"
        );
    }

    #[test]
    fn shift_on_paste_as_copies_the_format_and_sends_no_keys() {
        let mut w = world();
        let id = quick(&mut w, "#3a7bd5");
        let at = row_of(&w, id);
        w.ctl.open_item_menu(at, false);
        let entries = w.ctl.view().item_menu.expect("menu");
        let paste_as = entries
            .iter()
            .position(|e| *e == ItemMenuEntry::PasteAs)
            .expect("Paste as");
        w.ctl.choose_item_menu(paste_as);
        let keys = w.ctl.services().keyboard.sent.len();
        w.ctl.choose_item_menu_as(1, true);
        assert_eq!(w.ctl.services().keyboard.sent.len(), keys, "no paste keys");
        assert_ne!(w.ctl.services().clipboard.written.len(), 0);
        assert_eq!(uses(&w, id), 1);
    }

    #[test]
    fn open_in_colours_makes_it_current_and_shows_the_tab() {
        let mut w = world();
        let id = quick(&mut w, "#3a7bd5");
        let at = row_of(&w, id);
        w.ctl.open_item_menu(at, false);
        let entries = w.ctl.view().item_menu.expect("menu");
        let open = entries
            .iter()
            .position(|e| *e == ItemMenuEntry::OpenInColours)
            .expect("entry");
        let effects = w.ctl.choose_item_menu(open);
        assert_eq!(effects, vec![Effect::ShowPanel, Effect::ShowColours]);
        assert_eq!(w.ctl.colour_view().current, BLUE);
    }

    #[test]
    fn plain_text_has_no_open_in_colours_and_keeps_its_transforms() {
        let mut w = world();
        let id = quick(&mut w, "hello there");
        let at = row_of(&w, id);
        w.ctl.open_item_menu(at, false);
        let entries = w.ctl.view().item_menu.expect("menu");
        assert!(!entries.contains(&ItemMenuEntry::OpenInColours));
    }
}

mod list_menu {
    use super::*;
    use crate::controller::{LIST_MENU, ListMenuEntry};

    #[test]
    fn copy_as_css_is_on_only_for_a_list_holding_a_colour_and_copies_the_block() {
        let mut w = world();
        let css = LIST_MENU
            .iter()
            .position(|e| *e == ListMenuEntry::CopyCss)
            .expect("a CSS row");
        // The demo's first list holds no colour.
        w.ctl.open_list_menu(0);
        assert!(!w.ctl.view().list_menu_css);
        w.ctl.close_list_menu();
        // Save a colour into the current list, then ask again.
        let list = w.ctl.model().tabs()[0].id;
        assert!(w.ctl.save_colour(BLUE, SaveTarget::List(list)));
        w.ctl.open_list_menu(0);
        assert!(w.ctl.view().list_menu_css);
        let before = w.ctl.services().clipboard.written.len();
        assert_eq!(w.ctl.choose_list_menu(css).len(), 0);
        assert_eq!(w.ctl.services().clipboard.written.len(), before + 1);
        let text = written(&w, before);
        assert!(text.starts_with(":root {"), "{text}");
        assert!(text.contains("#3a7bd5"), "{text}");
    }
}

fn other_board(w: &mut World) -> snipdeck_core::ListId {
    let now = at("2026-10-17T09:00:00Z");
    let board = snipdeck_core::Board::new(Name::new("Play").expect("n"), now);
    w.ctl
        .store
        .insert_board(&board, Placement::Last)
        .expect("board");
    let list = snipdeck_core::List::new(board.id, Name::new("Palette").expect("n"), now);
    w.ctl
        .store
        .insert_list(&list, Placement::Last)
        .expect("list");
    list.id
}

#[test]
fn save_to_offers_every_list_of_every_board_and_saves_to_one_on_another_board() {
    let mut w = world();
    let palette = other_board(&mut w);
    let targets = w.ctl.colour_save_targets();
    let names: Vec<&str> = targets.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Replies", "Links", "Palette"]);
    assert!(targets.iter().all(|t| t.several_boards));
    assert_eq!(targets[2].board, "Play");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::List(palette)));
    assert_eq!(items_of(&w, palette).last().unwrap().1, "#3a7bd5");
}

#[test]
fn save_to_offers_a_ninth_list() {
    let mut w = world();
    let board = w.ctl.store().boards().expect("boards")[0].id;
    let now = at("2026-10-17T09:00:00Z");
    let mut newest = None;
    for n in 0..10 {
        let extra =
            snipdeck_core::List::new(board, Name::new(&format!("Extra {n}")).expect("n"), now);
        w.ctl
            .store
            .insert_list(&extra, Placement::Last)
            .expect("list");
        newest = Some(extra.id);
    }
    let targets = w.ctl.colour_save_targets();
    assert_eq!(targets.len(), 12, "two lists and ten more");
    let ninth = targets[8].id;
    assert!(w.ctl.save_colour(BLUE, SaveTarget::List(ninth)));
    assert_eq!(items_of(&w, ninth).len(), 1);
    assert!(w.ctl.save_colour(BLUE, SaveTarget::List(newest.unwrap())));
}

#[test]
fn save_to_new_list_makes_a_list_named_by_the_translated_default_and_saves_into_it() {
    let mut w = world();
    w.ctl.set_starter_words(&crate::starter::StarterWords {
        new_list: "Neue Liste".into(),
        ..crate::starter::StarterWords::english()
    });
    let before = w.ctl.colour_save_targets().len();
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewList));
    let targets = w.ctl.colour_save_targets();
    assert_eq!(targets.len(), before + 1);
    let made = targets.last().unwrap();
    assert_eq!(made.name, "Neue Liste 1");
    assert_eq!(items_of(&w, made.id).last().unwrap().1, "#3a7bd5");
    assert_eq!(colours_list(&w), None, "the home list was not made");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewList));
    assert_eq!(
        w.ctl.colour_save_targets().last().unwrap().name,
        "Neue Liste 2"
    );
}

#[test]
fn save_to_new_palette_makes_a_palette_list_named_by_the_translated_default() {
    let mut w = world();
    w.ctl.set_starter_words(&crate::starter::StarterWords {
        new_palette: "Neue Palette".into(),
        ..crate::starter::StarterWords::english()
    });
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewPalette));
    let made = w.ctl.colour_save_targets().last().unwrap().clone();
    assert_eq!(made.name, "Neue Palette 1");
    assert_eq!(items_of(&w, made.id).last().unwrap().1, "#3a7bd5");
    assert_eq!(
        w.ctl.store().list(made.id).unwrap().view,
        snipdeck_core::ListView::Palette
    );
    // The Panel's tab for it says it is a palette (the strip), and no other tab does.
    let view = w.ctl.view();
    let palettes: Vec<&str> = view
        .tabs
        .iter()
        .filter(|t| t.palette)
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(palettes, ["Neue Palette 1"]);
    // A plain new list stays a plain list.
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewList));
    let plain = w.ctl.colour_save_targets().last().unwrap().id;
    assert_ne!(
        w.ctl.store().list(plain).unwrap().view,
        snipdeck_core::ListView::Palette
    );
}

#[test]
fn undoing_the_first_save_takes_the_new_list_with_it() {
    let mut w = world();
    assert!(colours_list(&w).is_none());
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    assert!(colours_list(&w).is_some());
    w.ctl.main_undo();
    assert!(colours_list(&w).is_none(), "the empty list is gone");
    assert!(!w.ctl.colour_view().has_saved_list);
    assert!(w.ctl.settings().colour_save_list.is_none());
    // The next save makes it again.
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    assert!(colours_list(&w).is_some());
}

#[test]
fn a_failed_insert_after_the_list_was_made_takes_the_empty_list_away() {
    let mut w = world();
    assert!(colours_list(&w).is_none());
    let lists = w.ctl.colour_save_targets().len();
    crate::controller::colour_ctl::fail_next_insert();
    assert!(!w.ctl.save_colour(BLUE, SaveTarget::Home));
    assert!(colours_list(&w).is_none(), "no empty Colours list is left");
    assert_eq!(
        w.ctl.colour_save_targets().len(),
        lists,
        "nor in the Save to… entries"
    );
    assert!(!w.ctl.colour_view().has_saved_list);
    // The next save works and makes the list again.
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    assert_eq!(w.ctl.saved_colours().len(), 1);
}

#[test]
fn undoing_a_later_save_keeps_the_list() {
    let mut w = world();
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    w.ctl.save_colour(Rgba8::rgb(1, 2, 3), SaveTarget::Home);
    w.ctl.main_undo();
    assert!(colours_list(&w).is_some());
    assert_eq!(w.ctl.saved_colours().len(), 1);
}

#[test]
fn a_drag_changes_the_colour_without_a_settings_update_until_it_settles() {
    let mut w = world();
    let before = w.ctl.settings().colour_current.clone();
    for i in 0..50u8 {
        w.ctl.set_colour_live(Rgba8::rgb(i, 2, 3));
    }
    assert_eq!(w.ctl.colour_view().current, Rgba8::rgb(49, 2, 3));
    assert_eq!(
        w.ctl.settings().colour_current,
        before,
        "nothing written per move"
    );
    w.ctl.settle_colour();
    assert_eq!(
        w.ctl.settings().colour_current,
        Rgba8::rgb(49, 2, 3).to_hex()
    );
}

#[test]
fn the_saved_strip_is_read_once_until_the_library_changes() {
    let mut w = world();
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    assert_eq!(w.ctl.saved_colours().len(), 1);
    // A second read comes from the cache; a save refreshes it.
    assert_eq!(w.ctl.saved_colours().len(), 1);
    w.ctl.save_colour(Rgba8::rgb(1, 2, 3), SaveTarget::Home);
    assert_eq!(w.ctl.saved_colours().len(), 2);
    w.ctl.main_undo();
    assert_eq!(w.ctl.saved_colours().len(), 1);
}

#[test]
fn the_25th_saved_colour_is_the_first_in_the_strip() {
    let mut w = world();
    for i in 0..25u8 {
        assert!(w.ctl.save_colour(Rgba8::rgb(i, 9, 9), SaveTarget::Home));
    }
    let strip = w.ctl.colour_view().saved;
    assert_eq!(strip.len(), 24);
    assert_eq!(strip[0], Rgba8::rgb(24, 9, 9), "the last save shows");
    assert_eq!(strip[23], Rgba8::rgb(1, 9, 9));
}

#[test]
fn saving_a_colour_twice_selects_the_first_and_says_so() {
    let mut w = world();
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    w.ctl.save_colour(Rgba8::rgb(1, 2, 3), SaveTarget::Home);
    assert!(!w.ctl.save_colour(BLUE, SaveTarget::Home));
    assert_eq!(w.ctl.saved_colours().len(), 2, "no second item");
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::AlreadySaved {
            list: "Saved colours".into()
        })
    );
    // Another alpha is another colour.
    assert!(
        w.ctl
            .save_colour(Rgba8 { a: 128, ..BLUE }, SaveTarget::Home)
    );
}

#[test]
fn a_saved_colour_is_titled_by_its_hex_and_nearest_name() {
    let mut w = world();
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    let list = colours_list(&w).unwrap();
    let title = &items_of(&w, list)[0].0;
    assert!(title.starts_with("#3a7bd5 ≈ "), "{title}");
}

#[test]
fn a_saved_colour_is_deleted_with_undo_from_the_tab_and_edited_in_the_item_editor() {
    let mut w = world();
    let red = Rgba8::rgb(255, 0, 0);
    w.ctl.save_colour(BLUE, SaveTarget::Home);
    w.ctl.save_colour(red, SaveTarget::Home);
    let list = colours_list(&w).unwrap();
    let blue_id = w.ctl.saved_colours()[1].0;
    assert_eq!(
        w.ctl.edit_saved_colour(blue_id),
        vec![Effect::EditItem(blue_id)],
        "renaming goes through the item editor"
    );
    assert_eq!(items_of(&w, list).len(), 2);
    w.ctl.delete_saved_colour(blue_id);
    assert_eq!(w.ctl.colour_view().saved, [red]);
    assert!(w.ctl.view().toast.is_some_and(|t| t.undo));
    w.ctl.undo();
    assert_eq!(w.ctl.colour_view().saved, [red, BLUE]);
}

#[test]
fn the_name_row_copies_nothing_for_a_near_keyword_and_offers_the_exact_switch() {
    let mut w = world();
    let near = Rgba8::rgb(0x41, 0x69, 0xe0);
    assert_eq!(
        w.ctl.use_colour(near, Fmt::Name, UseMode::Copy),
        UseResult::Failed
    );
    assert_eq!(
        w.ctl.services().clipboard.written.len(),
        0,
        "nothing copied"
    );
    // Not a bare failure: the toast says the colour is only close to a keyword.
    assert!(
        matches!(
            w.ctl.view().toast.map(|t| t.message),
            Some(ToastMessage::NameNotExact { ref name, ref hex })
                if name == "royalblue" && hex == "#4169e1"
        ),
        "the toast explains why"
    );
    w.ctl.set_colour(near);
    w.ctl.use_nearest_name();
    assert_eq!(w.ctl.colour_view().current, Rgba8::rgb(0x41, 0x69, 0xe1));
    // Alpha is kept: the switch changes the colour, not its opacity.
    w.ctl.set_colour(Rgba8 { a: 128, ..near });
    w.ctl.use_nearest_name();
    assert_eq!(
        w.ctl.colour_view().current,
        Rgba8 {
            a: 128,
            ..Rgba8::rgb(0x41, 0x69, 0xe1)
        }
    );
}

#[test]
fn the_previous_colour_is_kept_and_restores_on_request() {
    let mut w = world();
    let start = w.ctl.colour_view().current;
    assert_eq!(w.ctl.colour_view().previous, None);
    w.ctl.set_colour(BLUE);
    assert_eq!(w.ctl.colour_view().previous, Some(start));
    // A drag counts as one change: the colour the gesture began with is kept.
    w.ctl.set_colour_live(Rgba8::rgb(1, 1, 1));
    w.ctl.set_colour_live(Rgba8::rgb(2, 2, 2));
    w.ctl.settle_colour();
    assert_eq!(w.ctl.colour_view().previous, Some(BLUE));
    w.ctl.restore_previous_colour();
    assert_eq!(w.ctl.colour_view().current, BLUE);
    assert_eq!(
        w.ctl.colour_view().previous,
        Some(Rgba8::rgb(2, 2, 2)),
        "restoring twice goes back"
    );
}

#[test]
fn ctrl_v_takes_the_first_colour_literal_of_the_clipboard_text() {
    let mut w = build(Opts {
        clipboard: Some("  background: #3a7bd5;\n"),
        ..Opts::default()
    });
    assert!(w.ctl.paste_colour());
    assert_eq!(w.ctl.colour_view().current, BLUE);
    let mut none = build(Opts {
        clipboard: Some("just words"),
        ..Opts::default()
    });
    let before = none.ctl.colour_view().current;
    assert!(!none.ctl.paste_colour());
    assert_eq!(none.ctl.colour_view().current, before);
}

#[test]
fn a_colour_paste_waits_for_the_paste_still_restoring_the_clipboard() {
    let mut w = world();
    w.ctl.use_item(w.ids[0], UseMode::Paste);
    assert!(
        w.ctl.paste_pending(),
        "the first paste's restore is still to come"
    );
    w.ctl.use_colour(BLUE, Fmt::Rgb, UseMode::Paste);
    assert!(
        super::capture_stack::restore_came_between_two_writes(&w),
        "{:?}",
        w.ctl.services().clipboard.log
    );
}

/// Edits the title and text of the saved colour and returns the stored title.
fn edit_colour(w: &mut World, id: ItemId, title: Option<&str>, text: &str) -> String {
    w.ctl.open_item_editor(id);
    let fields = w.ctl.item_editor_view().expect("editor").fields;
    let input = EditorInput {
        title: title.map_or_else(|| fields.title.clone(), str::to_owned),
        content: text.to_owned(),
        ..fields
    };
    w.ctl.item_editor_save(&input);
    assert!(!w.ctl.item_editor_open(), "saved");
    w.ctl.store().item(id).expect("item").title
}

#[test]
fn an_edited_saved_colour_renames_itself_only_while_its_name_is_automatic() {
    let mut w = world();
    let green = Rgba8::rgb(0x0f, 0x6e, 0x56);
    let new_blue = Rgba8::rgb(0x1d, 0x4e, 0xd8);
    assert!(w.ctl.save_colour(green, SaveTarget::Home));
    let id = w
        .ctl
        .store()
        .all_items()
        .expect("items")
        .into_iter()
        .find(|i| i.title == title_for(green))
        .expect("saved")
        .id;
    assert_eq!(
        edit_colour(&mut w, id, None, "#1D4ED8"),
        title_for(new_blue)
    );
    assert_eq!(
        edit_colour(&mut w, id, Some("Brand blue"), "#1D4ED8"),
        "Brand blue"
    );
    assert_eq!(edit_colour(&mut w, id, None, "#0F6E56"), "Brand blue");
    // A title typed in the same edit is the person's own.
    assert_eq!(
        edit_colour(&mut w, id, Some(&title_for(green)), "#0F6E56"),
        title_for(green)
    );
    assert_eq!(edit_colour(&mut w, id, Some("Ink"), "#1D4ED8"), "Ink");
}

fn list_names(w: &World) -> Vec<String> {
    w.ctl
        .colour_view()
        .lists
        .into_iter()
        .map(|l| l.name)
        .collect()
}

#[test]
fn the_saved_section_offers_the_home_list_palettes_and_lists_with_colours() {
    let mut w = world();
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert_eq!(list_names(&w), ["Saved colours"], "before the first save");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    let plain = w.ctl.colour_save_targets()[0].id;
    assert!(!list_names(&w).contains(&w.ctl.colour_save_targets()[0].name));

    assert!(w.ctl.save_colour(BLUE, SaveTarget::List(plain)));
    assert!(w.ctl.save_colour(BLUE, SaveTarget::NewPalette));
    let names = list_names(&w);
    assert_eq!(names[0], "Saved colours", "the home list stays first");
    assert_eq!(names.len(), 3, "{names:?}");
}

#[test]
fn the_chosen_list_is_what_the_strip_shows_saves_to_and_empties() {
    let mut w = world();
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    let red = Rgba8::rgb(200, 0, 0);
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    assert!(w.ctl.save_colour(red, SaveTarget::NewPalette));
    let palette = w.ctl.colour_view().lists[1].id.expect("the palette");

    w.ctl.show_colour_list(Some(palette));
    let view = w.ctl.colour_view();
    assert_eq!(
        (view.shown_list, view.saved.clone(), view.saved_total),
        (1, vec![red], 1)
    );
    assert_eq!(w.ctl.shown_save_target(), SaveTarget::List(palette));

    w.ctl.delete_all_saved_colours();
    let view = w.ctl.colour_view();
    assert_eq!(view.saved_total, 0);
    assert_eq!(view.shown_list, 1, "an emptied list stays chosen");

    w.ctl.show_colour_list(None);
    assert_eq!(
        w.ctl.colour_view().saved,
        vec![BLUE],
        "the home list kept its colour"
    );
    assert_eq!(w.ctl.shown_save_target(), SaveTarget::Home);
}

#[test]
fn a_deleted_chosen_list_gives_way_to_the_home_list() {
    let mut w = world();
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert!(w.ctl.save_colour(BLUE, SaveTarget::Home));
    assert!(
        w.ctl
            .save_colour(Rgba8::rgb(200, 0, 0), SaveTarget::NewPalette)
    );
    let palette = w.ctl.colour_view().lists[1].id.expect("the palette");
    w.ctl.show_colour_list(Some(palette));
    w.ctl
        .main_delete_list(palette, crate::controller::ListContents::Delete);
    let view = w.ctl.colour_view();
    assert_eq!((view.shown_list, view.saved.clone()), (0, vec![BLUE]));
    assert_eq!(w.ctl.shown_save_target(), SaveTarget::Home);
}

#[test]
fn a_redraw_that_sets_the_same_words_does_not_read_every_list_again() {
    let mut w = world();
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    let _ = w.ctl.colour_view();
    // The binding sets the words before every redraw, also for each pointer event of a drag.
    w.ctl.set_colours_list_name("Saved colours", "Colours");
    assert!(w.ctl.colour_lists_cache.borrow().is_some());
    w.ctl.set_colours_list_name("Farben", "Colours");
    assert!(w.ctl.colour_lists_cache.borrow().is_none());
}
