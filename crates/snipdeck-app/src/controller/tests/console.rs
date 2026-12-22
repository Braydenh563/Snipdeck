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
