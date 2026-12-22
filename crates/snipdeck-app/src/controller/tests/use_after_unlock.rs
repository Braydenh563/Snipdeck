//! A use that finds its item locked asks for the unlock, and that unlock finishes it: once, into
//! the window it was meant for, and never after any other way the library opens.

use super::undo_lock::{set_password, unlock, with_keys};
use super::use_paste::make_sensitive;
use super::*;
use crate::item_editor::Origin;
use snipdeck_store::Trashable;

const PASSWORD: &str = "seven grey boats at noon";

/// A locked library whose first item is sensitive, and the unlock window up over a use of it.
fn asked(mode: UseMode) -> World {
    let mut w = locked();
    assert_eq!(w.ctl.use_item(w.ids[0], mode), UseResult::Failed);
    assert!(w.ctl.unlock_prompt_open(), "the use asks for the unlock");
    assert_eq!(written(&w), 0);
    w.targets.set_own_foreground(true);
    w
}

fn locked() -> World {
    let mut w = with_keys(world());
    set_password(&mut w);
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.on_target_changed();
    w.ctl.lock_now();
    w
}

fn chat() -> Target {
    let mut chat = outlook();
    chat.app = "chat.exe".into();
    chat.window = 77;
    chat
}

fn written(w: &World) -> usize {
    w.ctl.services.clipboard.written.len()
}

fn keys_sent(w: &World) -> usize {
    w.ctl.services.keyboard.sent.len()
}

/// Nothing was copied or pasted, now or by a later unlock.
fn nothing_ran(w: &World, what: &str) {
    assert_eq!((written(w), keys_sent(w)), (0, 0), "{what}");
}

#[test]
fn a_copy_of_a_locked_item_is_finished_by_its_unlock_and_only_once() {
    let mut w = asked(UseMode::Copy);
    unlock(&mut w);
    assert_eq!((written(&w), keys_sent(&w)), (1, 0));
    w.ctl.lock_now();
    let after_lock = written(&w);
    w.ctl.request_unlock();
    unlock(&mut w);
    assert_eq!(written(&w), after_lock, "not again");
}

#[test]
fn a_paste_of_a_locked_item_goes_to_its_window_after_the_unlock() {
    let mut w = asked(UseMode::Paste);
    w.ctl.take_pending();
    unlock(&mut w);
    assert_eq!((written(&w), keys_sent(&w)), (1, 1));
    assert!(
        !w.ctl.take_pending().contains(&Effect::ShowPanel),
        "the Panel does not take the keyboard from the paste"
    );
}

#[test]
fn a_paste_whose_window_changed_during_the_unlock_only_says_so() {
    let mut w = asked(UseMode::Paste);
    w.targets.set_own_foreground(false);
    w.targets.set(Some(chat()));
    let brought = w.targets.refocus_count();
    unlock(&mut w);
    nothing_ran(&w, "another window");
    assert_eq!(w.targets.refocus_count(), brought, "no window is pulled up");
    w.ctl.toast_dismiss();
    let said = w.ctl.toast_history.back().map(|t| t.message.clone());
    assert_eq!(said, Some(ToastMessage::NotPastedWindowChanged));
}

#[test]
fn a_use_is_forgotten_when_its_own_unlock_does_not_come() {
    for mode in [UseMode::Copy, UseMode::Paste] {
        let mut w = asked(mode);
        w.ctl.cancel_unlock();
        w.ctl.request_unlock();
        unlock(&mut w);
        nothing_ran(&w, "cancelled");

        let mut w = asked(mode);
        w.ctl.request_unlock();
        unlock(&mut w);
        nothing_ran(&w, "another action asked for the unlock");

        let mut w = asked(mode);
        w.ctl.lock_now();
        unlock(&mut w);
        nothing_ran(&w, "locked again");

        let mut w = asked(mode);
        let later = w.clock.now().checked_add(Duration::from_secs(121));
        w.clock.set(later.expect("in range"));
        unlock(&mut w);
        nothing_ran(&w, "too late");

        let mut w = asked(mode);
        let new = "eight red kites at dusk";
        let job = w.ctl.begin_change_master_password(PASSWORD, new, new);
        let done = job.expect("checked").run();
        assert_eq!(w.ctl.finish_master(done), Ok(()));
        nothing_ran(&w, "opened from Settings");
    }
}

#[test]
fn a_use_of_an_item_deleted_during_the_unlock_does_nothing() {
    let mut w = asked(UseMode::Copy);
    let id = w.ids[0];
    let now = w.clock.now();
    w.ctl.store.trash(Trashable::Item(id), now).expect("trash");
    unlock(&mut w);
    nothing_ran(&w, "deleted");
}

#[test]
fn a_template_with_questions_still_goes_to_its_window_after_the_unlock() {
    let mut w = with_keys(world());
    set_password(&mut w);
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let text = "Dear {field:Name}";
    let id = add(&mut w.ctl.store, list, ItemKind::Template, "T", text);
    make_sensitive(&mut w, id);
    w.ctl.on_target_changed();
    w.ctl.lock_now();
    assert_eq!(w.ctl.use_item(id, UseMode::Paste), UseResult::Failed);
    // Off to a password manager and back to the unlock window.
    w.targets.set(Some(chat()));
    w.ctl.on_target_changed();
    w.targets.set_own_foreground(true);
    unlock(&mut w);
    assert!(w.ctl.fill().is_some(), "the form opens");
    w.targets.set_own_foreground(true);
    w.ctl.submit_fill(&["Ann".to_owned()]);
    assert_eq!(keys_sent(&w), 1);
    assert_eq!(
        w.targets.current().map(|t| t.window),
        Some(outlook().window)
    );
}

#[test]
fn a_paste_does_not_race_the_editor_that_an_unlock_brings_back() {
    let mut w = with_keys(world());
    set_password(&mut w);
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.on_target_changed();
    w.ctl.open_item_editor(id);
    w.ctl.lock_now();
    assert_eq!(w.ctl.use_item(id, UseMode::Paste), UseResult::Failed);
    unlock(&mut w);
    assert!(w.ctl.item_editor_open(), "the editor is back");
    nothing_ran(&w, "the editor takes the front");
}

/// The use runs, and its own message does not swallow the news that typed text is gone.
#[test]
fn a_finished_copy_still_says_that_the_waiting_text_was_lost() {
    let mut w = with_keys(world());
    set_password(&mut w);
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.on_target_changed();
    w.ctl.open_item_editor(id);
    w.ctl.lock_now();
    let waiting = w.ctl.parked_sensitive.last_mut().expect("it waits");
    waiting.sealed.clear();
    assert_eq!(w.ctl.use_item(id, UseMode::Copy), UseResult::Failed);
    unlock(&mut w);
    assert!(!w.ctl.item_editor_open(), "its text does not open");
    assert_eq!(written(&w), 1, "the copy is finished");
    let last = w.ctl.toast_queue.back().expect("a second message waits");
    assert_eq!(last.message, ToastMessage::TypedTextLost { done: None });
}

/// One editor is lost and an older one comes back: it takes the front, so nothing is pasted.
#[test]
fn a_paste_does_not_race_the_editor_below_a_lost_one() {
    let mut w = with_keys(world());
    set_password(&mut w);
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.on_target_changed();
    w.ctl.open_item_editor(id);
    w.ctl.lock_now();
    w.ctl.open_new_item(Origin::Main);
    unlock(&mut w);
    let mut input = w.ctl.item_editor_view().expect("the new one").fields;
    input.sensitive = true;
    input.content = "second secret".to_owned();
    w.ctl.item_editor_autosave(&input);
    w.ctl.lock_now();
    assert_eq!(w.ctl.parked_sensitive.len(), 2);
    let top = w.ctl.parked_sensitive.last_mut().expect("the second one");
    top.sealed.clear();
    assert_eq!(w.ctl.use_item(id, UseMode::Paste), UseResult::Failed);
    // The password takes longer to type than an error is guarded.
    w.ctl.toast_dismiss();
    unlock(&mut w);
    assert!(w.ctl.item_editor_open(), "the first one is back");
    nothing_ran(&w, "the editor takes the front");
    let shown = &w.ctl.toast.as_ref().expect("a message").toast.message;
    assert_eq!(*shown, ToastMessage::TypedTextLost { done: None });
    let next = w
        .ctl
        .toast_queue
        .back()
        .expect("and why nothing was pasted");
    assert_eq!(next.message, ToastMessage::NotPastedWindowChanged);
}

/// The password for the unlock often comes from a password manager, so it is on the clipboard
/// then. A template that reads the clipboard is not finished by the unlock: the user asks again.
#[test]
fn a_template_that_reads_the_clipboard_is_never_finished_by_its_unlock() {
    for text in [
        "Note: {clipboard}",
        "Before: {clipboard:2}",
        "Dear {field:Name}, {clipboard}",
        "A {snippet:Part}",
    ] {
        for mode in [UseMode::Copy, UseMode::Paste] {
            let mut w = with_keys(world());
            set_password(&mut w);
            let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
            add(
                &mut w.ctl.store,
                list,
                ItemKind::Template,
                "Part",
                "{clipboard}",
            );
            let id = add(&mut w.ctl.store, list, ItemKind::Template, "T", text);
            make_sensitive(&mut w, id);
            w.ctl.on_target_changed();
            w.ctl.lock_now();
            assert_eq!(w.ctl.use_item(id, mode), UseResult::Failed);
            assert!(w.ctl.unlock_prompt_open());
            w.targets.set_own_foreground(true);
            w.ctl.services.clipboard.copy_arrives = Some((0, PASSWORD.to_owned()));
            w.ctl.services.clipboard.held_history = vec!["x".to_owned(), PASSWORD.to_owned()];
            unlock(&mut w);
            nothing_ran(&w, text);
            assert!(w.ctl.fill().is_none(), "{text}: no form holds it either");
            // The error that asked for the unlock keeps its first seconds; this waits behind it.
            let said = w.ctl.pending_toast.as_ref().map(|(t, _)| t.message.clone());
            assert_eq!(said, Some(ToastMessage::UnlockedUseAgain), "{text}");
            // The user copies what the template needs and asks again.
            w.ctl.services.clipboard.copy_arrives = Some((0, "fresh".to_owned()));
            assert_ne!(w.ctl.use_item(id, mode), UseResult::Failed, "{text}");
        }
    }
}

/// The Hello prompt is another app's window, and it goes a moment after its answer.
#[test]
fn a_paste_waits_a_moment_for_the_hello_prompt_to_go() {
    let mut w = asked(UseMode::Paste);
    w.targets.set_own_foreground(false);
    w.targets.set(Some(chat()));
    w.targets.switch_after_reads(4, Some(outlook()));
    unlock(&mut w);
    assert_eq!((written(&w), keys_sent(&w)), (1, 1));
}
