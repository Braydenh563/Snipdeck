//! Whether an item can be pasted into the current Target, and how.

use snipdeck_core::PasteFailure;

use crate::keys::{PasteKey, PasteRule, builtin_paste_rules, paste_key_for};

/// What the platform could see of the Target's keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// A system caret is visible (`GetGUIThreadInfo`).
    Caret,
    /// A control has focus but no system caret was seen. Custom-drawn editors look like this;
    /// pasting is still attempted.
    Control,
    /// UI Automation found a focused editable element (the fallback for apps such as `OneNote`
    /// and Windows Terminal, where `GetGUIThreadInfo` reports nothing).
    Automation,
    /// Nothing focusable could be found.
    None,
}

/// A rectangle on the virtual screen, in physical pixels (the text caret of the Target).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
}

/// What bringing the Target to the front did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refocus {
    /// There is no Target, or Windows refused.
    None,
    /// The Target was in front already: injected keys reach it at once.
    InFront,
    /// The Target was brought to the front. Windows restores its focused control
    /// asynchronously, so injected keys wait about 50 ms (the spike used 50 ms).
    Switched,
}

impl Refocus {
    /// Whether the Target is (or is being brought) in front.
    #[must_use]
    pub fn ok(self) -> bool {
        self != Self::None
    }

    /// Whether keys must wait for the focused control to come back.
    #[must_use]
    pub fn must_wait(self) -> bool {
        self == Self::Switched
    }
}

/// Where the foreground is, seen from one Target. A Target is one window of one program: its
/// handle and its executable. The title may change under it (a document gets saved, a browser
/// moves on); another window of the same program is another Target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    /// The Target itself is in front: keys sent now reach it.
    Aimed,
    /// One of Snipdeck's own windows is in front.
    Own,
    /// Another window is in front.
    Other,
    /// No window is in front: the foreground is changing hands.
    Nothing,
}

/// The window that had focus before the user clicked Snipdeck.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    /// Executable file name, for example `notepad.exe`.
    pub app: String,
    /// Window title, shown as "Pastes into App · title".
    pub title: String,
    /// The Target's integrity level is above ours, so Windows drops injected input (UIPI).
    pub elevated: bool,
    /// What focus was found inside the Target.
    pub focus: Focus,
    /// The window's handle (`0` when unknown): two windows of one program differ here.
    pub window: usize,
}

// The title may be private (a document name, a page title): never print it.
impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Target")
            .field("app", &self.app)
            .field("title_len", &self.title.len())
            .field("elevated", &self.elevated)
            .field("focus", &self.focus)
            .field("window", &self.window)
            .finish()
    }
}

/// User policy that affects routing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Policy {
    /// Executable names (case-insensitive) that never receive an auto-paste (SPEC §5.8).
    pub no_paste_apps: Vec<String>,
}

/// Why an item is copied rather than pasted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyReason {
    /// There is no Target window.
    NoTarget,
    /// The Target runs elevated.
    Elevated {
        /// The Target's executable name, for the toast.
        app: String,
    },
    /// The Target has nothing that can take text.
    NothingFocused {
        /// The Target's executable name, for the toast.
        app: String,
    },
    /// The user excluded the Target from auto-paste.
    Excluded {
        /// The Target's executable name, for the toast.
        app: String,
    },
    /// The Target could take a paste but is not in front and could not be brought there.
    TargetGone,
}

/// What a use does with the current Target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Inject `key` into the Target.
    Paste {
        /// The Target's paste chord.
        key: PasteKey,
    },
    /// Leave the item on the clipboard.
    Copy(CopyReason),
}

impl CopyReason {
    /// Whether this Target takes no paste at all, however often it is tried: the copy is then all
    /// the use can do, and "Paste next" moves on after it.
    #[must_use]
    pub fn is_final(&self) -> bool {
        matches!(self, Self::Elevated { .. } | Self::Excluded { .. })
    }

    /// The failure this reason reports when a paste was asked for, or `None` when copying is
    /// the expected result (no Target, SPEC §5.1a).
    pub fn failure(&self) -> Option<PasteFailure> {
        match self {
            Self::NoTarget => None,
            Self::Elevated { .. } => Some(PasteFailure::TargetElevated),
            Self::NothingFocused { .. } | Self::Excluded { .. } | Self::TargetGone => {
                Some(PasteFailure::TargetUnavailable)
            }
        }
    }
}

/// Decides how to use an item given the Target (`None` when there is none), pasting with the
/// built-in paste keys. [`decide_with`] takes the user's own.
pub fn decide(target: Option<&Target>, policy: &Policy) -> Route {
    decide_with(target, policy, &builtin_paste_rules())
}

/// Decides how to use an item given the Target (`None` when there is none): `rules` say which
/// key pastes into which program (Settings > Programs), `Ctrl+V` for the others.
pub fn decide_with(target: Option<&Target>, policy: &Policy, rules: &[PasteRule]) -> Route {
    let Some(target) = target else {
        return Route::Copy(CopyReason::NoTarget);
    };
    let app = || target.app.clone();
    if policy
        .no_paste_apps
        .iter()
        .any(|excluded| excluded.eq_ignore_ascii_case(&target.app))
    {
        return Route::Copy(CopyReason::Excluded { app: app() });
    }
    if target.elevated {
        return Route::Copy(CopyReason::Elevated { app: app() });
    }
    if target.focus == Focus::None {
        return Route::Copy(CopyReason::NothingFocused { app: app() });
    }
    Route::Paste {
        key: paste_key_for(&target.app, rules),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(app: &str, elevated: bool, focus: Focus) -> Target {
        Target {
            app: app.into(),
            title: "Untitled".into(),
            elevated,
            focus,
            window: 0,
        }
    }

    #[test]
    fn target_debug_hides_the_title() {
        let mut t = target("a.exe", false, Focus::Caret);
        t.title = "Salary review.docx".into();
        assert!(!format!("{t:?}").contains("Salary"));
    }

    #[test]
    fn no_target_copies_and_is_not_a_failure() {
        let route = decide(None, &Policy::default());
        assert_eq!(route, Route::Copy(CopyReason::NoTarget));
        let Route::Copy(reason) = route else {
            unreachable!()
        };
        assert_eq!(reason.failure(), None);
    }

    #[test]
    fn elevated_target_falls_back_to_copy_with_uipi_failure() {
        let t = target("taskmgr.exe", true, Focus::Caret);
        let Route::Copy(reason) = decide(Some(&t), &Policy::default()) else {
            panic!()
        };
        assert_eq!(
            reason,
            CopyReason::Elevated {
                app: "taskmgr.exe".into()
            }
        );
        assert_eq!(reason.failure(), Some(PasteFailure::TargetElevated));
    }

    #[test]
    fn focus_none_copies_but_a_control_or_automation_focus_pastes() {
        let policy = Policy::default();
        assert!(matches!(
            decide(Some(&target("a.exe", false, Focus::None)), &policy),
            Route::Copy(CopyReason::NothingFocused { .. })
        ));
        for focus in [Focus::Caret, Focus::Control, Focus::Automation] {
            assert!(matches!(
                decide(Some(&target("a.exe", false, focus)), &policy),
                Route::Paste { .. }
            ));
        }
    }

    #[test]
    fn exclusion_is_case_insensitive_and_beats_everything_else() {
        let policy = Policy {
            no_paste_apps: vec!["NOTEPAD.EXE".into()],
        };
        let t = target("notepad.exe", false, Focus::Caret);
        assert_eq!(
            decide(Some(&t), &policy),
            Route::Copy(CopyReason::Excluded {
                app: "notepad.exe".into()
            })
        );
    }

    #[test]
    fn terminals_get_their_own_paste_key() {
        let t = target("MinTTY.exe", false, Focus::Automation);
        assert_eq!(
            decide(Some(&t), &Policy::default()),
            Route::Paste {
                key: PasteKey::ShiftInsert
            }
        );
    }

    #[test]
    fn the_users_rules_choose_the_paste_key_and_replace_the_built_in_ones() {
        let rules = [
            PasteRule {
                exe: "wt.exe".into(),
                key: PasteKey::CtrlShiftV,
            },
            PasteRule {
                exe: "mintty.exe".into(),
                key: PasteKey::CtrlV,
            },
        ];
        let policy = Policy::default();
        let paste =
            |app: &str| decide_with(Some(&target(app, false, Focus::Caret)), &policy, &rules);
        assert_eq!(
            paste("WT.exe"),
            Route::Paste {
                key: PasteKey::CtrlShiftV
            }
        );
        assert_eq!(
            paste("mintty.exe"),
            Route::Paste {
                key: PasteKey::CtrlV
            }
        );
    }
}
