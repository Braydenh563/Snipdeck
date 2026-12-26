//! Screenshots of a custom colour (SPEC 5.4) through the app's own palette code: the Panel's list tab, the Main
//! window's sidebar, the list editor's swatch and its picker, light and dark.
//!
//! Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-app --test any_colour_golden`, then look at every PNG.

use i_slint_backend_testing::{AccessibleRole, ElementQuery};
use slint::{ModelRc, VecModel};
use snipdeck_app::{hues, palette};
use snipdeck_core::Colour;
use snipdeck_ui::{
    ListEditor, MainWindow, PanelWindow,
    testing::{Harness, assert_golden},
};

#[allow(dead_code, reason = "shared with the UI crate's tests")]
#[path = "../../snipdeck-ui/tests/support/panel_fixture.rs"]
mod panel_fixture;

#[allow(dead_code, reason = "shared with the UI crate's tests")]
#[path = "../../snipdeck-ui/tests/support/main_fixture.rs"]
mod main_fixture;

// A pale yellow: the swatch shows it as chosen, and a thin mark on the light theme has to be darkened.
const PALE: Colour = Colour::Custom([0xf5, 0xe6, 0x63]);
// A blue that is none of the named ones.
const BLUE: Colour = Colour::Custom([0x1d, 0x3f, 0xc4]);

const LOOKS: [(bool, &str); 2] = [(false, "light"), (true, "dark")];

#[test]
fn a_custom_colour_on_the_list_tab() {
    for (dark, look) in LOOKS {
        for (colour, name) in [(PALE, "pale"), (BLUE, "blue")] {
            let h = Harness::new(PanelWindow::new, 380, 560);
            h.component.set_dark(dark);
            panel_fixture::populate(&h.component);
            let mut tabs = panel_fixture::tabs();
            tabs[0].accent = palette::list_color(Some(colour), dark);
            h.component.set_tabs(ModelRc::new(VecModel::from(tabs)));
            assert_golden(
                &format!("any-colour-tab-{name}-{look}"),
                &h.render_settled(),
            );
        }
    }
}

#[test]
fn a_custom_colour_in_the_sidebar() {
    for (dark, look) in LOOKS {
        let h = Harness::new(MainWindow::new, 1000, 640);
        h.component.set_dark(dark);
        let _ = main_fixture::populate(&h.component);
        let mut lists = main_fixture::lists();
        lists[0].color = palette::list_icon_tint(Some(PALE), dark);
        lists[1].color = palette::list_icon_tint(Some(BLUE), dark);
        h.component.set_lists(ModelRc::new(VecModel::from(lists)));
        assert_golden(&format!("any-colour-sidebar-{look}"), &h.render_settled());
    }
}

#[test]
fn a_custom_colour_in_the_list_editor_and_its_picker() {
    for (dark, look) in LOOKS {
        let h = Harness::new(ListEditor::new, 460, 620);
        hues::attach(&h.component);
        h.component.set_dark(dark);
        h.component.set_name("Everyday".into());
        h.component.set_accent(hues::index(Some(PALE)));
        assert_golden(&format!("any-colour-swatch-{look}"), &h.render_settled());

        let more: Vec<_> = ElementQuery::from_root(&h.component)
            .match_descendants()
            .match_accessible_role(AccessibleRole::Button)
            .match_predicate(|e| e.accessible_label().is_some_and(|l| l == "More colours…"))
            .find_all();
        assert_eq!(more.len(), 1);
        more[0].invoke_accessible_default_action();
        assert_golden(&format!("any-colour-picker-{look}"), &h.render_settled());
    }
}
