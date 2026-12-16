//! What a launch shows: one pure decision, so that the app can never start with no window and no
//! word about it (owner bug: "when the app starts, no window shows at all").

/// How the process was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    /// The user started it (Start menu, shortcut, double click).
    Normal,
    /// Windows started it at sign-in, or `--hidden` was passed, and the saved choice is to stay
    /// hidden ("Panel on start" off).
    Hidden,
}

impl Launch {
    /// `hidden`: `--hidden`, or a startup task with the "Panel on start" choice off (see
    /// `snipdeck_platform::startup_task::start_hidden`).
    #[must_use]
    pub const fn of(hidden: bool) -> Self {
        if hidden { Self::Hidden } else { Self::Normal }
    }
}

/// What the start-up shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// The Panel is shown (a docked Panel that tucks starts as its tab).
    pub show_panel: bool,
    /// The Main window is opened.
    pub show_main: bool,
    /// A one-time notice says the app is running in the tray (and which key opens the Panel).
    pub running_notice: bool,
}

/// What to show for a launch.
///
/// - A normal launch shows the Panel and opens the Main window.
/// - A hidden launch shows nothing, and says once that Snipdeck is running.
/// - A first run is never hidden: with nothing set up, a silent start looks like a broken app.
/// - `problem` (a hotkey that could not be registered, or no tray icon) is never hidden either:
///   the way back in is missing, or the warning is in a window nobody opened.
#[must_use]
pub const fn plan(launch: Launch, first_run: bool, problem: bool, notice_seen: bool) -> Plan {
    let hidden = matches!(launch, Launch::Hidden) && !first_run && !problem;
    Plan {
        show_panel: !hidden,
        show_main: !hidden,
        running_notice: hidden && !notice_seen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_launch_shows_the_panel_and_the_main_window() {
        let p = plan(Launch::Normal, false, false, false);
        assert!(p.show_panel && p.show_main);
        assert!(!p.running_notice);
    }

    #[test]
    fn a_hidden_launch_shows_no_window_and_says_so_once() {
        let first = plan(Launch::Hidden, false, false, false);
        assert!(!first.show_panel && !first.show_main);
        assert!(first.running_notice);
        let later = plan(Launch::Hidden, false, false, true);
        assert!(!later.show_panel && !later.show_main && !later.running_notice);
    }

    #[test]
    fn a_first_run_is_never_hidden() {
        let p = plan(Launch::Hidden, true, false, false);
        assert!(p.show_panel && p.show_main && !p.running_notice);
    }

    #[test]
    fn a_startup_problem_is_never_hidden() {
        let p = plan(Launch::Hidden, false, true, true);
        assert!(p.show_panel && p.show_main);
    }

    #[test]
    fn the_launch_kind_follows_the_hidden_flag() {
        assert_eq!(Launch::of(true), Launch::Hidden);
        assert_eq!(Launch::of(false), Launch::Normal);
    }
}
