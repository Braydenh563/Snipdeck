//! Spamming the Panel hotkey. Owner, on Windows: "if I spam ctrl alt space, the panel stops
//! responding for a little in showing and hiding after a little". Each press showed or hid the
//! Panel with work that can take hundreds of milliseconds there (reading the Target, drawing,
//! the foreground), so presses queued up and played out after the user stopped. Presses are now
//! counted on their way to the UI thread ([`PressQueue`]) and a run of them is settled at once.

use super::*;
use crate::presses::PressQueue;
use std::collections::VecDeque;

/// 20 presses in a second.
const PRESS_GAP_MS: i64 = 50;
/// What one show or hide is taken to cost on the UI thread on a slow Windows day (a UI
/// Automation probe, a whole-Panel draw, a foreground switch).
const WORK_MS: i64 = 300;

fn at_ms(w: &World, ms: i64) {
    let start = at("2026-10-17T10:30:00Z").as_millisecond();
    w.clock
        .set(Timestamp::from_millisecond(start + ms).expect("a moment"));
}

/// What a run of presses did.
struct Spam {
    /// Deliveries that showed or hid the Panel (each costs [`WORK_MS`]).
    changes: u32,
    /// Deliveries the UI thread ran.
    deliveries: u32,
    /// When the UI thread was done with the last of them.
    done_at: i64,
    last_press: i64,
}

/// `presses` hotkey presses [`PRESS_GAP_MS`] apart, through the queue the app uses, to a UI
/// thread that is busy for [`WORK_MS`] after each show or hide. Events run in time order on
/// the injected clock: the hotkey thread is never blocked, the UI thread takes a posted delivery
/// once it is free.
fn spam(w: &mut World, presses: i64) -> Spam {
    let queue = PressQueue::default();
    let mut posted: VecDeque<i64> = VecDeque::new();
    let mut times = (0..presses).map(|i| i * PRESS_GAP_MS).peekable();
    let (mut free_at, mut changes, mut deliveries) = (0, 0, 0);
    loop {
        let ui_at = posted.front().map(|&at| at.max(free_at));
        let press_first = match (times.peek(), ui_at) {
            (Some(&p), Some(u)) => p < u,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        if press_first {
            let p = times.next().expect("a press");
            if queue.push() {
                posted.push_back(p);
            }
            continue;
        }
        let u = ui_at.expect("a delivery");
        posted.pop_front();
        at_ms(w, u);
        deliveries += 1;
        let effects = w
            .ctl
            .on_hotkey_presses(HotkeyAction::TogglePanel, queue.take());
        free_at = u;
        if effects.contains(&Effect::ShowPanel) || effects.contains(&Effect::HidePanel) {
            changes += 1;
            free_at += WORK_MS;
        }
    }
    Spam {
        changes,
        deliveries,
        done_at: free_at,
        last_press: (presses - 1) * PRESS_GAP_MS,
    }
}

#[test]
fn twenty_presses_in_a_second_end_where_the_last_press_left_the_panel() {
    for presses in [20, 21] {
        let mut w = world();
        assert!(w.ctl.visible());
        let probes = w.targets.probe_count();
        let run = spam(&mut w, presses);
        // An even run leaves the Panel as it was; an odd one hides it.
        assert_eq!(w.ctl.visible(), presses % 2 == 0, "{presses} presses");
        // Not one show or hide per press: a run that arrived while the UI thread was busy is
        // one delivery, and one show or hide at most: one per [`WORK_MS`] while the presses
        // last, plus the first and the last (5 for a second of presses, against 20 or 21).
        let most = run.last_press / WORK_MS + 2;
        assert!(
            i64::from(run.changes) <= most,
            "{presses} presses: {} shows and hides",
            run.changes
        );
        // A delivery whose run was even costs nothing; the UI thread is then free, so the
        // next press is handled on its own. Far fewer deliveries than presses either way.
        assert!(
            run.deliveries <= 2 * run.changes + 1 && i64::from(run.deliveries) * 2 < presses,
            "{presses} presses: {} deliveries for {} changes",
            run.deliveries,
            run.changes
        );
        // No backlog: the Panel is settled within two shows' worth of work after the last
        // press (one under way when it came, one for the press itself), not seconds later.
        assert!(
            run.done_at <= run.last_press + 2 * WORK_MS,
            "{presses} presses: settled at {} ms, the last press was at {} ms",
            run.done_at,
            run.last_press
        );
        // Each show reads the Target once; a press folded into a run reads nothing.
        assert!(w.targets.probe_count() - probes <= run.changes);
    }
}

#[test]
fn a_run_of_presses_is_one_show_or_hide_or_none() {
    let mut w = world();
    let probes = w.targets.probe_count();
    assert_eq!(
        w.ctl.on_hotkey_presses(HotkeyAction::TogglePanel, 20),
        Vec::new(),
        "an even run leaves a shown Panel up"
    );
    assert_eq!(w.targets.probe_count(), probes, "and reads nothing");
    assert_eq!(
        w.ctl.on_hotkey_presses(HotkeyAction::TogglePanel, 0),
        Vec::new()
    );
    assert_eq!(
        w.ctl.on_hotkey_presses(HotkeyAction::TogglePanel, 21),
        [Effect::HidePanel]
    );
    assert!(!w.ctl.visible());
    assert_eq!(
        w.ctl.on_hotkey_presses(HotkeyAction::TogglePanel, 18),
        Vec::new(),
        "an even run leaves a hidden Panel hidden"
    );
    assert!(!w.ctl.visible());
    assert_eq!(
        w.ctl.on_hotkey_presses(HotkeyAction::TogglePanel, 19),
        [Effect::ShowPanel]
    );
    assert!(w.ctl.visible());
    assert_eq!(
        w.targets.probe_count() - probes,
        1,
        "the one show read the Target once"
    );
}

#[test]
fn single_presses_still_toggle_one_by_one() {
    let mut w = world();
    for round in 0..10 {
        let effects = w.ctl.on_hotkey(HotkeyAction::TogglePanel);
        let expected = if round % 2 == 0 {
            Effect::HidePanel
        } else {
            Effect::ShowPanel
        };
        assert_eq!(effects, [expected], "press {round}");
    }
    assert!(w.ctl.visible());
}

#[test]
fn a_press_run_during_the_hotkey_test_is_swallowed_whole() {
    let mut w = world();
    w.ctl.start_hotkey_test(HotkeyAction::TogglePanel);
    assert_eq!(
        w.ctl.on_hotkey_presses(HotkeyAction::TogglePanel, 3),
        Vec::new()
    );
    assert!(w.ctl.visible(), "the test presses did not hide the Panel");
    assert_eq!(w.ctl.hotkey_test(), None);
}
