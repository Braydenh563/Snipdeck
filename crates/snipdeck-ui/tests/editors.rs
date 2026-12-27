//! Screenshot tests for the editors (item, list, board, tags) and the settings page, in the states the design calls
//! out (light, dark, 225% text, errors, dialogs, long values, every item kind), plus pixel measurements.
//!
//! Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test editors`, then look at every PNG.
//! Goldens use only glyphs IBM Plex has (Latin placeholders; no CJK): system fallback fonts differ per machine.

use slint::{ComponentHandle, ModelRc, VecModel, platform::Key};
use snipdeck_ui::{
    BoardEditor, BoardManager, HelpWindow, ItemEditor, LearnedQuestion, ListEditor, MainView,
    OnboardingWindow, PanelLayout, SettingsPage, SystemLook, TagManager,
    testing::{Frame, Harness, assert_golden},
};

#[path = "support/mod.rs"]
mod support;
use support::{chord, key, press, type_text};

#[path = "support/editor_fixture.rs"]
mod fixture;

const ITEM: (u32, u32) = (560, 760);
const SMALL: (u32, u32) = (460, 440);
const SETTINGS: (u32, u32) = (640, 1000);
const HELP: (u32, u32) = (600, 640);
const ONBOARDING: (u32, u32) = (560, 540);

// Palette values from design/tokens/palette.json.
const APP_LIGHT: [u8; 3] = [0xF5, 0xF3, 0xF1];
const SURFACE_LIGHT: [u8; 3] = [0xFB, 0xFA, 0xF7];

fn item(size: (u32, u32), dark: bool) -> Harness<ItemEditor> {
    let h = Harness::new(ItemEditor::new, size.0, size.1);
    h.component.set_dark(dark);
    fixture::text_item(&h.component);
    h
}

fn render<C: ComponentHandle>(h: &Harness<C>) -> Frame {
    h.render_settled()
}

/// An item editor at the height it asks for (`fit-height`), as the host opens it: the golden is the window as the user
/// sees it, not a fixed 760 with a blank band above the footer.
fn item_fit(width: u32, dark: bool, setup: impl Fn(&ItemEditor)) -> Harness<ItemEditor> {
    let probe = item((width, 760), dark);
    setup(&probe.component);
    let _ = render(&probe);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a window height of 380 to 700"
    )]
    let height = probe.component.get_fit_height().ceil() as u32;
    drop(probe);
    let h = item((width, height), dark);
    setup(&h.component);
    h
}

#[test]
fn editor_height_is_form_height() {
    for (name, setup) in [
        (
            "text",
            Box::new(|_: &ItemEditor| {}) as Box<dyn Fn(&ItemEditor)>,
        ),
        ("code", Box::new(|c: &ItemEditor| c.set_kind_index(1))),
        ("template", Box::new(|c: &ItemEditor| c.set_kind_index(3))),
    ] {
        let h = item_fit(560, false, setup);
        let f = render(&h);
        let fit = h.component.get_fit_height();
        assert!((380.0..=700.0).contains(&fit), "{name}: fit {fit}");
        // The footer is the last 56 px or so; find the last row above it that is not the page background.
        let footer_top = (0..f.height)
            .rev()
            .find(|&y| f.pixel(4, y) == APP_LIGHT)
            .expect("page rows")
            + 1;
        let last_ink = (0..footer_top)
            .rev()
            .find(|&y| (0..f.width).any(|x| f.pixel(x, y) != APP_LIGHT))
            .expect("content");
        let blank = footer_top - 1 - last_ink;
        assert!(
            blank <= 24,
            "{name}: {blank} blank px above the footer (window {})",
            f.height
        );
    }
}

#[test]
fn item_editor_text_light_and_dark() {
    let h = item_fit(ITEM.0, false, |_| {});
    assert_golden("item-editor-text-light", &render(&h));
    drop(h);
    let h = item_fit(ITEM.0, true, |c| c.set_sensitive(true));
    assert_golden("item-editor-text-dark", &render(&h));
}

#[test]
fn item_editor_preview_of_a_template() {
    let h = item_fit(560, false, |c| {
        c.set_kind_index(3);
        c.set_item_title("Invoice reminder".into());
        c.set_content("Hi {field:Name|Ada},\n\nA gentle reminder that invoice {field:Number} is due on {pickdate:Due date}.\n\n{multiline:Notes}\n\n{choice:Sign-off|*Thanks|Regards|Cheers},".into());
        c.set_label_index(3);
        c.set_preview_on(true);
        c.set_preview_title("Invoice reminder".into());
        c.set_preview_excerpt(
            "Hi {field:Name|Ada},\n\nA gentle reminder that invoice {field:Number} is due on {pickdate:Due date}.\n\n{multiline:Notes}\n\n{choice:Sign-off|*Thanks|Regards|Cheers},".into(),
        );
        c.set_preview_expanded(
            "Hi Ada,\n\nA gentle reminder that invoice ‹Number› is due on ‹Due date›.\n\n‹Notes›\n\nThanks,".into(),
        );
    });
    assert_golden("item-editor-preview-template-light", &render(&h));
}

#[test]
fn item_editor_preview_at_the_narrowest_width_with_long_values() {
    let long = "https://a-very-long-subdomain-name.another-quite-long-label.example-company-internal.example.com/path";
    // A fixed height: the pane scrolls, so the window's own fit (the form's height) is not what shows here.
    let h = item((420, 700), false);
    let c = &h.component;
    {
        c.set_kind_index(2);
        c.set_item_title("Docs".into());
        c.set_content(long.into());
        c.set_preview_on(true);
        c.set_preview_title("Docs".into());
        c.set_preview_excerpt(long.into());
        c.set_preview_link(
            "a-very-long-subdomain-name.another-quite-long-label.example-company-internal.example.com"
                .into(),
        );
    }
    assert_golden("item-editor-preview-narrow-long-host-light", &render(&h));
    drop(h);

    let token = "Supercalifragilisticexpialidocious_Supercalifragilisticexpialidocious_Supercalifragilistic";
    let h = item_fit(420, false, |c| {
        c.set_kind_index(3);
        c.set_item_title("Token".into());
        c.set_content(token.into());
        c.set_preview_on(true);
        c.set_preview_title("Token".into());
        c.set_preview_excerpt(token.into());
        c.set_preview_expanded(token.into());
    });
    assert_golden("item-editor-preview-narrow-long-token-light", &render(&h));
}

#[test]
fn item_editor_preview_dark_sensitive_and_in_the_users_layouts() {
    let h = item_fit(560, true, |c| {
        c.set_kind_index(0);
        c.set_item_title("Bank card".into());
        c.set_sensitive(true);
        c.set_label_index(5);
        c.set_preview_on(true);
        c.set_preview_title("Bank card".into());
        c.set_preview_mask("••••••••".into());
        c.set_preview_panel_layout(PanelLayout::Cards);
        c.set_preview_main_view(MainView::Compact);
        c.set_preview_show_numbers(false);
    });
    assert_golden("item-editor-preview-sensitive-dark", &render(&h));
}

/// A sensitive picture (from an imported archive): the switch says why it cannot be changed, and
/// the preview is the masked card.
#[test]
fn item_editor_of_a_sensitive_image() {
    let fill = |c: &ItemEditor, preview: bool| {
        c.set_kind_index(4);
        c.set_is_new(false);
        c.set_item_title("Passport photo".into());
        c.set_attachment_name("passport.png".into());
        c.set_attachment_detail("1280 x 720 PNG".into());
        c.set_sensitive(true);
        c.set_more_open(!preview);
        c.set_preview_on(preview);
        c.set_preview_title("Passport photo".into());
        c.set_preview_mask("••••••••".into());
    };
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        // Tall enough for the switch under "More options".
        let h = item((560, 1100), dark);
        fill(&h.component, false);
        assert_golden(
            &format!("item-editor-sensitive-image-form-{theme}"),
            &render(&h),
        );
        drop(h);
        let h = item_fit(560, dark, |c| fill(c, true));
        assert_golden(
            &format!("item-editor-sensitive-image-preview-{theme}"),
            &render(&h),
        );
    }
}

#[test]
fn item_editor_preview_at_225_percent_text_size() {
    let h = item((1100, 1500), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.set_kind_index(3);
    h.component.set_item_title("Invoice reminder".into());
    h.component.set_preview_on(true);
    h.component.set_preview_title("Invoice reminder".into());
    h.component.set_preview_excerpt(
        "A gentle reminder that invoice {field:Number} is due on {pickdate:Due date}.".into(),
    );
    h.component.set_preview_expanded(
        "A gentle reminder that invoice ‹Number› is due on ‹Due date›.".into(),
    );
    assert_golden("item-editor-preview-scale-light", &render(&h));
}

#[test]
fn item_editor_each_kind() {
    let h = item_fit(ITEM.0, false, |c| {
        c.set_kind_index(1);
        c.set_item_title("Retry helper".into());
        c.set_content(
        "async fn retry<T>(f: impl Fn() -> T, n: usize) -> T {\n    for _ in 0..n { /* try */ }\n}"
            .into(),
    );
    });
    assert_golden("item-editor-code-light", &render(&h));
    drop(h);

    let h = item_fit(ITEM.0, false, |c| {
        c.set_kind_index(2);
        c.set_item_title("Design spec".into());
        c.set_content("example.com/design/index-deck".into());
        c.set_content_error("A link needs a scheme such as https://".into());
    });
    assert_golden("item-editor-link-error-light", &render(&h));
    drop(h);

    let h = item_fit(560, false, |c| {
        c.set_kind_index(3);
        c.set_item_title("Invoice reminder".into());
        c.set_content("Hi {field:Name|Ada},\n\nA gentle reminder that invoice {field:Number} is due on {pickdate:Due date}.\n\n{multiline:Notes}\n\n{choice:Sign-off|*Thanks|Regards|Cheers},".into());
    });
    assert_golden("item-editor-template-light", &render(&h));
    drop(h);

    let h = item_fit(ITEM.0, false, |c| {
        c.set_kind_index(4);
        c.set_item_title("Screenshot 14:02".into());
        c.set_can_browse(true);
        c.set_preview(fixture::gradient());
        c.set_attachment_name("screenshot-1402.png".into());
        c.set_attachment_detail("1280 x 720 PNG, copied from the browser".into());
    });
    assert_golden("item-editor-image-light", &render(&h));
    drop(h);

    let h = item_fit(ITEM.0, true, |c| {
        c.set_kind_index(5);
        c.set_item_title("Q3 report".into());
        c.set_can_browse(true);
        c.set_attachment_name("report-q3-final.pdf".into());
        c.set_attachment_detail("PDF, 2.4 MB. Pasting copies the file itself.".into());
    });
    assert_golden("item-editor-file-dark", &render(&h));
}

#[test]
fn item_editor_new_item_shows_what_is_missing() {
    let h = Harness::new(ItemEditor::new, ITEM.0, ITEM.1);
    h.component.set_is_new(true);
    h.component.set_list_names(fixture::list_names());
    h.component.set_tags(fixture::tag_model(Vec::new()));
    let _ = render(&h);
    // Ctrl+Enter on an empty item: the content field says what is missing.
    chord(h.component.window(), &[Key::Control], "\n");
    assert_golden("item-editor-new-errors-light", &render(&h));
}

#[test]
fn item_editor_new_file_with_a_path_problem_a_banner_and_a_restored_draft() {
    let h = Harness::new(ItemEditor::new, ITEM.0, ITEM.1);
    h.component.set_is_new(true);
    h.component.set_kind_index(5);
    h.component.set_can_browse(true);
    h.component.set_item_title("Q3 report".into());
    h.component
        .set_source_path("C:\\Reports\\q3-final.pdf".into());
    h.component
        .set_source_error("There is no file at that path.".into());
    h.component.set_restored(true);
    h.component.set_banner(
        "Snipdeck couldn’t write to your library. Check that the disk has room.".into(),
    );
    h.component.set_list_names(fixture::list_names());
    h.component.set_tags(fixture::tag_model(Vec::new()));
    assert_golden("item-editor-new-file-light", &render(&h));
}

#[test]
fn item_editor_sensitive_with_a_locked_library() {
    let h = item((560, 900), false);
    h.component.set_sensitive(true);
    h.component
        .set_privacy_error("Unlock your library to save this item.".into());
    assert_golden("item-editor-sensitive-locked-light", &render(&h));
}

#[test]
fn item_editor_long_values_and_the_inline_limit() {
    let h = item((420, 760), false);
    h.component.set_item_title(
        "A very long item title that keeps going well past the width of the field and then some"
            .into(),
    );
    // The app sets `content_large` only with two or more parts, so the pager has a part count.
    h.component.set_content_large(true);
    h.component.set_parts(ModelRc::new(VecModel::from(vec![
        "Supercalifragilisticexpialidocious_Supercalifragilisticexpialidocious_Snippet https://example.com/a/very/long/unbroken/path".into(),
        "second part".into(),
    ])));
    h.component.set_part_index(0);
    h.component.set_content_size("2.4 MB".into());
    h.component.set_content(
        "Supercalifragilisticexpialidocious_Supercalifragilisticexpialidocious_Snippet https://example.com/a/very/long/unbroken/path".into(),
    );
    h.component
        .set_title_error("Titles can't be longer than 200 characters.".into());
    let frame = render(&h);
    let pager = |label: &str| {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(&h.component, label)
            .count()
    };
    assert_eq!(pager("Part 1 of 0"), 0, "a large text always has parts");
    assert!(
        pager("Part 1 of 2") > 0,
        "the pager names the part and the count"
    );
    assert_golden("item-editor-long-light", &frame);
}

/// "More options" open on an item with a trigger: the picture of the Tips card on triggers.
#[test]
fn item_editor_more_options_shows_the_trigger() {
    let h = item((420, 1250), false);
    h.component.set_more_open(true);
    h.component.set_item_title("Email signature".into());
    h.component.set_trigger(";sig".into());
    h.component.set_trigger_case_index(1);
    assert_golden("item-editor-trigger-light", &render(&h));
}

/// The Text tools open on a Code item with line numbers on, a search that matches, and an undo step.
#[test]
fn item_editor_text_tools_open_with_line_numbers() {
    let h = item((420, 1250), false);
    h.component.set_kind_index(1);
    h.component.set_item_title("Retry helper".into());
    // Retry helper carries the tag sql, not billing.
    let mut tags = fixture::tag_entries();
    tags[0].checked = false;
    tags[2].checked = true;
    h.component.set_tags(fixture::tag_model(tags));
    h.component.set_content(
        "fn retry<T>(f: impl Fn() -> T) -> T {\n    let mut last = f();\n    for _ in 1..3 {\n        last = f();\n    }\n    last\n}\n".into(),
    );
    h.component.on_numbered(|text, first| {
        (first..=first + i32::try_from(text.matches('\n').count()).unwrap())
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n")
            .into()
    });
    h.component.on_match_count(|text, find, _, _, _| {
        i32::try_from(text.matches(find.as_str()).count()).unwrap_or(0)
    });
    h.component.set_tools_open(true);
    h.component.set_line_numbers(true);
    h.component.set_find_text("last".into());
    h.component.set_replace_text("result".into());
    h.component.set_has_backup(true);
    assert_golden("item-editor-text-tools-light", &render(&h));
}

/// "Ask each time" with a word selected that is in the text twice, and its notice after the change.
#[test]
fn item_editor_ask_each_time_bar_and_notice() {
    let asking = |dark| {
        let h = item(ITEM, dark);
        let e = &h.component;
        e.set_content("Hi Sarah,\nyour order is on its way.\nBye Sarah".into());
        e.on_ask_word(|_, _, _, _| "Sarah".into());
        e.on_ask_places(|_, _, _, _| 2);
        e.on_ask_requested(|_, _, _, _, _, _| 0);
        e.invoke_mark_clean();
        e.invoke_open_ask();
        h.settle();
        e.invoke_place_selection(3, 8);
        h.settle();
        e.set_ask_name("Customer".into());
        h
    };
    assert_golden("item-editor-ask-dark", &render(&asking(true)));
    let h = asking(false);
    assert_golden("item-editor-ask-light", &render(&h));
    let e = &h.component;
    let asked = "Hi {field:Customer|Sarah},\nyour order is on its way.\nBye {field:Customer}";
    // "Sarah" stays as the suggested answer: ticked, so the notice says it too.
    e.set_ask_fill_in(true);
    e.set_content(asked.into());
    e.invoke_place_selection(0, 0);
    e.invoke_ask();
    h.settle();
    h.advance(std::time::Duration::from_secs(1));
    assert_golden("item-editor-asked-light", &render(&h));
}

/// A template made from items: its questions with a box for each name and what the items have there; one name taken.
#[test]
fn item_editor_questions_of_a_template_made_from_items() {
    let learned = |size, dark| {
        let h = item(size, dark);
        let e = &h.component;
        let question = |name: &str, typed: &str, examples: &str, problem| LearnedQuestion {
            name: name.into(),
            typed: typed.into(),
            examples: examples.into(),
            problem,
            gone: false,
        };
        e.set_kind_index(3);
        e.set_learned(true);
        e.set_content("Hi {field:Name}, order {field:Order}. {field:Blank 1}".into());
        e.set_learned_questions(ModelRc::new(VecModel::from(vec![
            question("Name", "Name", "Ana · Ben · Chloe", 0),
            question("Order", "Order", "4417 · 5120 · 6033", 0),
            question("Blank 1", "Order", "see you soon · until Monday, then", 2),
        ])));
        e.invoke_focus_questions();
        h
    };
    assert_golden(
        "item-editor-questions-light",
        &render(&learned(ITEM, false)),
    );
    assert_golden("item-editor-questions-dark", &render(&learned(ITEM, true)));
    let h = learned((420, 1600), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    assert_golden("item-editor-questions-narrow-scale-light", &render(&h));
}

#[test]
fn item_editor_at_225_percent_text_size() {
    let h = item((1100, 1500), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    assert_golden("item-editor-scale-light", &render(&h));
}

#[test]
fn item_editor_template_placeholders_at_420px_and_225_percent_text_size() {
    // The placeholder grid under pressure: the chip column is capped, so the help text wraps instead of leaving the window.
    let h = item((420, 2600), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.set_kind_index(3);
    h.component.set_content("Due on {date}.".into());
    assert_golden("item-editor-template-narrow-scale-light", &render(&h));
}

/// Owner: "are the template fill ins meant to be semi transparent? theyre a little hard to read when there's text
/// behind". Typing `{` in the template text opens the placeholder suggestions over the help list below the field: the
/// popup is a solid surface (`bg.overlay`, the highlighted row `bg.overlay-hover`), whatever is behind it.
#[test]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    reason = "pixel positions inside a window of a few hundred pixels; one case table, one loop"
)]
fn the_placeholder_suggestions_are_a_solid_surface_over_the_help_text() {
    use i_slint_backend_testing::{AccessibleRole, ElementQuery};
    const ROWS: usize = 7;
    // (dark, high contrast, text scale, overlay, overlay-hover): the colours from design/tokens/palette.json; in high
    // contrast both are the system window colour, read back from `SystemLook`. Goldens only for the plain looks.
    let looks = [
        (
            false,
            false,
            1.0,
            Some([0xFB, 0xFA, 0xF7]),
            Some([0xEB, 0xE9, 0xE7]),
        ),
        (
            true,
            false,
            1.0,
            Some([0x20, 0x1E, 0x1B]),
            Some([0x2D, 0x2B, 0x28]),
        ),
        (
            false,
            false,
            2.25,
            Some([0xFB, 0xFA, 0xF7]),
            Some([0xEB, 0xE9, 0xE7]),
        ),
        (
            true,
            false,
            2.25,
            Some([0x20, 0x1E, 0x1B]),
            Some([0x2D, 0x2B, 0x28]),
        ),
        (false, true, 1.0, None, None),
        (false, true, 2.25, None, None),
    ];
    for (dark, hc, scale, overlay, hover) in looks {
        // Large text is given a tall window, as in the other 225% tests: the list is clipped by the scroll area, not
        // see-through, where the window has no room for it.
        let setup = |c: &ItemEditor| {
            let look = c.global::<SystemLook<'_>>();
            look.set_text_scale(scale);
            look.set_high_contrast(hc);
            c.set_kind_index(3);
            c.set_content("Hi ".into());
            c.on_autocomplete_query(|_, _| {
                ModelRc::new(VecModel::from((0..).take(ROWS).collect::<Vec<i32>>()))
            });
        };
        let h = if scale > 1.0 {
            let h = item((1100, 1500), dark);
            setup(&h.component);
            h
        } else {
            item_fit(ITEM.0, dark, setup)
        };
        let window_colour = h.component.global::<SystemLook<'_>>().get_hc_window();
        let (overlay, hover) = if let (Some(o), Some(h)) = (overlay, hover) {
            (o, h)
        } else {
            let c = [
                window_colour.red(),
                window_colour.green(),
                window_colour.blue(),
            ];
            (c, c)
        };
        let _ = render(&h);
        h.component.invoke_place_caret(3);
        type_text(h.component.window(), "{");
        let frame = render(&h);
        let popup = ElementQuery::from_root(&h.component)
            .match_accessible_role(AccessibleRole::List)
            .find_all()
            .into_iter()
            .find(|e| e.accessible_label().as_deref() == Some("Placeholders"))
            .expect("the suggestion list is open");
        let (pos, size) = (popup.absolute_position(), popup.size());
        // The rows themselves (not a guess from the popup's height: the padding and row height scale with the text).
        let mut rows: Vec<_> = ElementQuery::from_root(&h.component)
            .match_accessible_role(AccessibleRole::ListItem)
            .find_all()
            .into_iter()
            .map(|e| (e.absolute_position(), e.size()))
            .filter(|(p, _)| p.y >= pos.y && p.y < pos.y + size.height)
            .collect();
        rows.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        assert_eq!(
            rows.len(),
            ROWS,
            "every suggestion is a row of the open list"
        );
        let name = format!(
            "{}{}{}",
            if dark { "dark" } else { "light" },
            if hc { "-hc" } else { "" },
            if scale > 1.0 { "-scaled" } else { "" }
        );
        // The strip at the right end of every row (past the label, inside the 8px row padding, clear of the 2px ring)
        // over the row's whole height: nothing is drawn there but the row itself, so the help text under the popup would
        // show here if the popup let it through, or were painted over by it.
        for (i, (row_pos, row_size)) in rows.iter().enumerate() {
            let right = row_pos.x + row_size.width;
            for y in ((row_pos.y + 3.0) as u32)..((row_pos.y + row_size.height - 3.0) as u32) {
                for x in ((right - 8.0) as u32)..((right - 3.0) as u32) {
                    let p = frame.pixel(x, y);
                    assert!(
                        p == overlay || p == hover,
                        "{name}: row {i} at ({x}, {y}) is {p:?}, not the popup surface {overlay:?}/{hover:?}"
                    );
                }
            }
        }
        if !hc && scale <= 1.0 {
            assert_golden(
                &format!("item-editor-placeholder-suggestions-{name}"),
                &frame,
            );
        }
    }
}

/// The footer buttons (by their accessible label) as (left, top, right, bottom) in window pixels.
fn footer_buttons(
    h: &Harness<ItemEditor>,
    labels: &[&str],
    scale: f32,
) -> Vec<(String, (f32, f32, f32, f32))> {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    labels
        .iter()
        .map(|label| {
            let found: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, label)
                .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
                .collect();
            let e = found.last().unwrap_or_else(|| panic!("no button {label}"));
            let (p, size) = (e.absolute_position(), e.size());
            (
                (*label).to_string(),
                (
                    p.x * scale,
                    p.y * scale,
                    (p.x + size.width) * scale,
                    (p.y + size.height) * scale,
                ),
            )
        })
        .collect()
}

#[test]
fn the_editor_footer_reflows_at_420px_and_225_percent_text_size() {
    let h = item((420, 2600), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.set_is_new(false);
    let _ = render(&h);
    let boxes = footer_buttons(&h, &["Move to Trash", "Cancel", "Save"], 1.0);
    for (name, b) in &boxes {
        assert!(
            b.0 >= 0.0 && b.2 <= 420.0,
            "{name} leaves the window: {b:?}"
        );
    }
    for (i, (an, a)) in boxes.iter().enumerate() {
        for (bn, b) in &boxes[i + 1..] {
            let apart = a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1;
            assert!(apart, "{an} overlaps {bn}: {a:?} {b:?}");
        }
    }
    assert!(
        boxes[0].1.3 <= boxes[1].1.1,
        "Trash is on its own row above Cancel"
    );
}

#[test]
fn item_editor_asks_before_discarding_and_scrolls_to_the_focus() {
    let h = item(ITEM, false);
    let _ = render(&h);
    h.component.invoke_focus_title();
    type_text(h.component.window(), "!");
    press(h.component.window(), &key(Key::Escape));
    assert!(
        h.component.get_discard_open(),
        "Esc with unsaved changes asks first"
    );
    let f = render(&h);
    assert_golden("item-editor-discard-light", &f);
    // The 40% scrim covers the whole window, corners included.
    for (x, y) in [
        (2, 2),
        (ITEM.0 - 3, 2),
        (2, ITEM.1 - 3),
        (ITEM.0 - 3, ITEM.1 - 3),
    ] {
        let p = f.pixel(x, y);
        assert!(
            p[0] < APP_LIGHT[0] - 40 && p[1] < APP_LIGHT[1] - 40,
            "scrim at ({x}, {y}) is {p:?}, expected darker than the page"
        );
    }
}

/// The item editor's text box is the third surface that holds an item's whole text: past its 14 lines it draws the
/// overlay scrollbar's thumb, and `PgDn` / `PgUp` / `Ctrl+End` / `Ctrl+Home` move the caret and scroll the text with it.
#[allow(
    clippy::many_single_char_names,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "pixel arithmetic: the field's position and size, the frame and a pixel column read best short; positions are small and non-negative"
)]
#[test]
fn a_long_item_text_in_the_editor_shows_a_scrollbar_and_scrolls_by_key() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    use slint::platform::{PointerEventButton, WindowEvent};
    let lines = "Line number\n".repeat(200);
    let short = item(ITEM, false);
    let short_frame = render(&short);
    let h = item(ITEM, false);
    h.component.set_content(lines.trim_end().into());
    h.component.invoke_mark_clean();
    let f = render(&h);
    let field = |h: &Harness<ItemEditor>| {
        ElementHandle::find_by_accessible_label(&h.component, "Content")
            .find(|e| e.accessible_role() == Some(AccessibleRole::TextInput))
            .expect("the content field")
    };
    let field_of = |h: &Harness<ItemEditor>| {
        let e = field(h);
        (e.absolute_position(), e.size())
    };
    let (p0, s0) = field_of(&short);
    let (p, s) = field_of(&h);
    assert!(
        s.height < 500.0,
        "the field stops at its 14 lines, not the whole text: {s:?}"
    );
    // The thumb (3 px wide, a few px in from the field's right edge) is drawn; the short text has none.
    let diff: usize = (0_u8..24)
        .map(|k| {
            let x = (p.x + s.width - 24.0 + f32::from(k)) as u32;
            let rows = (s0.height.min(s.height) as u32).saturating_sub(4);
            (0..rows)
                .filter(|dy| {
                    f.pixel(x, p.y as u32 + 2 + dy) != short_frame.pixel(x, p0.y as u32 + 2 + dy)
                })
                .count()
        })
        .sum();
    assert!(
        diff > 20,
        "no scrollbar thumb in the item editor's text box: {diff} px"
    );
    // Focus the field with a click, then drive it by key.
    let at = slint::LogicalPosition::new(p.x + 40.0, p.y + 20.0);
    let w = h.component.window();
    w.dispatch_event(WindowEvent::PointerMoved { position: at });
    w.dispatch_event(WindowEvent::PointerPressed {
        position: at,
        button: PointerEventButton::Left,
    });
    w.dispatch_event(WindowEvent::PointerReleased {
        position: at,
        button: PointerEventButton::Left,
    });
    h.settle();
    // Where the thumb is: the first and last rows of the gutter that are not the field's background.
    let bg = short_frame.pixel((p0.x + s0.width - 24.0) as u32, p0.y as u32 + 20);
    let thumb = |f: &Frame| {
        let rows: Vec<u32> = (p.y as u32 + 2..(p.y + s.height) as u32 - 2)
            .filter(|y| {
                (0_u8..16).any(|k| f.pixel((p.x + s.width - 24.0 + f32::from(k)) as u32, *y) != bg)
            })
            .collect();
        (
            *rows.first().expect("a thumb"),
            *rows.last().expect("a thumb"),
        )
    };
    let (top0, _) = thumb(&f);
    let key_then = |k: Key, ctrl: bool| {
        if ctrl {
            chord(w, &[Key::Control], &key(k));
        } else {
            press(w, &key(k));
        }
        thumb(&render(&h))
    };
    key_then(Key::PageDown, false);
    // Each PgDn moves the caret a page; the text follows it, so a few presses carry the thumb down.
    let mut page = top0;
    for _ in 0..6 {
        page = key_then(Key::PageDown, false).0;
    }
    assert!(
        page > top0 + 3,
        "PgDn scrolls the text: thumb {top0} -> {page}"
    );
    let (end_top, bottom) = key_then(Key::End, true);
    assert!(
        bottom + 12 >= (p.y + s.height) as u32,
        "Ctrl+End reaches the last line: the thumb ends at {bottom}"
    );
    let (up, _) = key_then(Key::PageUp, false);
    assert!(
        up < end_top,
        "PgUp moves the thumb back up: {end_top} -> {up}"
    );
    let (home, _) = key_then(Key::Home, true);
    assert_eq!(home, top0, "Ctrl+Home returns to the first line");
}

/// The Content field keeps its selection when the keyboard moves to another control, and the text stays where the user
/// scrolled it (selecting scrolls to the caret).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "pixel arithmetic: positions are small and non-negative"
)]
#[test]
fn leaving_a_scrolled_text_with_a_selection_does_not_scroll_it_back() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    use slint::platform::WindowEvent;
    use std::fmt::Write as _;
    let mut lines = String::new();
    for n in 0..200 {
        writeln!(lines, "Line number {n}").expect("a string takes it");
    }
    let h = item(ITEM, false);
    h.component.set_content(lines.trim_end().into());
    // Open from the start, so moving the keyboard to it changes no layout.
    h.component.invoke_open_find();
    h.settle();
    h.component.invoke_place_selection(0, 4);
    let field = ElementHandle::find_by_accessible_label(&h.component, "Content")
        .find(|e| e.accessible_role() == Some(AccessibleRole::TextInput))
        .expect("the content field");
    let (p, s) = (field.absolute_position(), field.size());
    // The text's own pixels: inside the border and the focus ring, left of the scrollbar.
    let text = |f: &Frame| -> Vec<_> {
        (p.y as u32 + 8..(p.y + s.height) as u32 - 8)
            .flat_map(|y| (p.x as u32 + 8..p.x as u32 + 160).map(move |x| (x, y)))
            .map(|(x, y)| f.pixel(x, y))
            .collect()
    };
    let top = text(&render(&h));
    let position = slint::LogicalPosition::new(p.x + 40.0, p.y + 40.0);
    let wheel = |delta_y: f32| {
        h.component
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position,
                delta_x: 0.0,
                delta_y,
            });
    };
    wheel(-400.0);
    let scrolled = text(&render(&h));
    assert!(top != scrolled, "the wheel scrolled the text");
    h.component.invoke_open_find();
    assert!(
        text(&render(&h)) == scrolled,
        "the text stayed where it was"
    );
    wheel(4000.0);
    assert!(
        text(&render(&h)) == top,
        "and the selection is still drawn at the top"
    );
}

#[test]
fn item_editor_footer_is_a_surface_below_the_page() {
    let h = item(ITEM, false);
    let f = render(&h);
    assert_eq!(f.pixel(4, 4), APP_LIGHT, "page background at the top left");
    assert_eq!(
        f.pixel(4, ITEM.1 - 4),
        SURFACE_LIGHT,
        "footer surface at the bottom left"
    );
}

#[test]
fn list_editor_new_existing_error_and_confirmation() {
    let h = Harness::new(ListEditor::new, SMALL.0, SMALL.1);
    h.component.set_is_new(true);
    assert_golden("list-editor-new-light", &render(&h));
    chord(h.component.window(), &[Key::Control], "\n");
    assert_golden("list-editor-new-errors-light", &render(&h));
    drop(h);

    let h = Harness::new(ListEditor::new, SMALL.0, SMALL.1);
    h.component.set_dark(true);
    fixture::list_editor_existing(&h.component);
    h.component
        .set_name_error("A list named Everyday already exists.".into());
    h.component.set_sort_index(1);
    assert_golden("list-editor-existing-dark", &render(&h));
    drop(h);
}

#[test]
fn board_editor_and_the_last_board() {
    // Taller than SMALL: the "More colours…" row would otherwise push the notice this shot is about out of view.
    let h = Harness::new(BoardEditor::new, SMALL.0, SMALL.1 + 40);
    h.component.set_dark(true);
    h.component.set_name("Personal".into());
    h.component.set_can_delete(false);
    h.component
        .set_delete_hint("The last board can't be deleted.".into());
    assert_golden("board-editor-last-dark", &render(&h));
}

#[test]
fn tag_manager_rows_renaming_and_deleting() {
    let h = Harness::new(TagManager::new, 440, 520);
    fixture::tag_manager(&h.component);
    assert_golden("tag-manager-light", &render(&h));
    h.component.set_editing(1);
    h.component.set_rename_text("meetings".into());
    h.component
        .set_rename_error("A tag named meetings already exists.".into());
    assert_golden("tag-manager-rename-light", &render(&h));
    h.component.set_editing(-1);
    h.component.set_delete_index(0);
    assert_golden("tag-manager-delete-light", &render(&h));
    drop(h);

    let h = Harness::new(TagManager::new, 440, 520);
    h.component.set_dark(true);
    h.component.set_tags(ModelRc::new(VecModel::default()));
    assert_golden("tag-manager-empty-dark", &render(&h));
}

#[test]
fn board_manager_rows_and_delete_dialog() {
    let h = Harness::new(BoardManager::new, 560, 420);
    fixture::board_manager(&h.component);
    assert_golden("board-manager-light", &render(&h));
    h.component.set_delete_index(0);
    assert_golden("board-manager-delete-light", &render(&h));
    drop(h);

    let h = Harness::new(BoardManager::new, 560, 420);
    h.component.set_dark(true);
    fixture::board_manager(&h.component);
    assert_golden("board-manager-dark", &render(&h));
}

#[test]
fn settings_page_light_dark_and_scaled() {
    let h = Harness::new(SettingsPage::new, SETTINGS.0, SETTINGS.1);
    fixture::settings(&h.component);
    h.component.set_panel_start_visible_enabled(true); // follows autostart
    assert_golden("settings-light", &render(&h));
    drop(h);

    let h = Harness::new(SettingsPage::new, SETTINGS.0, SETTINGS.1);
    h.component.set_dark(true);
    fixture::settings(&h.component);
    h.component.set_theme_index(2);
    h.component.set_autostart(false);
    h.component.set_panel_start_visible_enabled(false); // follows autostart
    assert_golden("settings-dark", &render(&h));
    drop(h);

    let h = Harness::new(SettingsPage::new, 1200, 1800);
    fixture::settings(&h.component);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.set_panel_start_visible_enabled(true);
    assert_golden("settings-scale-light", &render(&h));
}

/// The rows of `frame` from physical `top` for `height` (the page is rendered whole, tall, and the
/// golden shows the two Panel groups only).
fn rows(frame: &Frame, top: u32, height: u32) -> Frame {
    let row = frame.width as usize * 3;
    let from = top as usize * row;
    Frame {
        width: frame.width,
        height,
        rgb: frame.rgb[from..from + height as usize * row].to_vec(),
    }
}

/// Where the "Panel layout" group starts in the tall render and how tall it and "Opening the
/// Panel" are together.
const PANEL_GROUPS: (u32, u32) = (800, 1480);

#[test]
fn settings_page_panel_layout_and_opening_groups() {
    let h = Harness::new(SettingsPage::new, SETTINGS.0, 2400);
    fixture::settings(&h.component);
    h.component.set_panel_layout_index(1);
    h.component.set_panel_search_index(1);
    h.component.set_panel_open_at_index(2);
    h.component.set_panel_start_visible_enabled(true); // autostart is on in the fixture
    assert_golden(
        "settings-panel-layout-light",
        &rows(&render(&h), PANEL_GROUPS.0, PANEL_GROUPS.1),
    );
    drop(h);

    let h = Harness::new(SettingsPage::new, SETTINGS.0, 2400);
    h.component.set_dark(true);
    fixture::settings(&h.component);
    h.component.set_theme_index(2);
    h.component.set_panel_switcher_index(1);
    h.component.set_tray_click_index(1);
    h.component.set_panel_open_at_enabled(false);
    h.component.set_panel_start_visible_enabled(true);
    h.component.set_panel_start_visible_index(1);
    assert_golden(
        "settings-panel-layout-dark",
        &rows(&render(&h), PANEL_GROUPS.0, PANEL_GROUPS.1),
    );
}

#[test]
fn settings_page_support_backups_data_and_privacy() {
    // Tall enough for every section.
    let h = Harness::new(SettingsPage::new, SETTINGS.0, 2400);
    fixture::settings(&h.component);
    assert_golden("settings-full-light", &render(&h));
    drop(h);

    let h = Harness::new(SettingsPage::new, SETTINGS.0, 2400);
    h.component.set_dark(true);
    fixture::settings(&h.component);
    h.component.set_erase_open(true);
    h.component.set_toast_text("Backed up".into());
    h.component.set_toast_kind(snipdeck_ui::ToastKind::Success);
    assert_golden("settings-full-erase-dark", &render(&h));
    drop(h);

    let h = Harness::new(SettingsPage::new, SETTINGS.0, 2400);
    fixture::settings(&h.component);
    h.component.set_has_data_folder(false);
    h.component.set_backups(ModelRc::new(VecModel::default()));
    assert_golden("settings-demo-light", &render(&h));
}

/// The sections under Privacy (backups, export, import, erase): the 2400 px shots above end before them.
const LOWER_GROUPS: (u32, u32) = (2300, 1800);

#[test]
fn settings_page_lower_sections() {
    let h = Harness::new(
        SettingsPage::new,
        SETTINGS.0,
        LOWER_GROUPS.0 + LOWER_GROUPS.1,
    );
    fixture::settings(&h.component);
    assert_golden(
        "settings-lower-light",
        &rows(&render(&h), LOWER_GROUPS.0, LOWER_GROUPS.1),
    );
}

#[test]
fn settings_page_conflict_empty_and_narrow() {
    let h = Harness::new(SettingsPage::new, 420, 900);
    fixture::settings(&h.component);
    let mut hotkeys = fixture::hotkeys();
    hotkeys[1].conflict = "Another program already uses Ctrl+Shift+Space.".into();
    h.component
        .set_hotkeys(ModelRc::new(VecModel::from(hotkeys)));
    h.component
        .set_paste_rules(ModelRc::new(VecModel::default()));
    h.component
        .set_paste_rule_error("keepass.exe is already in the list.".into());
    assert_golden("settings-conflict-narrow-light", &render(&h));
}

/// Hotkey health: one shortcut waiting for the "press it now" test, one heard, one that failed with
/// its one-click alternatives (Settings and the welcome tour's shortcuts step).
fn health_hotkeys() -> Vec<snipdeck_ui::HotkeySetting> {
    let mut hotkeys = fixture::hotkeys();
    hotkeys[0].state = 4;
    hotkeys[1].state = 5;
    hotkeys[2].state = 2;
    hotkeys[2].conflict = "Another program already uses Ctrl+Shift+2.".into();
    hotkeys[2].alternatives = ModelRc::new(VecModel::from(vec![
        "Ctrl+Shift+G".into(),
        "Ctrl+Shift+H".into(),
        "Ctrl+Shift+F9".into(),
    ]));
    hotkeys
}

#[test]
fn hotkey_health_in_settings_and_the_welcome_tour() {
    let h = Harness::new(SettingsPage::new, SETTINGS.0, SETTINGS.1);
    fixture::settings(&h.component);
    h.component
        .set_hotkeys(ModelRc::new(VecModel::from(health_hotkeys())));
    assert_golden("settings-hotkey-health-light", &render(&h));
    let h = Harness::new(OnboardingWindow::new, ONBOARDING.0, ONBOARDING.1);
    fixture::onboarding(&h.component, 1);
    h.component
        .set_hotkeys(ModelRc::new(VecModel::from(health_hotkeys())));
    assert_golden("onboarding-shortcuts-health-light", &render(&h));
}

#[test]
fn settings_search_filters_rows_and_hides_empty_sections() {
    use slint::Global;
    for (query, dark, name) in [
        ("tray", false, "settings-search-tray-light"),
        ("zzzz", false, "settings-search-none-light"),
        // The optional Support section (it sits at the very end of the page).
        ("donate", false, "settings-search-support-light"),
        ("donate", true, "settings-search-support-dark"),
    ] {
        let h = Harness::new(SettingsPage::new, SETTINGS.0, SETTINGS.1);
        h.component.set_dark(dark);
        fixture::settings(&h.component);
        snipdeck_ui::SettingsFilter::get(&h.component)
            .on_matches(|text, query| text.to_lowercase().contains(&query.to_lowercase()));
        snipdeck_ui::SettingsFilter::get(&h.component).set_query(query.into());
        assert_golden(name, &render(&h));
    }
}

/// The label and description of the control that has the keyboard focus (the first accessible item at or above it).
fn focus_label_and_description<C: ComponentHandle>(h: &Harness<C>) -> (String, String) {
    use i_slint_core::{
        accessibility::AccessibleStringProperty,
        item_tree::{ItemRc, ParentItemTraversalMode},
        window::WindowInner,
    };
    let mut cur: Option<ItemRc> = WindowInner::from_pub(h.component.window())
        .focus_item
        .borrow()
        .upgrade();
    while let Some(i) = cur {
        if i.is_accessible() {
            let get = |p| {
                i.accessible_string_property(p)
                    .unwrap_or_default()
                    .to_string()
            };
            return (
                get(AccessibleStringProperty::Label),
                get(AccessibleStringProperty::Description),
            );
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    (String::new(), String::new())
}

#[test]
fn settings_page_recording_a_shortcut() {
    let h = Harness::new(SettingsPage::new, SETTINGS.0, SETTINGS.1);
    fixture::settings(&h.component);
    let _ = render(&h);
    // The page opens with the focus in "Search settings" and the Shortcuts section's Reset button comes before the
    // first recorder: Tab on to the recorder rather than counting stops, then start recording with Enter.
    let first = "Show or hide the Panel";
    for _ in 0..12 {
        if focus_label_and_description(&h).0 == first {
            break;
        }
        press(h.component.window(), &key(Key::Tab));
    }
    assert_eq!(
        focus_label_and_description(&h).0,
        first,
        "Tab reaches the first shortcut recorder"
    );
    press(h.component.window(), "\n");
    assert_eq!(
        focus_label_and_description(&h),
        (first.to_string(), "Press the new shortcut".to_string()),
        "Enter on the recorder starts recording"
    );
    assert_golden("settings-recording-light", &render(&h));
}

/// The welcome tour: every step light, and the first step dark. Goldens are generated by the owner
/// (`UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test editors`), then looked at.
#[test]
fn onboarding_each_step_light_and_the_welcome_dark() {
    for (step, name) in [
        "onboarding-welcome-light",
        "onboarding-shortcuts-light",
        "onboarding-panel-light",
        "onboarding-startup-light",
    ]
    .into_iter()
    .enumerate()
    {
        let h = Harness::new(OnboardingWindow::new, ONBOARDING.0, ONBOARDING.1);
        fixture::onboarding(&h.component, i32::try_from(step).expect("step"));
        assert_golden(name, &render(&h));
    }
    let h = Harness::new(OnboardingWindow::new, ONBOARDING.0, ONBOARDING.1);
    h.component.set_dark(true);
    fixture::onboarding(&h.component, 0);
    assert_golden("onboarding-welcome-dark", &render(&h));
}

#[test]
fn form_controls_in_every_state() {
    use snipdeck_ui::FormControlsGallery;
    let h = Harness::new(FormControlsGallery::new, 520, 760);
    assert_golden("formctl-light", &render(&h));
    h.component.invoke_focus_seg();
    assert_golden("formctl-focus-segmented-light", &render(&h));
    h.component.invoke_focus_num();
    assert_golden("formctl-focus-stepper-light", &render(&h));
    h.component.invoke_focus_sel();
    h.component.set_sel_open(true);
    assert_golden("formctl-select-open-light", &render(&h));
    drop(h);

    let h = Harness::new(FormControlsGallery::new, 520, 760);
    h.component.set_dark(true);
    h.component.set_sel(3);
    h.component.set_num(480);
    assert_golden("formctl-dark", &render(&h));
    h.component.set_sel_open(true);
    h.component.invoke_focus_sel();
    assert_golden("formctl-select-open-dark", &render(&h));
}

#[test]
fn help_troubleshoot_with_a_failing_row_light_and_dark() {
    let h = Harness::new(HelpWindow::new, HELP.0, HELP.1);
    fixture::help(&h.component);
    assert_golden("help-troubleshoot-light", &render(&h));
    drop(h);

    let h = Harness::new(HelpWindow::new, HELP.0, HELP.1);
    h.component.set_dark(true);
    fixture::help(&h.component);
    assert_golden("help-troubleshoot-dark", &render(&h));
}

#[test]
fn help_about_light_and_dark() {
    let h = Harness::new(HelpWindow::new, HELP.0, HELP.1);
    fixture::help(&h.component);
    h.component.set_tab(1);
    assert_golden("help-about-light", &render(&h));
    drop(h);

    let h = Harness::new(HelpWindow::new, HELP.0, HELP.1);
    h.component.set_dark(true);
    fixture::help(&h.component);
    h.component.set_tab(1);
    assert_golden("help-about-dark", &render(&h));
}

/// The Tips tab: twelve cards (title, two lines, a picture, "Try it") in a scrolling list. The first
/// four show at the Help window's opening size.
#[test]
fn help_tips_light_and_dark() {
    let h = Harness::new(HelpWindow::new, HELP.0, HELP.1);
    fixture::help(&h.component);
    fixture::tips(&h.component);
    h.component.set_tab(3);
    assert_golden("help-tips-light", &render(&h));
    drop(h);

    let h = Harness::new(HelpWindow::new, HELP.0, HELP.1);
    h.component.set_dark(true);
    fixture::help(&h.component);
    fixture::tips(&h.component);
    h.component.set_tab(3);
    assert_golden("help-tips-dark", &render(&h));
}

/// Every tip picture (`TipArt`, one per card), on a window tall enough to show all twelve cards.
#[test]
fn help_tips_show_every_picture() {
    let h = Harness::new(HelpWindow::new, 420, 3600);
    fixture::help(&h.component);
    fixture::tips(&h.component);
    h.component.set_tab(3);
    assert_golden("help-tips-all-light", &render(&h));
}

/// The Tips tab at the Help window's smallest size: the cards keep their picture and button and the
/// list scrolls.
#[test]
fn help_tips_at_the_minimum_size() {
    let h = Harness::new(HelpWindow::new, 420, 360);
    fixture::help(&h.component);
    fixture::tips(&h.component);
    h.component.set_tab(3);
    assert_golden("help-tips-min-light", &render(&h));
}
