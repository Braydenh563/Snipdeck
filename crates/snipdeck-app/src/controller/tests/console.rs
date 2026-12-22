//! Pasting into a terminal drops the line breaks at the very end of the text, so that a command
//! does not run by itself. Every other program, and every copy, gets the text as saved.

use super::recent::{copied, recent_world};
use super::*;
use crate::typing_worker::Typed;
use snipdeck_core::Trigger;
use snipdeck_store::TriggerRepo;

fn app(exe: &str) -> Target {
    Target {
        app: exe.into(),
        ..outlook()
    }
}

fn at_app(exe: &str) -> World {
    world_with(
        Some(app(exe)),
        Settings {
            panel_pinned: true,
            ..Settings::new_install()
        },
    )
}

fn saved(w: &mut World, kind: ItemKind, text: &str) -> ItemId {
    let list = w.ctl.model.list().expect("list").id;
    add(&mut w.ctl.store, list, kind, "Command", text)
}

/// The text of each thing put on the clipboard.
fn written(w: &mut World) -> Vec<String> {
    w.ctl
        .services()
        .clipboard
        .written
        .iter()
        .filter_map(|p| {
            p.data().iter().find_map(|d| match d {
                Data::Text(t) => Some(t.clone()),
                _ => None,
            })
        })
        .collect()
}

fn pasted(exe: &str, kind: ItemKind, text: &str, mode: UseMode) -> Vec<String> {
    let mut w = at_app(exe);
    let id = saved(&mut w, kind, text);
    w.ctl.use_item(id, mode);
    written(&mut w)
}

#[test]
fn a_terminal_gets_no_line_break_at_the_end() {
    for exe in [
        "cmd.exe",
        "PowerShell.exe",
        "pwsh.exe",
        "WindowsTerminal.exe",
        "conhost.exe",
        "mintty.exe",
        "alacritty.exe",
    ] {
        assert_eq!(
            pasted(exe, ItemKind::Text, "git status\r\n\n", UseMode::Paste),
            ["git status"],
            "{exe}"
        );
    }
}

#[test]
fn inner_line_breaks_stay() {
    assert_eq!(
        pasted("cmd.exe", ItemKind::Text, "a\nb\r\nc\n", UseMode::Paste),
        ["a\nb\r\nc"]
    );
}

#[test]
fn another_program_and_a_copy_get_the_text_as_saved() {
    assert_eq!(
        pasted("OUTLOOK.EXE", ItemKind::Text, "Regards\n", UseMode::Paste),
        ["Regards\n"]
    );
    assert_eq!(
        pasted("cmd.exe", ItemKind::Text, "ls\n", UseMode::Copy),
        ["ls\n"]
    );
}

#[test]
fn a_text_that_is_only_line_breaks_is_left_alone() {
    assert_eq!(
        pasted("cmd.exe", ItemKind::Text, "\n\n", UseMode::Paste),
        ["\n\n"]
    );
}

#[test]
fn a_template_key_press_still_runs_the_command() {
    let mut w = at_app("cmd.exe");
    let id = saved(&mut w, ItemKind::Template, "ls{key:enter}\n");
    w.ctl.use_item(id, UseMode::Paste);
    assert_eq!(written(&mut w), ["ls"], "nothing is pasted after Enter");
    assert!(
        w.ctl.services().keyboard.sent.iter().any(|events| {
            events.contains(&KeyEvent {
                key: Key::Enter,
                down: true,
            })
        }),
        "Enter went out"
    );
}

#[test]
fn a_typed_trigger_in_a_terminal_drops_the_line_break() {
    let mut w = at_app("WindowsTerminal.exe");
    w.ctl.update_settings(|s| s.expand_triggers = true);
    let id = saved(&mut w, ItemKind::Text, "git status\n");
    w.ctl
        .store
        .set_trigger(id, Some(&Trigger::new(";gs").expect("trigger")))
        .expect("set trigger");
    let mut matcher = w.ctl.trigger_matcher();
    let fired = ";gs"
        .chars()
        .find_map(|c| matcher.feed(c))
        .expect("the trigger fires");
    w.ctl.expand_typed(&Typed::new(fired, false, || true));
    assert_eq!(written(&mut w), ["git status"]);
}

#[test]
fn a_paste_stack_in_a_terminal_drops_the_line_break() {
    let mut w = at_app("cmd.exe");
    let id = saved(&mut w, ItemKind::Text, "dir\n");
    w.ctl.toggle_stack_mark(id);
    w.ctl.paste_next();
    assert_eq!(written(&mut w), ["dir"]);
}

#[test]
fn a_recent_copy_pasted_into_a_terminal_drops_the_line_break() {
    let mut w = recent_world();
    w.targets.set(Some(app("cmd.exe")));
    w.ctl.on_clipboard_change(&copied("whoami\n"));
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_use(id, UseMode::Paste);
    w.ctl.recent_use(id, UseMode::Copy);
    assert_eq!(written(&mut w), ["whoami", "whoami\n"]);
}

#[test]
fn styled_text_pasted_into_a_terminal_drops_the_line_break() {
    let mut w = at_app("cmd.exe");
    w.ctl
        .use_styled_text("one\ntwo\n".to_owned(), UseMode::Paste);
    w.ctl.use_styled_text("one\n".to_owned(), UseMode::Copy);
    assert_eq!(written(&mut w), ["one\ntwo", "one\n"]);
}

/// What is left on the clipboard for the user to paste.
fn left(w: &mut World) -> String {
    written(w).pop().expect("something on the clipboard")
}

const GONE: UseResult = UseResult::Done(UseOutcome::CopiedInstead(
    snipdeck_core::PasteFailure::TargetUnavailable,
));

/// Another window comes forward after `reads` looks at the Target. Tried for every small count,
/// so that the switch lands before the aim, between the aim and the keys, and after them.
fn each_switch(mut check: impl FnMut(&mut World)) {
    for reads in 0..8 {
        let mut w = at_app("cmd.exe");
        w.ctl.on_target_changed();
        let targets = w.targets.clone();
        targets.refuse_refocus(true);
        targets.switch_after_reads(reads, Some(app("chat.exe")));
        check(&mut w);
    }
}

#[test]
fn a_copy_made_instead_of_a_paste_keeps_the_line_break() {
    let mut gone = 0;
    each_switch(|w| {
        let id = saved(w, ItemKind::Text, "dir\n");
        if w.ctl.use_item(id, UseMode::Paste) == GONE {
            gone += 1;
            assert_eq!(left(w), "dir\n", "item");
        }
    });
    each_switch(|w| {
        if w.ctl.use_styled_text("dir\n".to_owned(), UseMode::Paste) == GONE {
            gone += 1;
            assert_eq!(left(w), "dir\n", "styled text");
        }
    });
    each_switch(|w| {
        let id = saved(w, ItemKind::Template, "a{key:tab}b\n");
        if w.ctl.use_item(id, UseMode::Paste) == GONE {
            gone += 1;
            let left = left(w);
            assert!(left == "ab\n" || left == "b\n", "template: {left:?}");
        }
    });
    // Each way in was caught between the aim and the keys at least once.
    assert!(gone >= 3);
}

#[test]
fn a_paste_key_that_cannot_be_sent_leaves_the_text_as_saved() {
    for (kind, text, rest) in [
        (ItemKind::Text, "dir\n", "dir\n"),
        (ItemKind::Template, "a{key:tab}b\n", "a{key:tab}b\n"),
    ] {
        let mut w = at_app("cmd.exe");
        let id = saved(&mut w, kind, text);
        w.ctl.services.keyboard.fail = true;
        assert_eq!(w.ctl.use_item(id, UseMode::Paste), GONE, "{text}");
        // A template's key presses are not text: the copy is the text without them.
        assert_eq!(left(&mut w), rest.replace("{key:tab}", ""), "{text}");
    }
}
