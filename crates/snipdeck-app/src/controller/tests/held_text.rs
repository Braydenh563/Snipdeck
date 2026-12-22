//! Sensitive text a lock takes off the screen: every lock takes it from the editor and from the
//! quick-add boxes, only memory holds it, it comes back after the unlock, and no way to quit
//! loses it without asking.

use super::undo_lock::{editor_text, message, set_password, unlock, with_keys};
use super::*;
use crate::{
    commands::Command,
    controller::{QuickText, QuitQuestion},
    item_editor::Origin,
};
use std::{cell::RefCell, rc::Rc};

const SECRET: &str = "quick-secret-41";

type QuickField = Rc<RefCell<Option<QuickText>>>;

/// Gives the window of `origin` a quick-add box with Sensitive on that holds `text`.
fn quick_box(w: &mut World, origin: Origin, text: &str) -> QuickField {
    let field = Rc::new(RefCell::new(Some(QuickText {
        text: text.to_owned(),
        title: "Quick".to_owned(),
        kind: ItemKind::Code,
    })));
    let taken = Rc::clone(&field);
    w.ctl
        .set_quick_box(origin, Rc::new(move || taken.borrow_mut().take()));
    field
}

fn locked_world() -> World {
    let mut w = with_keys(world());
    set_password(&mut w);
    w
}

/// Types `text` as a new sensitive item in the full editor.
fn type_new_secret(w: &mut World, text: &str) {
    w.ctl.open_new_item_with(Origin::Main, text, "", None, true);
    assert_eq!(editor_text(w).as_deref(), Some(text));
}

/// Picks `entry` in the Panel's menu.
fn choose(w: &mut World, entry: AppMenuEntry) -> Vec<Effect> {
    let row = APP_MENU.iter().position(|e| *e == entry).expect("in menu");
    w.ctl.open_app_menu();
    w.ctl.choose_app_menu(row)
}

/// A way to lock or to quit, with its name.
type Route<T> = (&'static str, fn(&mut World) -> T);

/// Every way the user or Windows locks the library.
fn lock_routes() -> [Route<()>; 5] {
    [
        ("Win+L, sleep, the lock mark", |w| w.ctl.lock_now()),
        ("idle", |w| {
            w.clock.set(w.clock.now() + Duration::from_mins(16));
            assert!(w.ctl.lock_if_idle());
        }),
        ("tray", |w| {
            w.ctl.on_tray(TrayEvent::Lock);
        }),
        ("command", |w| w.ctl.run_command(Command::Lock, 0)),
        ("Panel menu", |w| {
            choose(w, AppMenuEntry::LockNow);
        }),
    ]
}

#[test]
fn every_lock_empties_a_sensitive_quick_box_and_the_unlock_brings_its_text_back() {
    for (route, lock) in lock_routes() {
        for origin in [Origin::Main, Origin::Panel] {
            let mut w = locked_world();
            let field = quick_box(&mut w, origin, SECRET);
            lock(&mut w);
            assert!(w.ctl.library_locked(), "{route}");
            assert!(field.borrow().is_none(), "{route}: the box is emptied");
            assert!(w.ctl.item_editor_view().is_none(), "{route}");
            assert_eq!(message(&w), ToastMessage::LockedEditorKept, "{route}");
            assert!(
                w.ctl
                    .parked_sensitive
                    .iter()
                    .all(|p| p.sealed_without(SECRET)),
                "{route}: held sealed"
            );
            unlock(&mut w);
            let view = w.ctl.item_editor_view().expect("the text is back");
            assert_eq!(view.fields.content, SECRET, "{route}");
            assert_eq!(view.fields.title, "Quick", "{route}");
            assert_eq!(view.fields.kind, ItemKind::Code, "{route}");
            assert!(view.fields.sensitive, "{route}");
        }
    }
}

#[test]
fn the_editor_and_both_boxes_all_come_back_one_after_the_other() {
    let mut w = locked_world();
    type_new_secret(&mut w, "in the editor");
    quick_box(&mut w, Origin::Main, "in Main");
    quick_box(&mut w, Origin::Panel, "in the Panel");
    w.ctl.lock_now();
    unlock(&mut w);
    for text in ["in the editor", "in Main", "in the Panel"] {
        assert_eq!(editor_text(&w).as_deref(), Some(text));
        w.ctl.item_editor_cancel();
    }
    assert!(w.ctl.item_editor_view().is_none());
}

#[test]
fn a_second_lock_keeps_what_was_typed_while_locked() {
    for (route, lock) in lock_routes() {
        if route == "idle" {
            // A locked library has no idle lock.
            continue;
        }
        let mut w = locked_world();
        w.ctl.lock_now();
        type_new_secret(&mut w, SECRET);
        lock(&mut w);
        assert!(
            w.ctl.item_editor_view().is_none(),
            "{route}: off the screen"
        );
        assert_eq!(message(&w), ToastMessage::LockedEditorKept, "{route}");
        // A third one changes nothing either.
        lock(&mut w);
        unlock(&mut w);
        assert_eq!(editor_text(&w).as_deref(), Some(SECRET), "{route}");
    }
}

#[test]
fn text_typed_while_locked_is_sealed_by_the_next_lock_that_has_a_key() {
    let mut w = locked_world();
    w.ctl.lock_now();
    type_new_secret(&mut w, SECRET);
    w.ctl.lock_now();
    w.ctl.open_new_item(Origin::Main);
    unlock(&mut w);
    w.ctl.lock_now();
    assert_eq!(w.ctl.parked_sensitive.len(), 1);
    assert!(w.ctl.parked_sensitive[0].sealed_without(SECRET));
}

/// Every way to quit that the user can still answer. No tray icon, so closing a window ends the app.
fn quit_routes() -> [Route<Vec<Effect>>; 5] {
    [
        ("tray, --quit", |w| w.ctl.on_tray(TrayEvent::Quit)),
        ("command", |w| {
            w.ctl.run_command(Command::Quit, 0);
            w.ctl.take_pending()
        }),
        ("Panel menu", |w| choose(w, AppMenuEntry::Quit)),
        ("the Panel's X", |w| w.ctl.close()),
        ("Main's X", |w| {
            w.ctl.hide();
            match w.ctl.close_main() {
                Closing::Quit => vec![Effect::Quit],
                _ => w.ctl.take_pending(),
            }
        }),
    ]
}

#[test]
fn every_quit_asks_while_sensitive_text_is_held() {
    for (route, quit) in quit_routes() {
        let mut w = locked_world();
        assert_eq!(quit(&mut w), [Effect::Quit], "{route}: nothing held");

        let mut w = locked_world();
        type_new_secret(&mut w, SECRET);
        w.ctl.lock_now();
        w.ctl.take_pending();
        assert_eq!(quit(&mut w), [Effect::OpenUnlock], "{route}");
        assert_eq!(w.ctl.quit_question(), QuitQuestion::Locked, "{route}");
        // Go back: nothing is lost and nothing quits.
        w.ctl.cancel_unlock();
        assert_eq!(w.ctl.quit_question(), QuitQuestion::None, "{route}");
        assert_eq!(w.ctl.take_pending(), [], "{route}");
        // Asked again, and unlocked: the text is back.
        assert_eq!(quit(&mut w), [Effect::OpenUnlock], "{route}");
        unlock(&mut w);
        assert_eq!(editor_text(&w).as_deref(), Some(SECRET), "{route}");
        assert!(!w.ctl.unlock_prompt_open(), "{route}");
        assert!(!w.ctl.take_pending().contains(&Effect::Quit), "{route}");
    }
}

#[test]
fn quit_and_lose_it_wipes_what_is_held_and_quits() {
    let mut w = locked_world();
    type_new_secret(&mut w, SECRET);
    w.ctl.lock_now();
    w.ctl.take_pending();
    w.ctl.quit_anyway();
    assert_eq!(w.ctl.take_pending(), [], "nothing was asked");
    w.ctl.on_tray(TrayEvent::Quit);
    w.ctl.quit_anyway();
    assert_eq!(w.ctl.take_pending(), [Effect::Quit]);
    assert!(w.ctl.parked_sensitive.is_empty());
}

#[test]
fn text_that_waits_behind_an_open_editor_is_asked_about_without_a_password() {
    let mut w = locked_world();
    type_new_secret(&mut w, SECRET);
    w.ctl.lock_now();
    w.ctl.open_new_item(Origin::Main);
    unlock(&mut w);
    assert_eq!(w.ctl.on_tray(TrayEvent::Quit), [Effect::OpenUnlock]);
    assert_eq!(w.ctl.quit_question(), QuitQuestion::Waiting);
    // The open editor closes, the text is back: the question goes by itself.
    w.ctl.item_editor_cancel();
    assert_eq!(editor_text(&w).as_deref(), Some(SECRET));
    assert!(!w.ctl.unlock_prompt_open());
}

#[test]
fn windows_shutting_down_is_not_asked_anything() {
    let mut w = locked_world();
    type_new_secret(&mut w, SECRET);
    w.ctl.lock_now();
    w.ctl.take_pending();
    assert_eq!(w.ctl.on_tray(TrayEvent::SessionEnding), []);
    assert_eq!(w.ctl.take_pending(), []);
    assert!(!w.ctl.unlock_prompt_open());
}

/// The fields the editor's window shows, which the controller has not been told of yet.
fn window_shows(w: &mut World, text: &str, sensitive: bool) {
    let mut fields = w.ctl.item_editor_view().expect("editor").fields;
    fields.content = text.to_owned();
    fields.sensitive = sensitive;
    w.ctl
        .set_editor_text_source(Box::new(move || Some(fields.clone())));
}

#[test]
fn a_lock_right_after_the_sensitive_switch_takes_the_editor_too() {
    let mut w = locked_world();
    w.ctl.open_new_item(Origin::Main);
    window_shows(&mut w, SECRET, true);
    w.ctl.lock_now();
    assert_eq!(editor_text(&w), None, "closed");
    unlock(&mut w);
    assert_eq!(editor_text(&w).as_deref(), Some(SECRET));
}

#[test]
fn every_quit_stops_at_an_editor_with_unsaved_sensitive_text() {
    for (route, quit) in quit_routes() {
        let mut w = locked_world();
        w.ctl.open_new_item(Origin::Main);
        window_shows(&mut w, SECRET, true);
        assert_eq!(quit(&mut w), [], "{route}: the editor asks");
        assert!(w.ctl.item_editor_view().is_some(), "{route}");
        w.ctl.item_editor_cancel();
        assert_eq!(quit(&mut w), [Effect::Quit], "{route}: dropped by the user");
    }
}

#[test]
fn quit_after_the_text_came_back_stops_at_its_editor() {
    let mut w = locked_world();
    type_new_secret(&mut w, SECRET);
    w.ctl.lock_now();
    unlock(&mut w);
    w.ctl.take_pending();
    assert_eq!(w.ctl.on_tray(TrayEvent::Quit), []);
    assert_eq!(editor_text(&w).as_deref(), Some(SECRET));
}

#[test]
fn quit_does_not_stop_at_an_unchanged_or_ordinary_editor() {
    let mut w = locked_world();
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    w.ctl.open_item_editor(id);
    assert_eq!(w.ctl.on_tray(TrayEvent::Quit), [Effect::Quit], "unchanged");
    w.ctl.item_editor_cancel();
    w.ctl.open_new_item(Origin::Main);
    window_shows(&mut w, "shopping", false);
    assert_eq!(
        w.ctl.on_tray(TrayEvent::Quit),
        [Effect::Quit],
        "its draft stays"
    );
}

#[test]
fn every_quit_asks_about_a_sensitive_quick_box() {
    for (route, quit) in quit_routes() {
        let mut w = locked_world();
        let _box = quick_box(&mut w, Origin::Panel, SECRET);
        assert_eq!(quit(&mut w), [], "{route}: shown in an editor, which asks");
        assert_eq!(editor_text(&w).as_deref(), Some(SECRET), "{route}");

        let mut w = locked_world();
        w.ctl.lock_now();
        let _box = quick_box(&mut w, Origin::Panel, SECRET);
        assert_eq!(quit(&mut w), [Effect::OpenUnlock], "{route}: locked");
        assert_eq!(w.ctl.quit_question(), QuitQuestion::Locked, "{route}");
    }
}

/// A library that never had a password or a sensitive item: there is no key to seal with.
#[test]
fn quit_without_a_key_shows_a_quick_boxs_secret_in_an_editor() {
    let mut w = world();
    assert!(!w.ctl.library_locked());
    let _box = quick_box(&mut w, Origin::Panel, SECRET);
    assert_eq!(w.ctl.on_tray(TrayEvent::Quit), []);
    assert_eq!(editor_text(&w).as_deref(), Some(SECRET));
    w.ctl.item_editor_cancel();
    assert_eq!(w.ctl.on_tray(TrayEvent::Quit), [Effect::Quit]);
}

#[test]
fn quit_does_not_stop_at_a_sensitive_editor_that_came_back_unchanged() {
    let mut w = locked_world();
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    w.ctl.open_item_editor(id);
    w.ctl.lock_now();
    unlock(&mut w);
    assert!(w.ctl.item_editor_view().is_some(), "back");
    assert_eq!(w.ctl.on_tray(TrayEvent::Quit), [Effect::Quit]);
}

#[test]
fn quit_and_lose_it_asks_again_about_what_was_typed_since() {
    let mut w = locked_world();
    type_new_secret(&mut w, "the first");
    w.ctl.lock_now();
    w.ctl.take_pending();
    assert_eq!(w.ctl.on_tray(TrayEvent::Quit), [Effect::OpenUnlock]);
    let _box = quick_box(&mut w, Origin::Main, SECRET);
    w.ctl.quit_anyway();
    assert_eq!(w.ctl.take_pending(), [Effect::OpenUnlock], "not that one");
    w.ctl.quit_anyway();
    assert_eq!(w.ctl.take_pending(), [Effect::Quit]);
}
