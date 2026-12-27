//! User settings: what is stored, the defaults, and the rules that keep a hand-edited or
//! half-written file from breaking the app. Loading never fails: unreadable parts fall back to
//! their defaults (`docs/format.md` has no say here; this file is not part of a `.snipdeck`
//! export).

use crate::moment_format::{MomentFormat, MomentKind};
use serde::{Deserialize, Serialize};
use snipdeck_platform::chord::{Chord, Conflict, conflicts};
use snipdeck_platform::keys::{BUILTIN_PASTE_KEYS, PasteKey};

/// The settings file format version.
pub const VERSION: u32 = 1;
/// The sides, in pixels, an icon can be copied or saved as a PNG at.
pub const ICON_PNG_SIZES: [u32; 6] = [24, 32, 48, 64, 128, 256];
/// The ink of an icon picture that is not the theme's: dark, so it reads on a white document.
pub const ICON_DARK_INK: [u8; 4] = [0x17, 0x16, 0x13, 0xFF];
/// Narrowest and widest Panel, in logical pixels (DESIGN.md §5).
pub const PANEL_WIDTH: std::ops::RangeInclusive<u32> = 284..=480;
/// The Panel's default width.
pub const PANEL_WIDTH_DEFAULT: u32 = 320;
/// Narrowest and widest Main sidebar, in logical pixels at 100 % text size.
pub const MAIN_SIDEBAR_WIDTH: std::ops::RangeInclusive<u32> = 200..=320;
/// The Main sidebar's default width (what it was before it could be resized).
pub const MAIN_SIDEBAR_WIDTH_DEFAULT: u32 = 232;
/// Narrowest and widest Main Detail pane, in logical pixels at 100 % text size.
pub const MAIN_DETAIL_WIDTH: std::ops::RangeInclusive<u32> = 240..=560;
/// The Detail pane's default width (what it was before it could be resized).
pub const MAIN_DETAIL_WIDTH_DEFAULT: u32 = 360;
/// How many daily backups may be kept (Settings > Backups).
pub const BACKUPS_KEEP: std::ops::RangeInclusive<u32> = 1..=60;
/// The default number of backups kept (SPEC 5.7a).
pub const BACKUPS_KEEP_DEFAULT: u32 = 7;
/// How many days the Trash keeps deleted things (Settings > Backups; SPEC 5.7a).
pub const TRASH_DAYS: std::ops::RangeInclusive<u32> = 1..=365;
/// The default number of days the Trash keeps things.
pub const TRASH_DAYS_DEFAULT: u32 = 30;
/// How long a copied sensitive item may stay on the clipboard, in seconds (Settings > Privacy).
/// There is no "never": a sensitive copy always clears (an older file's 0 reads as the default).
pub const CLIPBOARD_CLEAR_SECS: std::ops::RangeInclusive<u32> = 5..=600;
/// The default time before a copied sensitive item is cleared from the clipboard.
pub const CLIPBOARD_CLEAR_SECS_DEFAULT: u32 = 30;

/// How many Recent entries may be kept (Settings > Privacy).
pub const RECENT_MAX_ENTRIES: std::ops::RangeInclusive<u32> = 10..=1000;
/// The default number of Recent entries kept.
pub const RECENT_MAX_ENTRIES_DEFAULT: u32 = 200;
/// How many days a Recent entry may be kept (Settings > Privacy).
pub const RECENT_MAX_DAYS: std::ops::RangeInclusive<u32> = 1..=30;
/// The default number of days a Recent entry is kept.
pub const RECENT_MAX_DAYS_DEFAULT: u32 = 7;
/// Minutes without use before a master password locks the library again (Settings > Privacy).
/// There is no "never": a missing or 0 value reads as the default.
pub const IDLE_LOCK_MINUTES: std::ops::RangeInclusive<u32> = 1..=240;
/// The default idle lock, in minutes.
pub const IDLE_LOCK_MINUTES_DEFAULT: u32 = 15;

/// How many monitors' Panel geometry is remembered.
pub const PANEL_GEOMETRY_LIMIT: usize = 16;
/// The largest Panel side stored, in physical pixels (a hand-edited file cannot ask for more).
const PANEL_SIDE_LIMIT: u32 = 16_384;

/// The fields of a settings object this build does not know, as the file had them.
pub type Later = std::collections::BTreeMap<String, serde_json::Value>;

/// Where the Panel sat on one monitor the last time the user moved or resized it. Physical
/// pixels in desktop coordinates, as the OS reports them; `monitor_id` names the monitor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelGeometry {
    /// The monitor this is for (its device name and size, see `frame::Monitor::id`).
    pub monitor_id: String,
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
    /// The screen edge the Panel is docked to on this monitor, if the user docked it. A
    /// floating Panel has none. Absent in older files; an unknown name reads as none.
    #[serde(
        default,
        deserialize_with = "lenient_edge",
        skip_serializing_if = "Option::is_none"
    )]
    pub edge: Option<DockEdge>,
    /// The floating size an older version kept here while the Panel was docked (`x y w h` held
    /// the docked frame then). Read only, so that [`Settings::sanitize`] can move it to
    /// `w h`; never written.
    #[serde(default, skip_serializing)]
    pub pre_dock: Option<(u32, u32)>,
    /// The Panel's width and height while docked to the left or right edge of this monitor.
    /// `x y w h` are its floating frame, docked or not, so docking and undocking never change
    /// either size. Absent until the Panel is docked there: it then docks at its floating size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docked: Option<(u32, u32)>,
    /// The same for the top or bottom edge. Kept apart from the side docks' size: a tall side
    /// dock is no guide to a dock that lies along the top or the bottom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docked_flat: Option<(u32, u32)>,
    /// Where the docked Panel starts along its edge (its top on a left or right edge, its left
    /// on a top or bottom one), in physical pixels. Only set while docked; absent in older files,
    /// which read as none: centred (or full height).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<i32>,
    /// Where the Panel sat along the other edges it was docked to on this monitor, so that
    /// docking to an edge again puts it back there. Never holds the current edge. Absent in
    /// older files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_along: Vec<(DockEdge, i32)>,
    /// The monitor's scale, in percent, when these sizes were stored: they are physical pixels,
    /// so at another scale they are converted when read. Absent in older files, which read as
    /// made at the scale of now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_percent: Option<u32>,
    /// A newer build's fields inside this one, written back untouched (see [`Settings::later`]).
    #[serde(flatten)]
    pub later: Later,
}

impl PanelGeometry {
    /// This geometry as remembered for `monitor`: its id, and the same logical sizes at its
    /// scale.
    #[must_use]
    pub fn read_on(mut self, monitor: &crate::frame::Monitor) -> Self {
        let now = monitor.scale_percent();
        if let Some(was) = self.scale_percent.filter(|was| *was != now && *was > 0) {
            let convert = |len: u32| {
                let len = (u64::from(len) * u64::from(now) + u64::from(was / 2)) / u64::from(was);
                u32::try_from(len)
                    .unwrap_or(PANEL_SIDE_LIMIT)
                    .clamp(1, PANEL_SIDE_LIMIT)
            };
            let both = |(w, h)| (convert(w), convert(h));
            (self.w, self.h) = both((self.w, self.h));
            self.docked = self.docked.map(both);
            self.docked_flat = self.docked_flat.map(both);
        }
        self.scale_percent = Some(now);
        self.monitor_id.clone_from(&monitor.id);
        self
    }

    /// This geometry with the per-edge memory of `old` (the geometry it replaces on the same
    /// monitor): what `old` had for the edge it is leaving is kept, the current edge's is not.
    #[must_use]
    pub fn remembering(mut self, old: Option<&Self>) -> Self {
        let Some(old) = old else {
            return self;
        };
        let mut others = old.other_along.clone();
        if let (Some(edge), Some(along)) = (old.edge, old.along) {
            others.retain(|(e, _)| *e != edge);
            others.push((edge, along));
        }
        others.retain(|(e, _)| Some(*e) != self.edge);
        self.other_along = others;
        self.later = old.later.clone();
        self
    }

    /// The size the Panel was given while docked to `edge` or the edge opposite, if it ever was.
    #[must_use]
    pub fn docked_size(&self, edge: DockEdge) -> Option<(u32, u32)> {
        if edge.vertical() {
            self.docked
        } else {
            self.docked_flat
        }
    }

    /// Remembers `size` as the Panel's size while docked to `edge` or the edge opposite.
    pub fn set_docked_size(&mut self, edge: DockEdge, size: (u32, u32)) {
        if edge.vertical() {
            self.docked = Some(size);
        } else {
            self.docked_flat = Some(size);
        }
    }

    /// Where the Panel was last docked along `edge`: the live value when it is docked there, the
    /// remembered one otherwise.
    #[must_use]
    pub fn along_for(&self, edge: DockEdge) -> Option<i32> {
        if self.edge == Some(edge) {
            self.along
        } else {
            self.other_along
                .iter()
                .find(|(e, _)| *e == edge)
                .map(|(_, a)| *a)
        }
    }
}

/// Reads an edge name; anything else (a hand-edited or future value) is "not docked" rather
/// than a reason to drop the whole geometry list.
fn lenient_edge<'de, D>(deserializer: D) -> Result<Option<DockEdge>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// A screen edge the Panel can dock to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DockEdge {
    /// The left edge of the work area.
    Left,
    /// The right edge.
    Right,
    /// The top edge.
    Top,
    /// The bottom edge.
    Bottom,
}

impl DockEdge {
    /// Every edge, in the order Settings lists them.
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Top, Self::Bottom];

    /// The handle strip runs up and down (the Panel is docked to the left or the right).
    #[must_use]
    pub const fn vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    /// A name for the log.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

/// What makes a docked Panel slide out of its handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DockTrigger {
    /// The Panel never collapses to a handle.
    #[default]
    Off,
    /// Resting the pointer on the handle opens it.
    Hover,
    /// Clicking the handle opens it.
    Click,
    /// Either.
    Both,
}

impl DockTrigger {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [Self; 4] = [Self::Off, Self::Hover, Self::Click, Self::Both];

    /// Hovering the handle opens the Panel.
    #[must_use]
    pub const fn hover(self) -> bool {
        matches!(self, Self::Hover | Self::Both)
    }

    /// Clicking the handle opens the Panel.
    #[must_use]
    pub const fn click(self) -> bool {
        matches!(self, Self::Click | Self::Both)
    }
}

/// How long the pointer rests on the handle before the Panel opens, in milliseconds.
pub const HOVER_DELAY_MS: std::ops::RangeInclusive<u32> = 0..=2000;
/// How long the pointer is off the open Panel before it collapses, in milliseconds.
pub const LEAVE_DELAY_MS: std::ops::RangeInclusive<u32> = 0..=5000;

/// The edge dock (SPEC 5.1): a docked Panel collapses to a thin handle and slides out again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DockSettings {
    /// What opens the collapsed Panel; `off` keeps a docked Panel open.
    pub trigger: DockTrigger,
    /// Hover delay, 0 to 2000 ms (DESIGN.md: 150 ms).
    pub hover_delay_ms: u32,
    /// Leave delay, 0 to 5000 ms.
    pub leave_delay_ms: u32,
    /// A Panel docked left or right takes the work area's full height instead of keeping its own.
    pub full_edge: bool,
    /// Set once the trigger is this version's default or the user's choice. Absent in older
    /// files, whose `off` was the default and not a choice: [`DockSettings::sanitize`] turns
    /// that into `both`, at once when no Panel is docked and otherwise the next time the user
    /// docks one ([`docked_by_choice`](Self::docked_by_choice)).
    #[serde(default)]
    pub tucks_by_default: bool,
    /// A newer build's fields inside this one, written back untouched (see [`Settings::later`]).
    #[serde(flatten)]
    pub later: Later,
}

impl Default for DockSettings {
    fn default() -> Self {
        Self {
            trigger: DockTrigger::Both,
            hover_delay_ms: 150,
            leave_delay_ms: 400,
            full_edge: false,
            tucks_by_default: true,
            later: Later::new(),
        }
    }
}

impl DockSettings {
    /// Puts both delays in range, and gives a file from before the dock tucked by default
    /// that default. `docked` says whether a Panel is docked on any monitor: one docked under
    /// the old rules (often by a dock nobody asked for) stays open as it was, and does not
    /// turn into a tab on the first launch of this version.
    pub fn sanitize(&mut self, docked: bool) {
        if !(docked && self.trigger == DockTrigger::Off) {
            self.docked_by_choice();
        }
        self.hover_delay_ms = self
            .hover_delay_ms
            .clamp(*HOVER_DELAY_MS.start(), *HOVER_DELAY_MS.end());
        self.leave_delay_ms = self
            .leave_delay_ms
            .clamp(*LEAVE_DELAY_MS.start(), *LEAVE_DELAY_MS.end());
    }

    /// The user docked the Panel: from now on the trigger is theirs or this version's default,
    /// so an old file's `off` that nobody chose becomes `both`.
    pub fn docked_by_choice(&mut self) {
        if !self.tucks_by_default {
            if self.trigger == DockTrigger::Off {
                self.trigger = DockTrigger::Both;
            }
            self.tucks_by_default = true;
        }
    }

    /// The user picked `trigger` in Settings: a choice, whatever the file was before.
    pub fn choose(&mut self, trigger: DockTrigger) {
        self.trigger = trigger;
        self.tucks_by_default = true;
    }
}

/// What a global hotkey does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyAction {
    /// Show or hide the Panel.
    TogglePanel,
    /// Open the Picker at the caret.
    Picker,
    /// Start a screen capture.
    Capture,
    /// Paste the next item of the paste stack.
    PasteNext,
    /// Step the paste run back one item, so Paste next pastes the previous one again.
    PasteBack,
    /// Start the paste run over from its first item.
    PasteRestart,
}

impl HotkeyAction {
    /// Every action, in the order Settings lists them.
    pub const ALL: [Self; 6] = [
        Self::TogglePanel,
        Self::Picker,
        Self::Capture,
        Self::PasteNext,
        Self::PasteBack,
        Self::PasteRestart,
    ];

    /// The shortcuts a person is asked about (the first-run tour, Help's check): the ones a new
    /// install uses. Paste previous and Paste from the first are extras, off until chosen, that
    /// the Panel's buttons already cover.
    pub const CORE: [Self; 4] = [
        Self::TogglePanel,
        Self::Picker,
        Self::Capture,
        Self::PasteNext,
    ];

    /// The name this action goes by in the settings file's `shortcut_tips_shown`.
    #[must_use]
    pub const fn tip_key(self) -> &'static str {
        match self {
            Self::TogglePanel => "panel",
            Self::Picker => "picker",
            Self::Capture => "capture",
            Self::PasteNext => "paste-next",
            Self::PasteBack => "paste-back",
            Self::PasteRestart => "paste-restart",
        }
    }

    /// The chord of a new install and of "Reset" (SPEC §5; `docs/reviews/default-chords.md` says why
    /// the others avoid Ctrl+Alt, which is `AltGr` on many layouts). Capture gets one too, because an
    /// action with no chord and no suggestion stalls users (hub decision 2026-12-08); an install that
    /// has none keeps none (`legacy_chord`). Paste back and Paste restart are off: the Panel's
    /// buttons do the same, and two more chords nobody asked for would only take keys from other programs.
    #[must_use]
    pub const fn default_chord(self) -> &'static str {
        match self {
            Self::TogglePanel => "Ctrl+Shift+Y",
            Self::Picker => "Ctrl+Shift+Space",
            Self::Capture => "Ctrl+Alt+C",
            Self::PasteBack | Self::PasteRestart => "",
            Self::PasteNext => "Ctrl+Shift+U",
        }
    }

    /// The chord an install had before the Ctrl+Alt-free defaults: what an action gets when its
    /// setting is missing or unusable, so an existing install keeps what it had.
    #[must_use]
    const fn legacy_chord(self) -> &'static str {
        match self {
            Self::TogglePanel => "Ctrl+Alt+Space",
            Self::PasteNext => "Ctrl+Alt+V",
            Self::Picker | Self::PasteBack | Self::PasteRestart => self.default_chord(),
            Self::Capture => "",
        }
    }
}

/// The colour theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Follow Windows.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// How tall the item rows are (Settings > Appearance, the Main window's View menu, the command
/// palette). The Main lists follow it now; the Panel reads it once its redesign lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RowDensity {
    /// Two or three preview lines per row.
    #[default]
    Comfortable,
    /// One line per row.
    Compact,
}

/// Which side of the Target's text caret the Picker (and the fill form) opens on (Settings >
/// Panel). When it does not fit there, it opens on the opposite side; see
/// [`placement::place`](crate::placement::place).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PickerSide {
    /// Under the caret's line, one line clear of it.
    #[default]
    Below,
    /// Over the caret's line, one line clear of it.
    Above,
    /// To the right of the caret.
    Right,
    /// To the left of the caret.
    Left,
}

/// How the Panel lays its items out (Settings > Panel > Panel layout). One global choice, not per
/// list: a layout that changes when you switch tabs is a surprise in a two-second window. (The
/// store keeps each list's `ListView`; the Panel neither reads nor writes it.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelLayout {
    /// Two-line rows with a type tile (the default).
    #[default]
    List,
    /// Two columns of cards.
    Cards,
    /// One-line rows with the preview inline.
    Compact,
}

/// When the Panel's search field is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelSearch {
    /// Only the header icon; typing, Ctrl+F or the icon expands it.
    #[default]
    OnType,
    /// A field under the header at all times.
    Always,
}

/// Where the Panel's lists are switched: a tab row, or a menu on the board picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelSwitcher {
    /// A row of tabs under the header.
    #[default]
    Tabs,
    /// A menu opened from the header's board picker.
    Menu,
}

/// What a left click on the tray icon opens (Settings > Panel > Opening the Panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrayClick {
    /// The Panel.
    #[default]
    Panel,
    /// The Main window.
    Main,
}

/// Where a floating Panel opens when the hotkey shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelOpenAt {
    /// Where it was left.
    #[default]
    Last,
    /// At the mouse pointer.
    Mouse,
    /// At the Target's text cursor; falls back to the mouse when there is none.
    Caret,
}

/// What a click on a Panel item does (Settings > Panel > Clicking an item).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelClick {
    /// A single click uses the item: pastes into the Target, copies when there is none (the
    /// default).
    #[default]
    Single,
    /// A single click only selects; a double click uses it.
    Double,
    /// A single click pastes into the last app; with no Target it only selects.
    Paste,
}

/// What a middle click on a Panel item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelMiddleClick {
    /// Pins or unpins the item (the default).
    #[default]
    Pin,
    /// Opens the item's editor.
    Open,
    /// Nothing.
    Nothing,
}

/// What Enter does on the selected Panel item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelEnter {
    /// Uses it as a click does: pastes into the Target, copies when there is none (the default).
    #[default]
    Paste,
    /// Copies it to the clipboard only.
    Copy,
}

/// What a click on an item in the Main window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MainClick {
    /// A single click selects; a double click uses it (the default).
    #[default]
    Double,
    /// A single click uses it.
    Single,
}

/// The text size Snipdeck uses (Settings > Appearance), WCAG 1.4.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TextSize {
    /// Follow Windows' "Text size" (Settings > Accessibility).
    #[default]
    #[serde(rename = "system")]
    System,
    /// 100 %.
    #[serde(rename = "100")]
    P100,
    /// 125 %.
    #[serde(rename = "125")]
    P125,
    /// 150 %.
    #[serde(rename = "150")]
    P150,
    /// 175 %.
    #[serde(rename = "175")]
    P175,
    /// 200 %.
    #[serde(rename = "200")]
    P200,
    /// 225 % (the largest Windows text size).
    #[serde(rename = "225")]
    P225,
}

/// The smallest and largest text scale the UI is laid out for (Windows allows 100 % to 225 %).
pub const TEXT_SCALE: std::ops::RangeInclusive<f32> = 1.0..=2.25;

impl TextSize {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [Self; 7] = [
        Self::System,
        Self::P100,
        Self::P125,
        Self::P150,
        Self::P175,
        Self::P200,
        Self::P225,
    ];

    /// The fixed percentage, or `None` for "follow Windows".
    #[must_use]
    pub const fn percent(self) -> Option<u32> {
        match self {
            Self::System => None,
            Self::P100 => Some(100),
            Self::P125 => Some(125),
            Self::P150 => Some(150),
            Self::P175 => Some(175),
            Self::P200 => Some(200),
            Self::P225 => Some(225),
        }
    }

    /// The scale factor the UI uses: the fixed percentage, or `system` (Windows' text scale)
    /// for "System". Always inside [`TEXT_SCALE`], and 1.0 for a value that is not a number.
    #[must_use]
    pub fn scale(self, system: f32) -> f32 {
        #[allow(
            clippy::cast_precision_loss,
            reason = "a percentage up to 225 is exact in an f32"
        )]
        let wanted = self.percent().map_or(system, |p| p as f32 / 100.0);
        if wanted.is_nan() {
            1.0
        } else {
            wanted.clamp(*TEXT_SCALE.start(), *TEXT_SCALE.end())
        }
    }
}

/// What Snipdeck presses to paste into one program, or "never paste there".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProgramPaste {
    /// `Ctrl+V`: nearly every program.
    #[default]
    CtrlV,
    /// `Ctrl+Shift+V`: terminals that keep `Ctrl+V` for themselves.
    CtrlShiftV,
    /// `Shift+Insert`: terminals that do not accept `Ctrl+V`.
    ShiftInsert,
    /// Never paste: the item is copied instead.
    Never,
}

impl ProgramPaste {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [Self; 4] = [
        Self::CtrlV,
        Self::CtrlShiftV,
        Self::ShiftInsert,
        Self::Never,
    ];

    /// The key to press, or `None` for [`Never`](Self::Never).
    #[must_use]
    pub const fn key(self) -> Option<PasteKey> {
        match self {
            Self::CtrlV => Some(PasteKey::CtrlV),
            Self::CtrlShiftV => Some(PasteKey::CtrlShiftV),
            Self::ShiftInsert => Some(PasteKey::ShiftInsert),
            Self::Never => None,
        }
    }

    const fn of_key(key: PasteKey) -> Self {
        match key {
            PasteKey::CtrlV => Self::CtrlV,
            PasteKey::CtrlShiftV => Self::CtrlShiftV,
            PasteKey::ShiftInsert => Self::ShiftInsert,
        }
    }
}

/// How Snipdeck pastes into one program (Settings > Programs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramRule {
    /// The executable file name, lower case (`windowsterminal.exe`).
    pub exe: String,
    /// What to press there.
    pub paste: ProgramPaste,
    /// A newer build's fields inside this one, written back untouched (see [`Settings::later`]).
    #[serde(flatten)]
    pub later: Later,
}

/// The rules a new settings file starts with: the programs known to need another paste key.
fn builtin_program_rules() -> Vec<ProgramRule> {
    BUILTIN_PASTE_KEYS
        .iter()
        .map(|&(exe, key)| ProgramRule {
            exe: exe.to_owned(),
            paste: ProgramPaste::of_key(key),
            later: Later::new(),
        })
        .collect()
}

/// Reads the `programs` list element by element: one bad entry must not drop the rest, or a
/// "never paste" rule could be lost and auto-paste would go into a program the user excluded.
fn programs_from_value(value: &serde_json::Value) -> Option<Vec<ProgramRule>> {
    let items = value.as_array()?;
    Some(
        items
            .iter()
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .collect(),
    )
}

fn lenient_programs<'de, D>(deserializer: D) -> Result<Vec<ProgramRule>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(programs_from_value(&value).unwrap_or_else(builtin_program_rules))
}

/// Hotkeys as typed text (`Ctrl+Shift+Space`); empty means off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    /// [`HotkeyAction::TogglePanel`].
    pub toggle_panel: String,
    /// [`HotkeyAction::Picker`].
    pub picker: String,
    /// [`HotkeyAction::Capture`].
    pub capture: String,
    /// [`HotkeyAction::PasteNext`].
    pub paste_next: String,
    /// [`HotkeyAction::PasteBack`].
    pub paste_back: String,
    /// [`HotkeyAction::PasteRestart`].
    pub paste_restart: String,
    /// A newer build's fields inside this one, written back untouched (see [`Settings::later`]).
    #[serde(flatten)]
    pub later: Later,
}

impl Default for Hotkeys {
    /// The chords an install had before the Ctrl+Alt-free defaults: what a file that says
    /// nothing, or says something unusable, gets. A new install uses [`Hotkeys::new_install`].
    fn default() -> Self {
        Self {
            toggle_panel: HotkeyAction::TogglePanel.legacy_chord().into(),
            picker: HotkeyAction::Picker.legacy_chord().into(),
            capture: HotkeyAction::Capture.legacy_chord().into(),
            paste_next: HotkeyAction::PasteNext.legacy_chord().into(),
            paste_back: HotkeyAction::PasteBack.legacy_chord().into(),
            paste_restart: HotkeyAction::PasteRestart.legacy_chord().into(),
            later: Later::new(),
        }
    }
}

/// Each action and the name its chord has in the file.
const HOTKEY_KEYS: [(HotkeyAction, &str); 6] = [
    (HotkeyAction::TogglePanel, "toggle_panel"),
    (HotkeyAction::Picker, "picker"),
    (HotkeyAction::Capture, "capture"),
    (HotkeyAction::PasteNext, "paste_next"),
    (HotkeyAction::PasteBack, "paste_back"),
    (HotkeyAction::PasteRestart, "paste_restart"),
];

impl Hotkeys {
    /// The chords of a new install ([`HotkeyAction::default_chord`]).
    #[must_use]
    pub fn new_install() -> Self {
        Self {
            toggle_panel: HotkeyAction::TogglePanel.default_chord().into(),
            picker: HotkeyAction::Picker.default_chord().into(),
            capture: HotkeyAction::Capture.default_chord().into(),
            paste_next: HotkeyAction::PasteNext.default_chord().into(),
            paste_back: HotkeyAction::PasteBack.default_chord().into(),
            paste_restart: HotkeyAction::PasteRestart.default_chord().into(),
            later: Later::new(),
        }
    }

    /// Reads a `hotkeys` object one chord at a time: a missing or non-text chord gets its
    /// legacy chord and the others are kept. `None` when `value` is not an object.
    fn from_value(value: &serde_json::Value) -> Option<Self> {
        let map = value.as_object()?;
        let mut hotkeys = Self::default();
        for (action, key) in HOTKEY_KEYS {
            if let Some(text) = map.get(key).and_then(serde_json::Value::as_str) {
                text.clone_into(hotkeys.slot(action));
            }
        }
        // A newer build's chords are kept, as in a file whose fields all parse.
        hotkeys.later = map
            .iter()
            .filter(|(key, _)| !HOTKEY_KEYS.iter().any(|(_, known)| known == key))
            .map(|(key, v)| (key.clone(), v.clone()))
            .collect();
        Some(hotkeys)
    }

    pub(crate) fn slot(&mut self, action: HotkeyAction) -> &mut String {
        match action {
            HotkeyAction::TogglePanel => &mut self.toggle_panel,
            HotkeyAction::Picker => &mut self.picker,
            HotkeyAction::Capture => &mut self.capture,
            HotkeyAction::PasteNext => &mut self.paste_next,
            HotkeyAction::PasteBack => &mut self.paste_back,
            HotkeyAction::PasteRestart => &mut self.paste_restart,
        }
    }

    /// The configured chord for `action`: `None` when it is off or not a valid chord.
    #[must_use]
    pub fn chord(&self, action: HotkeyAction) -> Option<Chord> {
        let text = match action {
            HotkeyAction::TogglePanel => &self.toggle_panel,
            HotkeyAction::Picker => &self.picker,
            HotkeyAction::Capture => &self.capture,
            HotkeyAction::PasteNext => &self.paste_next,
            HotkeyAction::PasteBack => &self.paste_back,
            HotkeyAction::PasteRestart => &self.paste_restart,
        };
        text.parse().ok()
    }
}

/// The values of the array stored under `key` in a settings file that is not valid JSON, read
/// up to the point where the text stops making sense (a file cut short keeps the values before
/// the cut).
fn salvage_array(text: &str, key: &str) -> Vec<serde_json::Value> {
    let quoted = format!("\"{key}\"");
    let Some(at) = text.find(&quoted) else {
        return Vec::new();
    };
    let rest = text[at + quoted.len()..].trim_start();
    let Some(rest) = rest.strip_prefix(':') else {
        return Vec::new();
    };
    let Some(mut rest) = rest.trim_start().strip_prefix('[') else {
        return Vec::new();
    };
    let mut values = Vec::new();
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        if rest.is_empty() || rest.starts_with(']') {
            break;
        }
        let mut stream = serde_json::Deserializer::from_str(rest).into_iter::<serde_json::Value>();
        let Some(Ok(value)) = stream.next() else {
            break;
        };
        let used = stream.byte_offset();
        values.push(value);
        rest = &rest[used..];
    }
    values
}

/// The `no_paste_apps` entry: a list read element by element, or one bare name; `None` when it is absent or odd.
fn no_paste_names(map: &serde_json::Map<String, serde_json::Value>) -> Option<Vec<String>> {
    match map.get("no_paste_apps")? {
        serde_json::Value::Array(items) => Some(
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
        ),
        serde_json::Value::String(one) => Some(vec![one.clone()]),
        _ => None,
    }
}

/// The "never paste" programs of a settings file that is not valid JSON: both the current
/// `programs` rules and the `no_paste_apps` names an older version wrote.
fn salvage_no_paste(text: &str) -> (Vec<ProgramRule>, Vec<String>) {
    let rules = programs_from_value(&serde_json::Value::Array(salvage_array(text, "programs")))
        .unwrap_or_default();
    let names = salvage_array(text, "no_paste_apps")
        .into_iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    (rules, names)
}

/// Where the Main window sat when it was last moved or resized, in physical pixels in desktop
/// coordinates (the outer frame, as the OS reports it). While maximised the rectangle is the
/// restored (normal) place and `maximized` is set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlace {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
    /// The window was maximised.
    pub maximized: bool,
    /// A newer build's fields inside this one, written back untouched (see [`Settings::later`]).
    #[serde(flatten)]
    pub later: Later,
}

impl WindowPlace {
    /// Smallest width or height worth restoring; anything less is a minimised or broken frame.
    pub const MIN_SIDE: u32 = 200;
}

/// The colour the Colours tab starts on (`accent.default`).
pub const DEFAULT_COLOUR: &str = "#2870d4";

/// How many non-list sections keep a sort in the settings.
const SECTION_SORTS_MAX: usize = 500;

/// The user's settings.
#[allow(
    clippy::struct_excessive_bools,
    reason = "one field per setting; they are independent switches, not a state"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// File format version, for forward migration.
    pub version: u32,
    /// Global hotkeys.
    pub hotkeys: Hotkeys,
    /// Colour theme.
    pub theme: Theme,
    /// Accent colour.
    pub accent: crate::accent::AccentChoice,
    /// Interface language as a locale tag (`de`, `pt-BR`); empty follows Windows.
    pub language: String,
    /// Start with Windows.
    pub autostart: bool,
    /// Closing the main window hides it to the tray instead of quitting.
    pub close_to_tray: bool,
    /// Unlock the library with Windows Hello (needs a master password; the password
    /// stays the fallback). Off by default.
    pub hello_unlock: bool,
    /// The Windows Hello copy of the data key as stored text (`SealedKey::to_stored`), so Hello
    /// can unlock after a restart. Empty: none. It opens nothing without a signature from the
    /// Hello credential; the controller writes and clears it, no setting screen shows it.
    pub hello_copy: String,
    /// This library's own Windows Hello key: its id and a mark of the data folder it was made in
    /// (`id:mark`). Empty: none yet, and a stored copy was then made with the key all libraries
    /// shared. Not a secret; written by the controller, no setting screen shows it.
    pub hello_key: String,
    /// "Save contents to Snipdeck" and "Save path to Snipdeck" in Explorer's right-click menu. On by
    /// default: an install that has never stored the choice gets them.
    pub explorer_menu: bool,
    /// The data folder in which the user switched the Explorer entries on: read only for a library
    /// that is not the usual one (`--data-dir`), which changes them only then.
    pub explorer_menu_here: String,
    /// The same for "Start with Windows".
    pub autostart_here: String,
    /// The folder a library that could not be opened was moved to, until the notice in Main is
    /// dismissed; empty when there is none.
    pub set_aside_notice: String,
    /// Whether there was a backup to restore when it was moved.
    pub set_aside_has_backup: bool,
    /// The Panel has a taskbar button (and an Alt+Tab entry). Off by default: the tray icon and
    /// the panel shortcut bring it back.
    pub panel_in_taskbar: bool,
    /// An unpinned Panel hides when another app takes the foreground. A pinned Panel and the
    /// Main window never hide this way.
    pub panel_hide_on_blur: bool,
    /// The Panel's pin is on (always on top): remembered between runs.
    pub panel_pinned: bool,
    /// The board Snipdeck opens on, as its id text; empty (or a board that is gone) is the first.
    pub start_board: String,
    /// The list the Panel was left on, as its id text: it opens there again. Empty (or a list
    /// that is gone) is the first list of the first board.
    pub panel_list: String,
    /// "Take screenshot" leaves the Panel on screen while the snipping overlay is up. Off
    /// (the default): the Panel hides until the picture is taken, so it is not in front of
    /// the overlay.
    pub screenshot_keep_panel: bool,
    /// The one-time "Snipdeck is still running" toast has been shown (the first time the Panel
    /// hid itself by the close button or by losing focus).
    pub hide_hint_shown: bool,
    /// The one-time Store-build reminder that uninstalling removes the library has been shown
    /// (`store_data`, PLATFORM-33).
    pub store_data_reminded: bool,
    /// Panel width in logical pixels.
    pub panel_width: u32,
    /// How many daily backups to keep (1 to 60).
    pub backups_keep: u32,
    /// The folder backups are written to; empty is `<data folder>/backups`. A second disk or a
    /// synced folder keeps them when the library's disk is lost (a backup is one finished file
    /// written by rename, so a sync client never sees half of one).
    pub backup_folder: String,
    /// How many days deleted things stay in the Trash before they are removed (1 to 365).
    pub trash_days: u32,
    /// Animations are off even when Windows' "Animation effects" is on.
    pub reduce_motion: bool,
    /// The text size: follow Windows, or a fixed percentage (WCAG 1.4.4).
    pub text_size: TextSize,
    /// Seconds after copying a sensitive item before the clipboard is cleared (0 = never).
    pub clipboard_clear_secs: u32,
    /// Typed abbreviations expand into their snippet in any app (Settings > Typing). Off until the
    /// user asks: while off, no keyboard hook is installed.
    pub expand_triggers: bool,
    /// A hint at the caret offers a snippet after two characters that start a trigger. Off until
    /// the user asks; it uses the same keyboard hook as `expand_triggers`.
    pub suggest_triggers: bool,
    /// How a bare `{date}` is written (Settings > Typing). Windows regional until the user picks
    /// another; a file from before the setting has none and reads as that.
    pub date_format: MomentFormat,
    /// How a bare `{time}` is written.
    pub time_format: MomentFormat,
    /// How a bare `{datetime}` is written.
    pub datetime_format: MomentFormat,
    /// Where the Panel sat on each monitor it was moved or resized on; wins over `panel_width`
    /// there. Absent in older files.
    pub panel_geometry: Vec<PanelGeometry>,
    /// Where the Main window was left; absent until it has been moved or resized.
    pub main_window: Option<WindowPlace>,
    /// The Main sidebar's width in logical pixels at 100 % text size (200 to 320); the text
    /// scale is added on top when it is drawn.
    pub main_sidebar_width: u32,
    /// The Main sidebar is collapsed to its icon rail (Ctrl+B).
    pub main_sidebar_collapsed: bool,
    /// The Main window's Detail pane is on (View menu); it shows only while the window is wide.
    pub main_detail_open: bool,
    /// The Detail pane's width in logical pixels at 100 % text size (240 to 560).
    pub main_detail_width: u32,
    /// The sort of the Main window's sections that are not a list (a list keeps its own in the
    /// library): `all`, `pinned` and `tag:<id>`, each a sort word (`name`, `modified-reversed`).
    /// Absent in older files, and a section with no entry is in manual order.
    pub section_sorts: std::collections::BTreeMap<String, String>,
    /// How Snipdeck pastes into each program, lower-case executable name first: the paste key,
    /// or "never paste" (SPEC §5.8). A program with no rule gets `Ctrl+V`. A new file starts
    /// with the programs known to need another key.
    #[serde(deserialize_with = "lenient_programs")]
    pub programs: Vec<ProgramRule>,
    /// The programs whose rule is [`ProgramPaste::Never`], derived by [`Settings::sanitize`]
    /// and never written. Older files wrote this list: it is read once, folded into
    /// `programs` on load, and then only mirrors them for the code that routes a paste.
    #[serde(skip_serializing)]
    pub no_paste_apps: Vec<String>,
    /// The Recent inbox is on: Snipdeck keeps the text you copy (SPEC 5.6). Off until the user
    /// says Yes (Store policy 10.5: opt in), so it is off in a new install, in
    /// [`Settings::default`] and for any file that does not say true.
    pub recent_history: bool,
    /// The user has answered "Keep a Recent list of what you copy?" (or set the Settings switch),
    /// so the first-run question is not asked again. Together with `recent_history` this is the
    /// three states: never chosen (asks), on, off.
    ///
    /// Migration: a file without this field means the user never answered, because the
    /// question did not exist, and an older file cannot tell an explicit choice from the old
    /// default that was written with every save. So a missing field is "ask", and
    /// [`Settings::from_json`] then reads `recent_history` as off until the answer is Yes: an
    /// upgrade where the user never chose is asked, and nothing is kept before they say Yes.
    pub recent_history_asked: bool,
    /// "Pause history" (tray) is on. Saved, so a restart does not resume collecting by itself.
    pub recent_paused: bool,
    /// Keep at most this many Recent entries (bounded by [`RECENT_MAX_ENTRIES`]).
    pub recent_max_entries: u32,
    /// Keep a Recent entry at most this many days (bounded by [`RECENT_MAX_DAYS`]).
    pub recent_max_days: u32,
    /// Minutes without use before a master password locks the library (bounded by
    /// [`IDLE_LOCK_MINUTES`]).
    pub idle_lock_minutes: u32,
    /// Executable names that are never kept in the Recent inbox (lower case).
    pub no_history_apps: Vec<String>,
    /// Keep a Recent copy whose source program is unknown. Off by default: a copy with no
    /// known source could come from a password manager, so it is skipped.
    pub recent_keep_unknown_source: bool,
    /// The edge dock: when a docked Panel collapses to a handle, and the delays.
    pub dock: DockSettings,
    /// The welcome tour has been finished or skipped. Absent (false) in older files; the tour
    /// is shown on a first run only, see [`Settings::tour_due`].
    pub onboarded: bool,
    /// The one-time "Snipdeck is running" notice of a hidden start has been shown.
    pub running_notice_seen: bool,
    /// The ids of the one-time hints already shown (`hints::Hint::id`): a hint is written here the moment it shows and
    /// never shows again. Unknown ids are kept, so a newer version's hints stay seen after a downgrade.
    pub hints_seen: Vec<String>,
    /// The global shortcuts the one-time "Tip: {action} is {chord}" toast has been shown for, by
    /// [`HotkeyAction::tip_key`]. Absent (empty) in older files.
    pub shortcut_tips_shown: Vec<String>,
    /// The item editor's "More options" (Kind, Title, Colour, Tags, Privacy) is open.
    pub editor_more_open: bool,
    /// The Panel's rows show their 1 to 9 quick-use numbers (the keys work either way).
    pub show_numbers: bool,
    /// The Panel shows its Symbols tab (emoji, kaomoji and icons). On by default; off puts the
    /// tab row back to the clock tab alone, and the palette's "Symbols" does nothing.
    pub show_symbols_tab: bool,
    /// How tall the item rows are: comfortable (preview lines) or compact (one line).
    pub row_density: RowDensity,
    /// Which side of the caret the Picker opens on.
    pub picker_side: PickerSide,
    /// With nothing typed, the Picker lists first what was used in the program in front.
    pub picker_app_first: bool,
    /// What was used in which program, kept while `picker_app_first` is on.
    pub picker_app_uses: Vec<crate::app_uses::AppUse>,
    /// The Panel's layout: List, Cards or Compact (one setting for every list).
    pub panel_layout: PanelLayout,
    /// When the Panel's search field shows.
    pub panel_search: PanelSearch,
    /// Whether the Panel switches lists with tabs or a menu.
    pub panel_switcher: PanelSwitcher,
    /// What a left click on the tray icon opens.
    pub tray_click: TrayClick,
    /// A double click on the tray icon opens the Main window. On by default. Off, a single click
    /// acts at once instead of waiting out the double-click time, and a double click does nothing
    /// of its own.
    pub tray_double_click_opens: bool,
    /// Where a floating Panel opens (ignored while it is docked).
    pub panel_open_at: PanelOpenAt,
    /// What a click on a Panel item does.
    pub panel_click: PanelClick,
    /// What a middle click on a Panel item does.
    pub panel_middle_click: PanelMiddleClick,
    /// What Enter on the selected Panel item does.
    pub panel_enter: PanelEnter,
    /// What a click on an item in the Main window does.
    pub main_click: MainClick,
    /// A floating Panel that is not pinned hides after a paste or copy. On for a new install
    /// ([`Settings::new_install`]); off in [`Settings::default`] and for any file that does not
    /// say true.
    pub panel_hide_after_use: bool,
    /// With "Start with Windows": show the Panel at sign-in instead of staying in the tray. Kept
    /// when autostart is off; [`Settings::starts_visible`] says whether it takes effect.
    pub panel_start_visible: bool,
    /// The symbols the user used last, newest first, at most 24 (the Symbols tab's Recent strip).
    pub symbols_recent: Vec<snipdeck_symbols::RecentEntry>,
    /// The skin tone emoji with tones are pasted in: 0 the default yellow, 1 to 5 light to dark.
    pub symbol_tone: u8,
    /// The side, in pixels, of an icon copied or saved as a PNG (one of [`ICON_PNG_SIZES`]).
    pub symbol_icon_px: u32,
    /// An icon picture is drawn in dark ink (safe on a white document) instead of the theme's text colour.
    pub symbol_icon_dark_ink: bool,
    /// The Panel shows its Colours tab (picker, formats, schemes, contrast). On by default.
    pub show_colours_tab: bool,
    /// The colours used last, newest first, at most 24 (the Colours tab's "Recently used" strip).
    pub colours_recent: Vec<snipdeck_colour::RecentColour>,
    /// The format a colour is copied and saved in by default (never `Name`: it is lossy).
    pub colour_format: snipdeck_colour::Format,
    /// The colour the Colours tab shows, `#rrggbb[aa]`; restored when the tab opens.
    pub colour_current: String,
    /// The second colour of the contrast section, `#rrggbb[aa]`.
    pub colour_contrast_with: String,
    /// The scheme the Colours tab lays out.
    pub colour_scheme: snipdeck_colour::Scheme,
    /// The picker (wheel or square) is open in the Colours tab.
    pub colour_adjust_open: bool,
    /// Which picker surface shows.
    pub colour_picker_style: snipdeck_colour::PickerStyle,
    /// Which channel set the Values row edits.
    pub colour_input_model: snipdeck_colour::InputModel,
    /// A colour picked from the screen is copied at once.
    pub colour_copy_on_pick: bool,
    /// The list saved colours go to (`ListId` text); `None` or a deleted list: the next save makes one.
    pub colour_save_list: Option<String>,
    /// The list the "Saved" section of the Colours tab shows (`ListId` text); `None` or a deleted
    /// list: the home list.
    pub colour_shown_list: Option<String>,
    /// The home list an older version named "Colours" has been checked once and renamed to
    /// "Saved colours" when it still carried the old default: never renamed again.
    pub colours_list_renamed: bool,
    /// The top-level fields this build does not know, as the file had them: a newer build wrote
    /// them, and they are written back untouched, so running an older build (a portable copy on
    /// two PCs, a rollback) does not drop the newer build's settings (audit A1-6).
    #[serde(flatten)]
    pub later: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Top-level keys that older builds wrote and no build reads: dropped on load, never written
/// back as a newer build's fields.
const RETIRED_KEYS: [&str; 5] = [
    "licence",
    "licence_key",
    "tier",
    "supporter",
    "entitlements",
];

/// The top-level fields of `value` that [`Settings`] does not know, for a file one of whose known
/// fields did not parse (the whole-file read failed, so its own `later` was never filled). A field
/// read alone tells: an unknown one lands in `later`, a known one does not, and a known one
/// of the wrong type fails.
fn unknown_fields(
    value: &serde_json::Value,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let Some(map) = value.as_object() else {
        return std::collections::BTreeMap::new();
    };
    map.iter()
        .filter(|(name, v)| {
            let mut alone = serde_json::Map::new();
            alone.insert((*name).clone(), (*v).clone());
            serde_json::from_value::<Settings>(serde_json::Value::Object(alone))
                .is_ok_and(|s| s.later.contains_key(*name))
        })
        .map(|(name, v)| (name.clone(), v.clone()))
        .collect()
}

impl Default for Settings {
    /// The values an install had before the new-install defaults: what every fallback uses (a
    /// field a file leaves out or gets wrong, a damaged or unreadable file). Only a missing file
    /// gets [`Settings::new_install`], so nobody's Recent inbox or chords change by accident.
    fn default() -> Self {
        Self {
            version: VERSION,
            hotkeys: Hotkeys::default(),
            theme: Theme::System,
            accent: crate::accent::AccentChoice::default(),
            language: String::new(),
            autostart: false,
            close_to_tray: true,
            hello_unlock: false,
            hello_copy: String::new(),
            hello_key: String::new(),
            explorer_menu: true,
            explorer_menu_here: String::new(),
            autostart_here: String::new(),
            set_aside_notice: String::new(),
            set_aside_has_backup: false,
            panel_in_taskbar: false,
            panel_hide_on_blur: true,
            panel_pinned: true,
            start_board: String::new(),
            panel_list: String::new(),
            screenshot_keep_panel: false,
            hide_hint_shown: false,
            store_data_reminded: false,
            panel_width: PANEL_WIDTH_DEFAULT,
            backups_keep: BACKUPS_KEEP_DEFAULT,
            backup_folder: String::new(),
            trash_days: TRASH_DAYS_DEFAULT,
            reduce_motion: false,
            text_size: TextSize::System,
            clipboard_clear_secs: CLIPBOARD_CLEAR_SECS_DEFAULT,
            expand_triggers: false,
            suggest_triggers: false,
            date_format: MomentFormat::default(),
            time_format: MomentFormat::default(),
            datetime_format: MomentFormat::default(),
            panel_geometry: Vec::new(),
            main_window: None,
            main_sidebar_width: MAIN_SIDEBAR_WIDTH_DEFAULT,
            main_sidebar_collapsed: false,
            main_detail_open: true,
            main_detail_width: MAIN_DETAIL_WIDTH_DEFAULT,
            section_sorts: std::collections::BTreeMap::new(),
            programs: builtin_program_rules(),
            no_paste_apps: Vec::new(),
            recent_history: false,
            recent_history_asked: false,
            recent_paused: false,
            recent_max_entries: RECENT_MAX_ENTRIES_DEFAULT,
            recent_max_days: RECENT_MAX_DAYS_DEFAULT,
            idle_lock_minutes: IDLE_LOCK_MINUTES_DEFAULT,
            no_history_apps: Vec::new(),
            recent_keep_unknown_source: false,
            dock: DockSettings::default(),
            onboarded: false,
            running_notice_seen: false,
            hints_seen: Vec::new(),
            shortcut_tips_shown: Vec::new(),
            editor_more_open: false,
            show_numbers: true,
            show_symbols_tab: true,
            row_density: RowDensity::Comfortable,
            picker_side: PickerSide::Below,
            picker_app_first: true,
            picker_app_uses: Vec::new(),
            panel_layout: PanelLayout::List,
            panel_search: PanelSearch::OnType,
            panel_switcher: PanelSwitcher::Tabs,
            tray_click: TrayClick::Panel,
            tray_double_click_opens: true,
            panel_open_at: PanelOpenAt::Last,
            panel_click: PanelClick::Single,
            panel_middle_click: PanelMiddleClick::Pin,
            panel_enter: PanelEnter::Paste,
            main_click: MainClick::Double,
            panel_hide_after_use: false,
            panel_start_visible: false,
            symbols_recent: Vec::new(),
            symbol_tone: 0,
            symbol_icon_px: 64,
            symbol_icon_dark_ink: true,
            show_colours_tab: true,
            colours_recent: Vec::new(),
            colour_format: snipdeck_colour::Format::Hex,
            colour_current: DEFAULT_COLOUR.to_owned(),
            colour_contrast_with: "#ffffff".to_owned(),
            colour_scheme: snipdeck_colour::Scheme::Complementary,
            colour_adjust_open: true,
            colour_picker_style: snipdeck_colour::PickerStyle::Square,
            colour_input_model: snipdeck_colour::InputModel::Hex,
            colour_copy_on_pick: true,
            colour_save_list: None,
            colour_shown_list: None,
            colours_list_renamed: false,
            later: std::collections::BTreeMap::new(),
        }
    }
}

impl Settings {
    /// The Settings page's sections 0 to 6 can be reset; Backups and Support hold actions on the user's
    /// data, not preferences.
    ///
    /// Puts what section `section` of the Settings page shows back to a new install's values and leaves
    /// every other setting alone. Left out on purpose: "Start with Windows" and the Explorer
    /// right-click entries (they register with the system) and "Unlock with Windows Hello" (a security choice), which keep their own switches.
    pub fn reset_section(&mut self, section: i32) {
        self.restore_section(section, Self::new_install());
    }

    /// Copies what section `section` shows from `from` and leaves every other setting alone: a
    /// reset takes the new-install values, and the Undo of a reset takes the values it replaced
    /// (audit 4 M7).
    pub fn restore_section(&mut self, section: i32, from: Self) {
        let d = from;
        match section {
            // A newer build's fields inside a section outlive its reset.
            0 => {
                let later = std::mem::take(&mut self.hotkeys.later);
                self.hotkeys = d.hotkeys;
                self.hotkeys.later = later;
            }
            1 => {
                self.theme = d.theme;
                self.accent = d.accent;
                self.language = d.language;
                self.reduce_motion = d.reduce_motion;
                self.text_size = d.text_size;
                self.row_density = d.row_density;
                self.main_click = d.main_click;
            }
            2 => {
                self.colour_copy_on_pick = d.colour_copy_on_pick;
                self.panel_layout = d.panel_layout;
                self.panel_search = d.panel_search;
                self.panel_switcher = d.panel_switcher;
                self.panel_width = d.panel_width;
                self.show_colours_tab = d.show_colours_tab;
                self.show_numbers = d.show_numbers;
                self.show_symbols_tab = d.show_symbols_tab;
            }
            3 => {
                self.close_to_tray = d.close_to_tray;
                let later = std::mem::take(&mut self.dock.later);
                self.dock = d.dock;
                self.dock.later = later;
                self.panel_click = d.panel_click;
                self.panel_enter = d.panel_enter;
                self.panel_hide_after_use = d.panel_hide_after_use;
                self.panel_hide_on_blur = d.panel_hide_on_blur;
                self.panel_in_taskbar = d.panel_in_taskbar;
                self.panel_middle_click = d.panel_middle_click;
                self.panel_open_at = d.panel_open_at;
                self.panel_start_visible = d.panel_start_visible;
                self.picker_side = d.picker_side;
                self.picker_app_first = d.picker_app_first;
                self.screenshot_keep_panel = d.screenshot_keep_panel;
                self.tray_click = d.tray_click;
                self.tray_double_click_opens = d.tray_double_click_opens;
            }
            4 => {
                self.clipboard_clear_secs = d.clipboard_clear_secs;
                self.idle_lock_minutes = d.idle_lock_minutes;
                self.recent_keep_unknown_source = d.recent_keep_unknown_source;
                self.recent_max_days = d.recent_max_days;
                self.recent_max_entries = d.recent_max_entries;
                self.no_history_apps = d.no_history_apps;
            }
            5 => {
                self.programs = d.programs;
                self.no_paste_apps = d.no_paste_apps;
            }
            6 => {
                self.expand_triggers = d.expand_triggers;
                self.suggest_triggers = d.suggest_triggers;
                self.date_format = d.date_format;
                self.time_format = d.time_format;
                self.datetime_format = d.datetime_format;
            }
            _ => {}
        }
    }
}

impl Settings {
    /// The settings of a new install, used only where there is no settings file: Recent off and
    /// not yet asked (the Panel asks on first run), the Ctrl+Alt-free chords, the Panel unpinned and hiding after a paste or copy.
    #[must_use]
    pub fn new_install() -> Self {
        Self {
            hotkeys: Hotkeys::new_install(),
            panel_hide_after_use: true,
            // Unpinned, or hide-after-use and hide-on-blur would never fire on a new install.
            panel_pinned: false,
            ..Self::default()
        }
    }

    /// The format a bare placeholder of `kind` is written with (Settings > Typing).
    #[must_use]
    pub const fn moment_format(&self, kind: MomentKind) -> &MomentFormat {
        match kind {
            MomentKind::Date => &self.date_format,
            MomentKind::Time => &self.time_format,
            MomentKind::DateTime => &self.datetime_format,
        }
    }

    /// The same, to change.
    pub const fn moment_format_mut(&mut self, kind: MomentKind) -> &mut MomentFormat {
        match kind {
            MomentKind::Date => &mut self.date_format,
            MomentKind::Time => &mut self.time_format,
            MomentKind::DateTime => &mut self.datetime_format,
        }
    }

    /// Whether the welcome tour opens by itself: it has not been seen and the library is empty.
    /// A settings file from before the tour has no `onboarded` field, so a library that already
    /// holds items counts as onboarded.
    #[must_use]
    pub const fn tour_due(&self, library_is_empty: bool) -> bool {
        !self.onboarded && library_is_empty
    }

    /// Whether Snipdeck shows the Panel (instead of staying in the tray) when Windows starts it:
    /// "Show the Panel" only has an effect together with "Start with Windows".
    #[must_use]
    pub const fn starts_visible(&self) -> bool {
        self.autostart && self.panel_start_visible
    }

    /// The sorts of the Main window's non-list sections that are valid; the rest is dropped by
    /// [`sanitize`](Self::sanitize).
    #[must_use]
    pub fn section_sorts(&self) -> std::collections::BTreeMap<String, snipdeck_core::Sort> {
        self.section_sorts
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), snipdeck_core::Sort::from_key(v).ok()?)))
            .collect()
    }

    /// Sets the sort of the section stored under `key` (manual removes the entry).
    pub fn set_section_sort(&mut self, key: &str, sort: snipdeck_core::Sort) {
        if sort.is_manual() {
            self.section_sorts.remove(key);
        } else {
            self.section_sorts.insert(key.to_owned(), sort.key());
        }
        self.sanitize_section_sorts();
    }

    /// Drops the entries that name no section or hold a word no sort has, and keeps at most
    /// [`SECTION_SORTS_MAX`] (a tag's view is stored by its id, and tags come and go).
    fn sanitize_section_sorts(&mut self) {
        self.section_sorts.retain(|key, word| {
            let known = key == "all"
                || key == "pinned"
                || key
                    .strip_prefix("tag:")
                    .is_some_and(|id| id.parse::<snipdeck_core::TagId>().is_ok());
            known && snipdeck_core::Sort::from_key(word).is_ok_and(|s| !s.is_manual())
        });
        while self.section_sorts.len() > SECTION_SORTS_MAX {
            self.section_sorts.pop_first();
        }
    }

    /// Reads settings from JSON. Never fails: text that is not JSON gives the defaults, and a
    /// field of the wrong type or an out-of-range value gives that field's default.
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        let mut settings = serde_json::from_str::<Self>(text)
            .or_else(|_| {
                // One bad field must not reset the rest: keep every field that parses.
                let value: serde_json::Value = serde_json::from_str(text)?;
                let mut kept = Self::from_fields(&value);
                kept.later = unknown_fields(&value);
                // A newer build's version number is kept with its fields.
                if let Some(version) = value.get("version").and_then(serde_json::Value::as_u64) {
                    kept.version = u32::try_from(version).unwrap_or(kept.version);
                }
                Ok::<_, serde_json::Error>(kept)
            })
            .unwrap_or_else(|_| {
                // Not JSON (a truncated write, say). The exclusion list is a safety setting:
                // keep the rules and names that can still be read rather than pasting into
                // every app.
                let (rules, names) = salvage_no_paste(text);
                Self {
                    programs: if rules.is_empty() {
                        builtin_program_rules()
                    } else {
                        rules
                    },
                    no_paste_apps: names,
                    ..Self::default()
                }
            });
        // Never answered means off, whatever an older file says (see `recent_history_asked`).
        settings.recent_history &= settings.recent_history_asked;
        settings.fold_legacy_no_paste();
        // Keys an older build wrote and no build reads any more are not a newer build's fields.
        settings
            .later
            .retain(|key, _| !RETIRED_KEYS.contains(&key.as_str()));
        settings.sanitize();
        settings
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one flat list of the file's fields, each a single line"
    )]
    fn from_fields(value: &serde_json::Value) -> Self {
        let mut settings = Self::default();
        let Some(map) = value.as_object() else {
            return settings;
        };
        macro_rules! field {
            ($name:ident) => {
                if let Some(v) = map
                    .get(stringify!($name))
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                {
                    settings.$name = v;
                }
            };
        }
        if let Some(hotkeys) = map.get("hotkeys").and_then(Hotkeys::from_value) {
            settings.hotkeys = hotkeys;
        }
        field!(theme);
        field!(accent);
        field!(language);
        field!(autostart);
        field!(close_to_tray);
        field!(hello_unlock);
        field!(hello_copy);
        field!(hello_key);
        field!(explorer_menu);
        field!(explorer_menu_here);
        field!(autostart_here);
        field!(set_aside_notice);
        field!(set_aside_has_backup);
        field!(panel_in_taskbar);
        field!(panel_hide_on_blur);
        field!(panel_pinned);
        field!(start_board);
        field!(panel_list);
        field!(screenshot_keep_panel);
        field!(hide_hint_shown);
        field!(store_data_reminded);
        field!(panel_width);
        field!(backups_keep);
        field!(backup_folder);
        field!(trash_days);
        field!(reduce_motion);
        field!(text_size);
        field!(clipboard_clear_secs);
        field!(expand_triggers);
        field!(suggest_triggers);
        field!(date_format);
        field!(time_format);
        field!(datetime_format);
        field!(panel_geometry);
        field!(main_window);
        field!(main_sidebar_width);
        field!(main_sidebar_collapsed);
        field!(main_detail_open);
        field!(main_detail_width);
        field!(section_sorts);
        if let Some(rules) = map.get("programs").and_then(programs_from_value) {
            settings.programs = rules;
        }
        // Element by element: one bad entry must not drop the whole list, or auto-paste would
        // go into the apps the user excluded.
        if let Some(names) = no_paste_names(map) {
            settings.no_paste_apps = names;
        }
        field!(recent_history);
        field!(recent_history_asked);
        field!(recent_paused);
        field!(recent_max_entries);
        field!(recent_max_days);
        field!(idle_lock_minutes);
        field!(no_history_apps);
        field!(recent_keep_unknown_source);
        field!(dock);
        field!(onboarded);
        field!(running_notice_seen);
        field!(hints_seen);
        field!(shortcut_tips_shown);
        field!(editor_more_open);
        field!(show_numbers);
        field!(show_symbols_tab);
        field!(row_density);
        field!(picker_side);
        field!(picker_app_first);
        field!(picker_app_uses);
        field!(panel_layout);
        field!(panel_search);
        field!(panel_switcher);
        field!(tray_click);
        field!(tray_double_click_opens);
        field!(panel_open_at);
        field!(panel_click);
        field!(panel_middle_click);
        field!(panel_enter);
        field!(main_click);
        field!(symbols_recent);
        field!(symbol_tone);
        field!(symbol_icon_px);
        field!(symbol_icon_dark_ink);
        settings.colour_fields(map);
        field!(panel_hide_after_use);
        field!(panel_start_visible);
        settings
    }

    /// The Colours tab's fields, read one by one like the rest of [`Self::from_fields`].
    fn colour_fields(&mut self, map: &serde_json::Map<String, serde_json::Value>) {
        macro_rules! colour_field {
            ($name:ident) => {
                if let Some(v) = map
                    .get(stringify!($name))
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                {
                    self.$name = v;
                }
            };
        }
        colour_field!(show_colours_tab);
        // One bad recent must not drop the rest (`sanitize` drops the one whose hex is no colour).
        if let Some(serde_json::Value::Array(items)) = map.get("colours_recent") {
            self.colours_recent = items
                .iter()
                .filter_map(|v| {
                    serde_json::from_value::<snipdeck_colour::RecentColour>(v.clone()).ok()
                })
                .collect();
        }
        colour_field!(colour_format);
        colour_field!(colour_current);
        colour_field!(colour_contrast_with);
        colour_field!(colour_scheme);
        colour_field!(colour_adjust_open);
        colour_field!(colour_picker_style);
        colour_field!(colour_input_model);
        colour_field!(colour_copy_on_pick);
        colour_field!(colour_save_list);
        colour_field!(colour_shown_list);
        colour_field!(colours_list_renamed);
    }

    /// Turns the names an older file kept in `no_paste_apps` into "never paste" rules. Only on
    /// load: afterwards the field is a mirror of `programs`.
    fn fold_legacy_no_paste(&mut self) {
        for name in std::mem::take(&mut self.no_paste_apps) {
            let exe = name.trim().to_ascii_lowercase();
            if exe.is_empty() {
                continue;
            }
            match self
                .programs
                .iter_mut()
                .find(|r| r.exe.trim().eq_ignore_ascii_case(&exe))
            {
                Some(rule) => rule.paste = ProgramPaste::Never,
                None => self.programs.push(ProgramRule {
                    exe,
                    paste: ProgramPaste::Never,
                    later: Later::new(),
                }),
            }
        }
    }

    /// Where backups are written and read: the chosen folder, else `<data folder>/backups`.
    #[must_use]
    pub fn backup_folder(&self, data_dir: &std::path::Path) -> std::path::PathBuf {
        if self.backup_folder.is_empty() {
            snipdeck_portable::backup::backups_dir(data_dir)
        } else {
            std::path::PathBuf::from(&self.backup_folder)
        }
    }

    /// The settings as pretty JSON.
    ///
    /// # Panics
    ///
    /// Never: the type serialises to JSON without failing.
    #[must_use]
    #[allow(clippy::expect_used, reason = "plain data always serialises")]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings serialise")
    }

    /// Puts every field in range: width clamped, apps lower-cased and de-duplicated, invalid
    /// chords replaced by their defaults, and duplicates between chords turned off (the
    /// later action loses).
    pub fn sanitize(&mut self) {
        // A file from a newer build keeps its version: that build must not take its own file
        // for an older one after this build saved it.
        self.version = self.version.max(VERSION);
        // Switched off, what was remembered goes too.
        if !self.picker_app_first {
            self.picker_app_uses.clear();
        }
        crate::app_uses::bound(&mut self.picker_app_uses);
        self.date_format.sanitize(MomentKind::Date);
        self.time_format.sanitize(MomentKind::Time);
        self.datetime_format.sanitize(MomentKind::DateTime);
        {
            let mut once = std::collections::BTreeSet::new();
            self.hints_seen
                .retain(|h| !h.is_empty() && h.len() <= 32 && once.insert(h.clone()));
            self.hints_seen.truncate(64);
            // The same bound for the shortcut tips: an id is shown once (audit 5 bindings 6).
            let mut once = std::collections::BTreeSet::new();
            self.shortcut_tips_shown
                .retain(|h| !h.is_empty() && h.len() <= 32 && once.insert(h.clone()));
            self.shortcut_tips_shown.truncate(64);
        }
        self.sanitize_symbols_and_colours();
        self.panel_width = self
            .panel_width
            .clamp(*PANEL_WIDTH.start(), *PANEL_WIDTH.end());
        self.main_sidebar_width = self
            .main_sidebar_width
            .clamp(*MAIN_SIDEBAR_WIDTH.start(), *MAIN_SIDEBAR_WIDTH.end());
        self.main_detail_width = self
            .main_detail_width
            .clamp(*MAIN_DETAIL_WIDTH.start(), *MAIN_DETAIL_WIDTH.end());
        self.backups_keep = self
            .backups_keep
            .clamp(*BACKUPS_KEEP.start(), *BACKUPS_KEEP.end());
        if self.trash_days == 0 {
            self.trash_days = TRASH_DAYS_DEFAULT;
        }
        self.trash_days = self
            .trash_days
            .clamp(*TRASH_DAYS.start(), *TRASH_DAYS.end());
        if self.clipboard_clear_secs == 0 {
            self.clipboard_clear_secs = CLIPBOARD_CLEAR_SECS_DEFAULT;
        }
        self.backup_folder = self.backup_folder.trim().to_owned();
        self.clipboard_clear_secs = self
            .clipboard_clear_secs
            .clamp(*CLIPBOARD_CLEAR_SECS.start(), *CLIPBOARD_CLEAR_SECS.end());
        self.recent_max_entries = self
            .recent_max_entries
            .clamp(*RECENT_MAX_ENTRIES.start(), *RECENT_MAX_ENTRIES.end());
        self.recent_max_days = self
            .recent_max_days
            .clamp(*RECENT_MAX_DAYS.start(), *RECENT_MAX_DAYS.end());
        if self.idle_lock_minutes == 0 {
            self.idle_lock_minutes = IDLE_LOCK_MINUTES_DEFAULT;
        }
        self.idle_lock_minutes = self
            .idle_lock_minutes
            .clamp(*IDLE_LOCK_MINUTES.start(), *IDLE_LOCK_MINUTES.end());
        self.sanitize_panel_geometry();
        self.sanitize_section_sorts();
        self.main_window = self.main_window.take().filter(|p| {
            (WindowPlace::MIN_SIDE..=PANEL_SIDE_LIMIT).contains(&p.w)
                && (WindowPlace::MIN_SIDE..=PANEL_SIDE_LIMIT).contains(&p.h)
        });
        self.dock
            .sanitize(self.panel_geometry.iter().any(|g| g.edge.is_some()));
        self.sanitize_programs();
        let mut seen = std::collections::BTreeSet::new();
        self.no_history_apps = self
            .no_history_apps
            .iter()
            .map(|a| a.trim().to_ascii_lowercase())
            .filter(|a| !a.is_empty() && seen.insert(a.clone()))
            .collect();
        for action in HotkeyAction::ALL {
            let slot = self.hotkeys.slot(action);
            if slot.trim().is_empty() {
                slot.clear();
            } else if let Ok(chord) = slot.parse::<Chord>() {
                *slot = chord.to_string();
            } else {
                *slot = action.legacy_chord().into();
            }
        }
        for conflict in self.hotkey_conflicts() {
            for action in conflict.ids.into_iter().skip(1) {
                self.hotkeys.slot(action).clear();
            }
        }
    }

    /// The Symbols and Colours settings in range, whichever way the file was read (a file that is
    /// valid JSON never goes through `from_fields`, audit 5 bindings 6).
    fn sanitize_symbols_and_colours(&mut self) {
        use snipdeck_colour::{Format, Rgba8};
        self.symbol_tone = self.symbol_tone.min(5);
        if !ICON_PNG_SIZES.contains(&self.symbol_icon_px) {
            self.symbol_icon_px = 64;
        }
        self.colours_recent
            .retain(|r| Rgba8::from_hex(&r.hex).is_some());
        if !self.colour_format.can_be_default() {
            self.colour_format = Format::Hex;
        }
        if Rgba8::from_hex(&self.colour_current).is_none() {
            DEFAULT_COLOUR.clone_into(&mut self.colour_current);
        }
        if Rgba8::from_hex(&self.colour_contrast_with).is_none() {
            "#ffffff".clone_into(&mut self.colour_contrast_with);
        }
    }

    /// One rule per program: names trimmed and lower-cased, blanks dropped, and a program named
    /// twice keeps its first place, with "never paste" winning (it is the safe choice).
    fn sanitize_programs(&mut self) {
        let mut kept: Vec<ProgramRule> = Vec::new();
        for mut rule in std::mem::take(&mut self.programs) {
            let exe = rule.exe.trim().to_ascii_lowercase();
            if exe.is_empty() {
                continue;
            }
            if let Some(first) = kept.iter_mut().find(|k| k.exe == exe) {
                if rule.paste == ProgramPaste::Never {
                    first.paste = ProgramPaste::Never;
                }
                // The first rule's value wins where both name one.
                rule.later.append(&mut first.later);
                first.later = rule.later;
            } else {
                rule.exe = exe;
                kept.push(rule);
            }
        }
        self.no_paste_apps = kept
            .iter()
            .filter(|r| r.paste == ProgramPaste::Never)
            .map(|r| r.exe.clone())
            .collect();
        self.programs = kept;
    }

    /// The paste keys for the programs that have one (not the "never paste" ones), for the
    /// code that decides how to paste.
    #[must_use]
    pub fn paste_rules(&self) -> Vec<snipdeck_platform::keys::PasteRule> {
        self.programs
            .iter()
            .filter_map(|r| {
                r.paste.key().map(|key| snipdeck_platform::keys::PasteRule {
                    exe: r.exe.clone(),
                    key,
                })
            })
            .collect()
    }

    /// Keeps one usable entry per monitor, the newest last, and at most
    /// [`PANEL_GEOMETRY_LIMIT`] of them.
    fn sanitize_panel_geometry(&mut self) {
        let mut kept: Vec<PanelGeometry> = Vec::new();
        for mut g in std::mem::take(&mut self.panel_geometry) {
            let id = g.monitor_id.trim();
            if id.is_empty() || g.w == 0 || g.h == 0 {
                continue;
            }
            g.monitor_id = id.into();
            // An older file: `w h` was the docked size and `pre_dock` the floating one.
            if let Some(floating) = g.pre_dock.take() {
                if let Some(edge) = g.edge
                    && g.docked_size(edge).is_none()
                {
                    g.set_docked_size(edge, (g.w, g.h));
                }
                if floating.0 > 0 && floating.1 > 0 {
                    (g.w, g.h) = floating;
                }
            }
            g.w = g.w.min(PANEL_SIDE_LIMIT);
            g.h = g.h.min(PANEL_SIDE_LIMIT);
            let usable = |size: Option<(u32, u32)>| {
                size.filter(|(w, h)| *w > 0 && *h > 0)
                    .map(|(w, h)| (w.min(PANEL_SIDE_LIMIT), h.min(PANEL_SIDE_LIMIT)))
            };
            g.docked = usable(g.docked);
            g.docked_flat = usable(g.docked_flat);
            g.scale_percent = g.scale_percent.filter(|s| (25..=2000).contains(s));
            kept.retain(|k| k.monitor_id != g.monitor_id);
            kept.push(g);
        }
        let extra = kept.len().saturating_sub(PANEL_GEOMETRY_LIMIT);
        kept.drain(..extra);
        self.panel_geometry = kept;
    }

    /// Remembers `geometry` for its monitor as the newest entry (call [`sanitize`](Self::sanitize)
    /// after, or go through the controller, which does).
    pub fn remember_panel_geometry(&mut self, geometry: PanelGeometry) {
        self.panel_geometry
            .retain(|g| g.monitor_id != geometry.monitor_id);
        self.panel_geometry.push(geometry);
    }

    /// Actions that share a chord.
    #[must_use]
    pub fn hotkey_conflicts(&self) -> Vec<Conflict<HotkeyAction>> {
        let set: Vec<(HotkeyAction, Chord)> = HotkeyAction::ALL
            .into_iter()
            .filter_map(|a| self.hotkeys.chord(a).map(|c| (a, c)))
            .collect();
        conflicts(&set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(exe: &str, paste: ProgramPaste) -> ProgramRule {
        ProgramRule {
            exe: exe.into(),
            paste,
            later: std::collections::BTreeMap::default(),
        }
    }

    #[test]
    fn defaults_are_valid_and_conflict_free() {
        let settings = Settings::default();
        for action in HotkeyAction::ALL {
            // Capture is off until the user picks a chord (SPEC 5.5), and so are the optional
            // Paste previous and Paste from the first.
            assert_eq!(
                settings.hotkeys.chord(action).is_some(),
                !matches!(
                    action,
                    HotkeyAction::Capture | HotkeyAction::PasteBack | HotkeyAction::PasteRestart
                ),
                "{action:?}"
            );
        }
        assert_eq!(settings.hotkey_conflicts(), Vec::new());
        let mut sanitised = settings.clone();
        sanitised.sanitize();
        assert_eq!(sanitised, settings);
    }

    #[test]
    fn it_round_trips_through_json() {
        let settings = Settings {
            theme: Theme::Dark,
            language: "pt-BR".into(),
            text_size: TextSize::P150,
            programs: vec![
                rule("keepass.exe", ProgramPaste::Never),
                rule("wt.exe", ProgramPaste::CtrlShiftV),
            ],
            no_paste_apps: vec!["keepass.exe".into()],
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
    }

    #[test]
    fn what_was_used_per_program_round_trips_and_a_damaged_value_costs_only_itself() {
        let settings = Settings {
            picker_app_uses: vec![crate::app_uses::AppUse {
                app: "a.exe".into(),
                items: vec!["0b000000-0000-0000-0000-000000000001".into()],
            }],
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
        let damaged =
            Settings::from_json(r#"{"picker_app_uses": "no", "picker_app_first": false}"#);
        assert_eq!(damaged.picker_app_uses.len(), 0);
        assert!(!damaged.picker_app_first);
    }

    #[test]
    fn the_welcome_tour_flag_round_trips() {
        let settings = Settings {
            onboarded: true,
            ..Settings::default()
        };
        assert!(Settings::from_json(&settings.to_json()).onboarded);
        assert!(!Settings::from_json(&Settings::default().to_json()).onboarded);
    }

    #[test]
    fn an_old_file_without_the_flag_is_not_onboarded_and_keeps_its_fields() {
        let old = Settings::from_json(r#"{"theme":"dark","autostart":true}"#);
        assert!(!old.onboarded);
        assert_eq!(old.theme, Theme::Dark);
        // One bad field elsewhere does not lose the flag.
        let mixed = Settings::from_json(r#"{"onboarded":true,"panel_width":"wide"}"#);
        assert!(mixed.onboarded);
    }

    #[test]
    fn the_tour_opens_only_for_an_unseen_empty_library() {
        let new = Settings::default();
        assert!(new.tour_due(true));
        assert!(
            !new.tour_due(false),
            "an old library with no flag in its file"
        );
        let seen = Settings {
            onboarded: true,
            ..Settings::default()
        };
        assert!(!seen.tour_due(true));
        assert!(!seen.tour_due(false));
    }

    #[test]
    fn garbage_gives_the_defaults_of_an_existing_install() {
        let existing = Settings::from_json("{}");
        for text in ["", "not json", "[]", "null", "42"] {
            assert_eq!(Settings::from_json(text), existing, "{text:?}");
        }
        assert_eq!(existing, Settings::default());
        assert!(!existing.recent_history && !existing.panel_hide_after_use);
        assert_eq!(existing.hotkeys.toggle_panel, "Ctrl+Alt+Space");
        assert_eq!(existing.hotkeys.paste_next, "Ctrl+Alt+V");
    }

    /// L8: a section's reset puts that section's settings back and nothing else.
    #[test]
    fn a_section_reset_restores_its_own_settings_and_no_others() {
        let fresh = Settings::new_install();
        let mut s = Settings::new_install();
        s.theme = Theme::Dark;
        s.panel_width = 999;
        s.close_to_tray = !fresh.close_to_tray;
        s.autostart = true;
        s.hello_unlock = true;
        s.trash_days = 3;
        s.expand_triggers = !fresh.expand_triggers;
        s.no_paste_apps = vec!["x.exe".into()];
        s.reset_section(1);
        assert_eq!(s.theme, fresh.theme, "Appearance came back");
        assert_eq!(s.panel_width, 999, "Panel layout was not asked");
        assert_eq!(
            s.close_to_tray, !fresh.close_to_tray,
            "nor Opening the Panel"
        );
        s.reset_section(2);
        s.reset_section(3);
        assert_eq!(s.panel_width, fresh.panel_width);
        assert_eq!(s.close_to_tray, fresh.close_to_tray);
        assert!(
            s.autostart && s.hello_unlock,
            "the system and security switches keep their own"
        );
        s.reset_section(5);
        assert_eq!(s.no_paste_apps, fresh.no_paste_apps);
        s.date_format = MomentFormat::default().with_custom("%d.%m.%Y").unwrap();
        s.reset_section(6);
        assert_eq!(s.expand_triggers, fresh.expand_triggers);
        assert_eq!(s.date_format, fresh.date_format, "Typing holds the formats");
        s.reset_section(7);
        s.reset_section(8);
        assert_eq!(
            s.trash_days, 3,
            "Backups and Support hold data, so there is no reset"
        );
    }

    #[test]
    fn new_install_holds_the_new_values_and_default_the_legacy_ones() {
        let new = Settings::new_install();
        assert!(!new.recent_history && !new.recent_history_asked && new.panel_hide_after_use);
        assert_eq!(new.hotkeys, Hotkeys::new_install());
        let old = Settings::default();
        assert!(!old.recent_history && !old.panel_hide_after_use);
        assert_eq!(old.hotkeys.toggle_panel, "Ctrl+Alt+Space");
        // Nothing else differs.
        assert_eq!(
            Settings {
                hotkeys: Hotkeys::default(),
                recent_history: false,
                panel_hide_after_use: false,
                panel_pinned: true,
                ..new
            },
            old
        );
    }

    #[test]
    fn a_new_install_is_unpinned_and_an_older_file_keeps_the_pin() {
        let new = Settings::new_install();
        assert!(!new.panel_pinned && new.panel_hide_after_use);
        assert!(Settings::default().panel_pinned);
        assert!(Settings::from_json("{}").panel_pinned, "missing key");
        assert!(Settings::from_json(r#"{"panel_pinned":7}"#).panel_pinned);
        assert!(!Settings::from_json(r#"{"panel_pinned":false}"#).panel_pinned);
    }

    #[test]
    fn a_wrong_typed_privacy_setting_is_the_legacy_value() {
        for text in [
            r#"{"recent_history":null}"#,
            r#"{"recent_history":"yes"}"#,
            r#"{"recent_history":1}"#,
        ] {
            assert!(!Settings::from_json(text).recent_history, "{text}");
        }
        for text in [
            r#"{"panel_hide_after_use":null}"#,
            r#"{"panel_hide_after_use":"true"}"#,
            r#"{"panel_hide_after_use":0}"#,
        ] {
            assert!(!Settings::from_json(text).panel_hide_after_use, "{text}");
        }
    }

    #[test]
    fn one_bad_hotkey_gets_its_legacy_chord_and_the_valid_ones_survive() {
        let s = Settings::from_json(
            r#"{"hotkeys":{"toggle_panel":"Ctrl+Shift+F1","paste_next":5,"picker":null}}"#,
        )
        .hotkeys;
        assert_eq!(s.toggle_panel, "Ctrl+Shift+F1", "the valid one is kept");
        assert_eq!(
            s.paste_next, "Ctrl+Alt+V",
            "a wrong type is the legacy chord"
        );
        assert_eq!(s.picker, "Ctrl+Shift+Space");
        assert_eq!(s.capture, "");
        // An unparsable chord text also falls back to the legacy chord, not the new one.
        let s = Settings::from_json(
            r#"{"hotkeys":{"toggle_panel":"Ctrl+Nope","picker":"Ctrl+Shift+F2"}}"#,
        )
        .hotkeys;
        assert_eq!(s.toggle_panel, "Ctrl+Alt+Space");
        assert_eq!(s.picker, "Ctrl+Shift+F2");
        // Not an object at all.
        assert_eq!(
            Settings::from_json(r#"{"hotkeys":7}"#).hotkeys,
            Hotkeys::default()
        );
    }

    #[test]
    fn one_bad_field_keeps_the_rest() {
        let settings =
            Settings::from_json(r#"{"theme":"dark","panel_width":"wide","autostart":true}"#);
        assert_eq!(settings.theme, Theme::Dark);
        assert!(settings.autostart);
        assert_eq!(settings.panel_width, PANEL_WIDTH_DEFAULT);
    }

    #[test]
    fn new_installs_avoid_ctrl_alt_and_existing_files_keep_their_chords() {
        let fresh = Hotkeys::new_install();
        for action in HotkeyAction::ALL {
            let chord = action.default_chord();
            // Capture is the one default with Alt: the owner chose Ctrl+Alt+C for it (AltGr risk
            // accepted, see .claude/now.md).
            assert!(
                action == HotkeyAction::Capture || !chord.contains("Alt"),
                "{action:?} default {chord} must not use Alt (Ctrl+Alt is AltGr)"
            );
            assert!(
                chord.is_empty() || chord.parse::<Chord>().is_ok(),
                "{chord}"
            );
        }
        assert_eq!(fresh.toggle_panel, "Ctrl+Shift+Y");
        assert_eq!(fresh.paste_next, "Ctrl+Shift+U");
        let old = Settings::from_json("{}").hotkeys;
        assert_eq!(old.toggle_panel, "Ctrl+Alt+Space");
        assert_eq!(old.paste_next, "Ctrl+Alt+V");
        assert_eq!(old.picker, "Ctrl+Shift+Space");
        let partial =
            Settings::from_json(r#"{"hotkeys":{"toggle_panel":"Ctrl+Shift+F1"}}"#).hotkeys;
        assert_eq!(partial.toggle_panel, "Ctrl+Shift+F1");
        assert_eq!(
            partial.paste_next, "Ctrl+Alt+V",
            "a missing key keeps the old default"
        );
        let cleared = Settings::from_json(
            r#"{"hotkeys":{"toggle_panel":"","picker":"","capture":"","paste_next":""}}"#,
        )
        .hotkeys;
        assert_eq!(cleared.toggle_panel, "", "off stays off");
        assert_eq!(
            Settings::from_json(&Settings::default().to_json()),
            Settings::default()
        );
    }

    /// Audit A1-6: an older build that loads and saves a newer build's file keeps what it does
    /// not know, and the file's version.
    #[test]
    fn a_newer_builds_fields_and_version_survive_a_round_trip() {
        let newer =
            r#"{"version":7,"theme":"light","from_the_future":{"a":[1,2]},"next_flag":true}"#;
        let settings = Settings::from_json(newer);
        assert_eq!(settings.theme, Theme::Light);
        let saved: serde_json::Value = serde_json::from_str(&settings.to_json()).unwrap();
        assert_eq!(saved["from_the_future"], serde_json::json!({"a": [1, 2]}));
        assert_eq!(saved["next_flag"], serde_json::json!(true));
        assert_eq!(saved["version"], serde_json::json!(7));
        assert_eq!(saved["theme"], serde_json::json!("light"));
        // And again: nothing is lost or doubled by a second pass.
        let again = Settings::from_json(&settings.to_json());
        assert_eq!(again, settings);
        assert_eq!(again.to_json(), settings.to_json());
    }

    #[test]
    fn unknown_fields_survive_next_to_a_known_field_of_the_wrong_type() {
        let settings = Settings::from_json(
            r#"{"version":7,"theme":12,"panel_width":"wide","from_the_future":"kept"}"#,
        );
        assert_eq!(settings.theme, Settings::default().theme, "the bad field");
        let saved: serde_json::Value = serde_json::from_str(&settings.to_json()).unwrap();
        assert_eq!(saved["from_the_future"], serde_json::json!("kept"));
        assert_eq!(saved["version"], serde_json::json!(7));
        assert_eq!(
            saved["theme"],
            serde_json::to_value(Settings::default().theme).unwrap()
        );
        assert_eq!(
            settings.later.keys().collect::<Vec<_>>(),
            ["from_the_future"],
            "a known field is never kept as an unknown one"
        );
    }

    /// A newer build may add a field inside a nested setting too; it must survive this one.
    #[test]
    fn resetting_a_section_keeps_a_newer_builds_fields_inside_it() {
        let json = r#"{"dock": {"new_dock": 1}, "hotkeys": {"new_key": "Ctrl+9"}}"#;
        let mut settings = Settings::from_json(json);
        for section in [0, 3] {
            settings.restore_section(section, Settings::new_install());
        }
        let saved: serde_json::Value = serde_json::from_str(&settings.to_json()).unwrap();
        assert_eq!(saved["dock"]["new_dock"], serde_json::json!(1));
        assert_eq!(saved["hotkeys"]["new_key"], serde_json::json!("Ctrl+9"));
    }

    #[test]
    fn unknown_fields_inside_nested_settings_survive_load_and_save() {
        let json = r#"{
            "dock": {"trigger": "off", "tucks_by_default": true, "new_dock": 1},
            "hotkeys": {"picker": "", "new_key": "Ctrl+9"},
            "programs": [
                {"exe": "A.exe", "paste": "never", "note": "first"},
                {"exe": "a.exe", "paste": "ctrl-v", "note": "second", "other": 2}
            ],
            "panel_geometry": [
                {"monitor_id": "m", "x": 1, "y": 2, "w": 300, "h": 400, "pre_dock": [320, 480], "snap": true}
            ],
            "main_window": {"x": 1, "y": 2, "w": 800, "h": 600, "maximized": false, "tile": "left"}
        }"#;
        let check = |settings: &Settings| {
            let saved: serde_json::Value = serde_json::from_str(&settings.to_json()).unwrap();
            assert_eq!(saved["dock"]["new_dock"], serde_json::json!(1));
            assert_eq!(saved["hotkeys"]["new_key"], serde_json::json!("Ctrl+9"));
            // One rule per program: the first keeps its place and both rules' fields.
            assert_eq!(saved["programs"].as_array().unwrap().len(), 1);
            assert_eq!(saved["programs"][0]["note"], serde_json::json!("first"));
            assert_eq!(saved["programs"][0]["other"], serde_json::json!(2));
            assert_eq!(saved["panel_geometry"][0]["snap"], serde_json::json!(true));
            // A retired key this build reads is never written back.
            assert!(saved["panel_geometry"][0].get("pre_dock").is_none());
            assert_eq!(saved["main_window"]["tile"], serde_json::json!("left"));
        };
        let loaded = Settings::from_json(json);
        check(&loaded);
        check(&Settings::from_json(&loaded.to_json()));
        // Also when another field of the file is of the wrong type.
        let mut bad: serde_json::Value = serde_json::from_str(json).unwrap();
        bad["theme"] = serde_json::json!(12);
        check(&Settings::from_json(&bad.to_string()));
    }

    #[test]
    fn this_builds_own_file_has_no_unknown_fields() {
        for settings in [Settings::default(), Settings::new_install()] {
            let back = Settings::from_json(&settings.to_json());
            assert!(back.later.is_empty(), "{:?}", back.later);
        }
    }

    #[test]
    fn unknown_fields_and_old_versions_are_tolerated() {
        let settings =
            Settings::from_json(r#"{"version":0,"from_the_future":{"a":1},"theme":"light"}"#);
        assert_eq!(settings.theme, Theme::Light);
        assert_eq!(settings.version, VERSION);
    }

    #[test]
    fn detail_width_clamps_240_560_and_defaults_to_360() {
        assert_eq!(Settings::from_json("{}").main_detail_width, 360);
        assert_eq!(
            Settings::from_json(r#"{"main_detail_width":10}"#).main_detail_width,
            240
        );
        assert_eq!(
            Settings::from_json(r#"{"main_detail_width":9999}"#).main_detail_width,
            560
        );
        let kept = Settings {
            main_detail_width: 420,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&kept.to_json()).main_detail_width, 420);
    }

    #[test]
    fn sidebar_width_clamps_200_320() {
        assert_eq!(
            Settings::from_json(r#"{"main_sidebar_width":10}"#).main_sidebar_width,
            200
        );
        assert_eq!(
            Settings::from_json(r#"{"main_sidebar_width":9999}"#).main_sidebar_width,
            320
        );
        assert_eq!(
            Settings::from_json(r#"{"main_sidebar_width":260}"#).main_sidebar_width,
            260
        );
    }

    #[test]
    fn old_settings_get_232() {
        let old = Settings::from_json(r#"{"version":1,"theme":"dark","panel_width":400}"#);
        assert_eq!(old.main_sidebar_width, 232);
        assert!(!old.main_sidebar_collapsed);
        assert!(
            old.main_detail_open,
            "the pane is on until the user turns it off"
        );
        assert_eq!(old.panel_width, 400);
        let saved = Settings {
            main_sidebar_collapsed: true,
            main_sidebar_width: 280,
            ..Settings::default()
        };
        let back = Settings::from_json(&saved.to_json());
        assert_eq!(
            (back.main_sidebar_width, back.main_sidebar_collapsed),
            (280, true)
        );
        let off = Settings {
            main_detail_open: false,
            ..Settings::default()
        };
        assert!(!Settings::from_json(&off.to_json()).main_detail_open);
    }

    #[test]
    fn the_panel_width_is_clamped() {
        assert_eq!(
            Settings::from_json(r#"{"panel_width":10}"#).panel_width,
            284
        );
        assert_eq!(
            Settings::from_json(r#"{"panel_width":9999}"#).panel_width,
            480
        );
    }

    #[test]
    fn an_old_file_without_panel_geometry_loads_with_none() {
        let settings = Settings::from_json(r#"{"version":1,"panel_width":300}"#);
        assert_eq!(settings.panel_geometry, Vec::new());
        assert_eq!(settings.panel_width, 300);
    }

    #[test]
    fn the_main_window_place_round_trips_and_a_degenerate_one_is_dropped() {
        let mut settings = Settings::default();
        assert_eq!(settings.main_window, None);
        let place = WindowPlace {
            x: -1200,
            y: 30,
            w: 1100,
            h: 700,
            maximized: true,
            later: std::collections::BTreeMap::default(),
        };
        settings.main_window = Some(place.clone());
        let back = Settings::from_json(&settings.to_json());
        assert_eq!(back.main_window, Some(place.clone()));
        settings.main_window = Some(WindowPlace { w: 0, ..place });
        settings.sanitize();
        assert_eq!(settings.main_window, None);
    }

    #[test]
    fn panel_geometry_round_trips() {
        let mut settings = Settings::default();
        settings.remember_panel_geometry(PanelGeometry {
            monitor_id: "DISPLAY1".into(),
            x: -1920,
            y: 40,
            w: 400,
            h: 700,
            edge: Some(DockEdge::Right),
            pre_dock: None,
            docked: Some((320, 900)),
            docked_flat: Some((440, 300)),
            along: Some(60),
            other_along: vec![(DockEdge::Top, 300)],
            scale_percent: None,
            later: std::collections::BTreeMap::default(),
        });
        let back = Settings::from_json(&settings.to_json());
        assert_eq!(back.panel_geometry, settings.panel_geometry);
    }

    #[test]
    fn an_old_top_or_bottom_dock_keeps_its_size_apart_from_a_side_docks() {
        let settings = Settings::from_json(
            r#"{"panel_geometry":[
                {"monitor_id":"D1","x":600,"y":740,"w":400,"h":300,"edge":"bottom","pre_dock":[320,480],"along":600}
            ]}"#,
        );
        let g = &settings.panel_geometry[0];
        assert_eq!((g.w, g.h), (320, 480), "the floating size it had before");
        assert_eq!(
            g.docked_flat,
            Some((400, 300)),
            "the size of its bottom dock"
        );
        assert_eq!(g.docked, None, "no side dock was ever sized here");
        assert_eq!(g.docked_size(DockEdge::Top), Some((400, 300)));
        assert_eq!(g.docked_size(DockEdge::Left), None);
        let back = Settings::from_json(&settings.to_json());
        assert_eq!(back.panel_geometry, settings.panel_geometry);
    }

    #[test]
    fn an_old_docked_geometry_becomes_a_floating_size_and_a_docked_size() {
        let settings = Settings::from_json(
            r#"{"panel_geometry":[
                {"monitor_id":"D1","x":0,"y":30,"w":340,"h":1040,"edge":"left","pre_dock":[320,480],"along":30},
                {"monitor_id":"D2","x":10,"y":20,"w":300,"h":500},
                {"monitor_id":"D3","x":0,"y":0,"w":300,"h":500,"edge":"top"}
            ]}"#,
        );
        let g = &settings.panel_geometry[0];
        assert_eq!((g.w, g.h), (320, 480), "the floating size it had before");
        assert_eq!(g.docked, Some((340, 1040)), "the docked size it has now");
        assert_eq!(
            (g.edge, g.along, g.pre_dock),
            (Some(DockEdge::Left), Some(30), None)
        );
        let floating = &settings.panel_geometry[1];
        assert_eq!((floating.w, floating.h, floating.docked), (300, 500, None));
        let no_memory = &settings.panel_geometry[2];
        assert_eq!(
            (no_memory.w, no_memory.h, no_memory.docked),
            (300, 500, None)
        );
        let json = settings.to_json();
        assert!(!json.contains("pre_dock"), "never written again: {json}");
        assert_eq!(
            Settings::from_json(&json).panel_geometry,
            settings.panel_geometry
        );
    }

    #[test]
    fn old_geometry_without_along_reads_as_none() {
        let settings = Settings::from_json(
            r#"{"panel_geometry":[{"monitor_id":"D1","x":0,"y":0,"w":320,"h":1040,"edge":"left","pre_dock":[320,480]}],"dock":{"trigger":"hover"}}"#,
        );
        let g = &settings.panel_geometry[0];
        assert_eq!((g.edge, g.along), (Some(DockEdge::Left), None));
        assert!(!settings.dock.full_edge, "the compact dock is the default");
        assert_eq!(settings.dock.trigger, DockTrigger::Hover);
    }

    #[test]
    fn a_docked_panel_tucks_by_default_with_the_documented_delays() {
        let dock = Settings::default().dock;
        assert_eq!(dock.trigger, DockTrigger::Both);
        assert_eq!((dock.hover_delay_ms, dock.leave_delay_ms), (150, 400));
        assert_eq!(
            Settings::from_json("{}").dock,
            dock,
            "a file with no dock section"
        );
    }

    #[test]
    fn an_old_files_off_was_the_default_and_becomes_both_once() {
        // Written by a version whose default was off: nobody chose it.
        let old = Settings::from_json(r#"{"dock":{"trigger":"off","hover_delay_ms":300}}"#);
        assert_eq!(old.dock.trigger, DockTrigger::Both);
        assert_eq!(old.dock.hover_delay_ms, 300);
        assert!(old.dock.tucks_by_default);
        // A choice an old file did make is kept.
        let click = Settings::from_json(r#"{"dock":{"trigger":"click"}}"#);
        assert_eq!(click.dock.trigger, DockTrigger::Click);
        // "Off" chosen since then is kept across a save and a load.
        let mut chosen = old;
        chosen.dock.trigger = DockTrigger::Off;
        let back = Settings::from_json(&chosen.to_json());
        assert_eq!(back.dock.trigger, DockTrigger::Off);
    }

    #[test]
    fn an_old_file_with_the_panel_docked_does_not_tuck_until_it_is_docked_again() {
        // The old default was a Panel docked to the right edge that stayed open, and the old
        // dock took a Panel that only came near an edge: neither was asked to become a tab.
        let old = Settings::from_json(
            r#"{"dock":{"trigger":"off"},"panel_geometry":[
                {"monitor_id":"D1","x":1600,"y":0,"w":320,"h":1040,"edge":"right"}
            ]}"#,
        );
        assert_eq!(
            old.dock.trigger,
            DockTrigger::Off,
            "it stays open, as it was"
        );
        assert!(!old.dock.tucks_by_default);
        let back = Settings::from_json(&old.to_json());
        assert_eq!(back.dock, old.dock, "and still after a save and a load");
        // Docked again by the user, it tucks like any dock of this version.
        let mut again = old.clone();
        again.dock.docked_by_choice();
        assert_eq!(again.dock.trigger, DockTrigger::Both);
        assert!(again.dock.tucks_by_default);
        // Undocked, there is nothing left to protect: the default is in force.
        let mut floating = old.clone();
        floating.panel_geometry[0].edge = None;
        floating.sanitize();
        assert_eq!(floating.dock.trigger, DockTrigger::Both);
        // "Off" picked in Settings is a choice and survives the next dock.
        let mut chosen = old;
        chosen.dock.choose(DockTrigger::Off);
        chosen.dock.docked_by_choice();
        assert_eq!(chosen.dock.trigger, DockTrigger::Off);
        let back = Settings::from_json(&chosen.to_json());
        assert_eq!(back.dock.trigger, DockTrigger::Off);
    }

    #[test]
    fn dock_settings_round_trip_and_an_old_file_gets_the_defaults() {
        let settings = Settings {
            dock: DockSettings {
                trigger: DockTrigger::Both,
                hover_delay_ms: 300,
                leave_delay_ms: 900,
                full_edge: true,
                ..DockSettings::default()
            },
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
        assert_eq!(
            Settings::from_json(r#"{"version":1}"#).dock,
            DockSettings::default()
        );
        let partial = Settings::from_json(r#"{"dock":{"trigger":"hover"}}"#).dock;
        assert_eq!(partial.trigger, DockTrigger::Hover);
        assert_eq!(partial.hover_delay_ms, 150);
    }

    #[test]
    fn the_dock_delays_are_clamped() {
        let dock = Settings::from_json(
            r#"{"dock":{"trigger":"click","hover_delay_ms":999999,"leave_delay_ms":999999}}"#,
        )
        .dock;
        assert_eq!((dock.hover_delay_ms, dock.leave_delay_ms), (2000, 5000));
        let mut settings = Settings::default();
        settings.dock.hover_delay_ms = 0;
        settings.dock.leave_delay_ms = 0;
        settings.sanitize();
        assert_eq!(
            (settings.dock.hover_delay_ms, settings.dock.leave_delay_ms),
            (0, 0)
        );
    }

    #[test]
    fn a_bad_dock_trigger_falls_back_without_losing_the_other_fields() {
        let settings = Settings::from_json(r#"{"dock":{"trigger":"sideways"},"theme":"dark"}"#);
        assert_eq!(settings.dock, DockSettings::default());
        assert_eq!(settings.theme, Theme::Dark);
    }

    #[test]
    fn a_geometry_without_an_edge_is_floating_and_an_unknown_edge_is_too() {
        let settings = Settings::from_json(
            r#"{"panel_geometry":[
                {"monitor_id":"A","x":0,"y":0,"w":300,"h":500},
                {"monitor_id":"B","x":0,"y":0,"w":300,"h":500,"edge":"diagonal"},
                {"monitor_id":"C","x":0,"y":0,"w":300,"h":500,"edge":"top"}
            ]}"#,
        );
        let edges: Vec<_> = settings.panel_geometry.iter().map(|g| g.edge).collect();
        assert_eq!(edges, [None, None, Some(DockEdge::Top)]);
        assert!(
            !Settings::default().to_json().contains("\"edge\""),
            "no edge is written for a floating Panel"
        );
    }

    #[test]
    fn panel_geometry_keeps_one_usable_entry_per_monitor_and_a_bounded_list() {
        let entry = |id: &str, w: u32| PanelGeometry {
            monitor_id: id.into(),
            x: 0,
            y: 0,
            w,
            h: 500,
            edge: None,
            pre_dock: None,
            docked: None,
            docked_flat: None,
            along: None,
            other_along: Vec::new(),
            scale_percent: None,
            later: std::collections::BTreeMap::default(),
        };
        let mut settings = Settings {
            panel_geometry: vec![
                entry("A", 300),
                entry(" ", 300),
                entry("B", 0),
                entry("A", 350),
                entry("C", 99_999),
            ],
            ..Settings::default()
        };
        settings.sanitize();
        let ids: Vec<_> = settings
            .panel_geometry
            .iter()
            .map(|g| (g.monitor_id.as_str(), g.w))
            .collect();
        assert_eq!(ids, [("A", 350), ("C", 16_384)]);

        settings.panel_geometry = (0..40).map(|i| entry(&format!("M{i}"), 300)).collect();
        settings.sanitize();
        assert_eq!(settings.panel_geometry.len(), PANEL_GEOMETRY_LIMIT);
        assert_eq!(
            settings.panel_geometry.last().expect("last").monitor_id,
            "M39"
        );
    }

    #[test]
    fn hide_after_use_is_on_for_a_new_install_and_off_for_a_file_that_never_said() {
        assert!(Settings::new_install().panel_hide_after_use, "new install");
        assert!(!Settings::from_json("{}").panel_hide_after_use);
        assert!(!Settings::from_json("{ not json").panel_hide_after_use);
        assert!(!Settings::from_json(r#"{"version":1,"theme":"dark"}"#).panel_hide_after_use);
        assert!(
            !Settings::from_json(r#"{"theme":5,"panel_hide_after_use":false}"#)
                .panel_hide_after_use
        );
        assert!(Settings::from_json(r#"{"panel_hide_after_use":true}"#).panel_hide_after_use);
        assert!(
            Settings::from_json(r#"{"theme":5,"panel_hide_after_use":true}"#).panel_hide_after_use
        );
    }

    #[test]
    fn the_recent_inbox_is_off_and_unasked_for_a_new_install_and_a_file_that_never_said() {
        let unasked = |s: &Settings| !s.recent_history && !s.recent_history_asked;
        assert!(unasked(&Settings::new_install()), "new install");
        assert!(unasked(&Settings::from_json("{}")), "existing file");
        assert!(unasked(&Settings::from_json("{ not json")), "damaged file");
        assert!(unasked(&Settings::from_json(
            r#"{"version":1,"theme":"dark"}"#
        )));
        // An older file that says true but never recorded an answer is asked, and keeps nothing.
        assert!(unasked(&Settings::from_json(r#"{"recent_history":true}"#)));
        assert!(unasked(&Settings::from_json(
            r#"{"recent_history":true,"recent_history_asked":"yes"}"#
        )));
        // A recorded No stays No, and a recorded Yes stays Yes.
        let no = Settings::from_json(r#"{"recent_history":false,"recent_history_asked":true}"#);
        assert!(!no.recent_history && no.recent_history_asked);
        let s = Settings::from_json(
            r#"{"recent_history":true,"recent_history_asked":true,"no_history_apps":[" KeePass.EXE ","keepass.exe",""]}"#,
        );
        assert!(s.recent_history && s.recent_history_asked);
        assert_eq!(s.no_history_apps, ["keepass.exe"]);
        // A bad field elsewhere keeps the opt-in and the exclusions.
        let s = Settings::from_json(
            r#"{"theme":5,"recent_history":true,"recent_history_asked":true,"no_history_apps":["a.exe"]}"#,
        );
        assert!(s.recent_history);
        assert_eq!(s.no_history_apps, ["a.exe"]);
        // The answer survives a save and a load.
        let yes = Settings {
            recent_history: true,
            recent_history_asked: true,
            ..Settings::new_install()
        };
        assert_eq!(Settings::from_json(&yes.to_json()), yes);
    }

    #[test]
    fn excluded_apps_are_normalised() {
        let settings = Settings::from_json(
            r#"{"no_paste_apps":[" KeePass.EXE ","keepass.exe","","Putty.exe"]}"#,
        );
        // putty.exe is in the built-in table, so its rule turns to Never in place; keepass.exe is added after it.
        assert_eq!(settings.no_paste_apps, ["putty.exe", "keepass.exe"]);
    }

    /// Security review 2, finding 9: one bad element must not empty the exclusion list, or
    /// auto-paste would go into the apps the user excluded.
    #[test]
    fn one_bad_excluded_app_keeps_the_others() {
        let settings = Settings::from_json(
            r#"{"theme":"dark","no_paste_apps":["KeePass.exe",5,null,["x"],"1Password.exe"]}"#,
        );
        assert_eq!(settings.no_paste_apps, ["keepass.exe", "1password.exe"]);
        assert_eq!(settings.theme, Theme::Dark);

        let settings = Settings::from_json(r#"{"no_paste_apps":["keepass.exe",5]}"#);
        assert_eq!(settings.no_paste_apps, ["keepass.exe"]);
    }

    #[test]
    fn a_list_of_the_wrong_shape_is_an_empty_list_and_a_lone_name_is_a_list() {
        let none = Vec::<String>::new();
        assert_eq!(
            Settings::from_json(r#"{"no_paste_apps":5}"#).no_paste_apps,
            none
        );
        assert_eq!(
            Settings::from_json(r#"{"no_paste_apps":{"a":"b.exe"}}"#).no_paste_apps,
            none
        );
        assert_eq!(
            Settings::from_json(r#"{"no_paste_apps":"KeePass.exe"}"#).no_paste_apps,
            ["keepass.exe"]
        );
    }

    /// Cut `full` anywhere inside the array stored under `key`: every whole element before the
    /// cut survives, a cut one does not.
    fn assert_cuts_keep_whole_elements(
        full: &str,
        key: &str,
        names: [&str; 3],
        kept: impl Fn(&Settings) -> Vec<String>,
    ) {
        let start = full.find(&format!("\"{key}\"")).unwrap();
        let end = full.rfind(names[2]).unwrap();
        for cut in start..=end + 4 {
            let settings = Settings::from_json(&full[..cut]);
            let whole = names
                .iter()
                .filter(|name| {
                    let at = full.find(&format!("\"{name}\"")).unwrap();
                    at + name.len() + 2 <= cut
                })
                .count();
            // The element may be followed by more fields (a rule is an object); it is whole
            // once its closing brace is inside the cut.
            let got = kept(&settings);
            assert!(
                got.len() >= whole.saturating_sub(1) && got.len() <= whole,
                "cut at {cut}: {got:?} with {whole} whole"
            );
            assert_eq!(got, names[..got.len()], "cut at {cut}");
        }
    }

    #[test]
    fn a_truncated_file_keeps_the_excluded_apps_it_still_has() {
        let names = ["keepass.exe", "1password.exe", "putty.exe"];
        // The current format: rules in `programs`.
        let full = Settings {
            theme: Theme::Dark,
            programs: names.iter().map(|n| rule(n, ProgramPaste::Never)).collect(),
            ..Settings::default()
        }
        .to_json();
        assert_cuts_keep_whole_elements(&full, "programs", names, |s| s.no_paste_apps.clone());
        let cut = &full[..full.find("putty.exe").unwrap() - 1];
        assert_eq!(
            Settings::from_json(cut).no_paste_apps,
            ["keepass.exe", "1password.exe"]
        );
        // Cut before the list starts: nothing to keep.
        assert_eq!(
            Settings::from_json(&full[..full.find("\"programs\"").unwrap()]).no_paste_apps,
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_truncated_old_file_keeps_the_names_of_its_no_paste_list() {
        let full = r#"{"theme":"dark","no_paste_apps":["keepass.exe","1password.exe","putty.exe"],"autostart":true}"#;
        let names = ["keepass.exe", "1password.exe", "putty.exe"];
        let start = full.find("\"no_paste_apps\"").unwrap();
        for cut in start..=full.find("putty.exe").unwrap() + 4 {
            let settings = Settings::from_json(&full[..cut]);
            let whole = names
                .iter()
                .filter(|name| full.find(&format!("\"{name}\"")).unwrap() + name.len() + 2 <= cut)
                .count();
            assert_eq!(settings.no_paste_apps, names[..whole], "cut at {cut}");
            assert_eq!(
                settings
                    .programs
                    .iter()
                    .filter(|r| r.paste == ProgramPaste::Never)
                    .count(),
                whole,
                "cut at {cut}"
            );
        }
    }

    #[test]
    fn old_files_without_the_window_fields_get_the_defaults() {
        let settings = Settings::from_json("{}");
        assert!(!settings.panel_in_taskbar);
        assert!(settings.panel_hide_on_blur);
        assert!(!settings.screenshot_keep_panel, "off unless asked for");
        let settings = Settings::from_json(r#"{"theme":"dark","close_to_tray":false}"#);
        assert!(!settings.panel_in_taskbar && settings.panel_hide_on_blur);
    }

    #[test]
    fn one_bad_window_field_keeps_the_rest() {
        let settings = Settings::from_json(
            r#"{"panel_in_taskbar":"x","panel_hide_on_blur":false,"theme":"dark"}"#,
        );
        assert!(!settings.panel_in_taskbar, "the bad one falls back");
        assert!(!settings.panel_hide_on_blur);
        assert_eq!(settings.theme, Theme::Dark);
    }

    #[test]
    fn backups_to_keep_defaults_to_seven_and_is_held_between_one_and_sixty() {
        assert_eq!(Settings::from_json("{}").backups_keep, 7);
        assert_eq!(Settings::from_json(r#"{"backups_keep":0}"#).backups_keep, 1);
        assert_eq!(
            Settings::from_json(r#"{"backups_keep":900}"#).backups_keep,
            60
        );
        assert_eq!(
            Settings::from_json(r#"{"backups_keep":12}"#).backups_keep,
            12
        );
        let bad = Settings::from_json(r#"{"backups_keep":"many","theme":"dark"}"#);
        assert_eq!((bad.backups_keep, bad.theme), (7, Theme::Dark));
        let kept = Settings {
            backups_keep: 30,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&kept.to_json()), kept);
    }

    #[test]
    fn trash_days_default_to_thirty_and_are_held_between_one_and_365() {
        assert_eq!(Settings::from_json("{}").trash_days, 30);
        // 0 is no choice of the user's (a corrupt or hand-edited file): the default, as for the
        // clipboard clear time, not the floor of 1 day.
        assert_eq!(Settings::from_json(r#"{"trash_days":0}"#).trash_days, 30);
        assert_eq!(Settings::from_json(r#"{"trash_days":1}"#).trash_days, 1);
        assert_eq!(
            Settings::from_json(r#"{"trash_days":9999}"#).trash_days,
            365
        );
        assert_eq!(Settings::from_json(r#"{"trash_days":90}"#).trash_days, 90);
        let bad = Settings::from_json(r#"{"trash_days":"long","theme":"dark"}"#);
        assert_eq!((bad.trash_days, bad.theme), (30, Theme::Dark));
        let kept = Settings {
            trash_days: 14,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&kept.to_json()), kept);
    }

    #[test]
    fn the_recent_limits_the_idle_lock_and_the_pause_are_settings_with_bounds() {
        let d = Settings::from_json("{}");
        assert_eq!(
            (
                d.recent_max_entries,
                d.recent_max_days,
                d.idle_lock_minutes,
                d.recent_paused
            ),
            (200, 7, 15, false)
        );
        let low = Settings::from_json(
            r#"{"recent_max_entries":0,"recent_max_days":0,"idle_lock_minutes":0}"#,
        );
        assert_eq!(
            (
                low.recent_max_entries,
                low.recent_max_days,
                low.idle_lock_minutes
            ),
            (10, 1, 15),
            "never an unlimited or a zero value; the idle lock has no never"
        );
        let high = Settings::from_json(
            r#"{"recent_max_entries":99999,"recent_max_days":9999,"idle_lock_minutes":99999}"#,
        );
        assert_eq!(
            (
                high.recent_max_entries,
                high.recent_max_days,
                high.idle_lock_minutes
            ),
            (1000, 30, 240)
        );
        let bad = Settings::from_json(r#"{"recent_max_days":"week","recent_paused":"yes"}"#);
        assert_eq!((bad.recent_max_days, bad.recent_paused), (7, false));
        let kept = Settings {
            recent_max_entries: 50,
            recent_max_days: 3,
            idle_lock_minutes: 5,
            recent_paused: true,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&kept.to_json()), kept);
    }

    #[test]
    fn reduced_motion_is_off_by_default_and_round_trips() {
        assert!(!Settings::from_json("{}").reduce_motion);
        assert!(Settings::from_json(r#"{"reduce_motion":true}"#).reduce_motion);
        let bad = Settings::from_json(r#"{"reduce_motion":"yes","theme":"dark"}"#);
        assert_eq!((bad.reduce_motion, bad.theme), (false, Theme::Dark));
        let on = Settings {
            reduce_motion: true,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&on.to_json()), on);
    }

    #[test]
    fn typing_features_are_off_by_default_and_kept() {
        for s in [Settings::new_install(), Settings::from_json("{}")] {
            assert!(!s.expand_triggers && !s.suggest_triggers);
        }
        let on = Settings {
            expand_triggers: true,
            suggest_triggers: true,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&on.to_json()), on);
    }

    #[test]
    fn the_clipboard_clear_time_defaults_to_thirty_seconds_and_is_never_off() {
        assert_eq!(Settings::from_json("{}").clipboard_clear_secs, 30);
        // An older file's 0 ("never") reads as the default; a small value is held at the floor.
        assert_eq!(
            Settings::from_json(r#"{"clipboard_clear_secs":0}"#).clipboard_clear_secs,
            30
        );
        assert_eq!(
            Settings::from_json(r#"{"clipboard_clear_secs":1}"#).clipboard_clear_secs,
            5
        );
        assert_eq!(
            Settings::from_json(r#"{"clipboard_clear_secs":99999}"#).clipboard_clear_secs,
            600
        );
        let bad = Settings::from_json(r#"{"clipboard_clear_secs":"soon","theme":"dark"}"#);
        assert_eq!((bad.clipboard_clear_secs, bad.theme), (30, Theme::Dark));
        let kept = Settings {
            clipboard_clear_secs: 90,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&kept.to_json()), kept);
    }

    #[test]
    fn the_window_fields_round_trip() {
        let settings = Settings {
            panel_in_taskbar: true,
            panel_hide_on_blur: false,
            panel_pinned: false,
            screenshot_keep_panel: true,
            hide_hint_shown: true,
            store_data_reminded: true,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
    }

    #[test]
    fn an_invalid_chord_falls_back_and_a_blank_one_stays_off() {
        let settings = Settings::from_json(r#"{"hotkeys":{"picker":"Hyper+Q","capture":"  "}}"#);
        assert_eq!(
            settings.hotkeys.picker,
            HotkeyAction::Picker.default_chord()
        );
        assert_eq!(settings.hotkeys.capture, "");
        assert!(settings.hotkeys.chord(HotkeyAction::Capture).is_none());
    }

    #[test]
    fn chords_are_stored_in_canonical_form() {
        let settings = Settings::from_json(r#"{"hotkeys":{"picker":"shift+CTRL+space"}}"#);
        assert_eq!(settings.hotkeys.picker, "Ctrl+Shift+Space");
    }

    #[test]
    fn a_shared_chord_is_kept_by_the_first_action_only() {
        let settings = Settings::from_json(
            r#"{"hotkeys":{"toggle_panel":"Ctrl+Shift+Space","picker":"Ctrl+Shift+Space"}}"#,
        );
        assert_eq!(settings.hotkeys.toggle_panel, "Ctrl+Shift+Space");
        assert_eq!(settings.hotkeys.picker, "");
        assert_eq!(settings.hotkey_conflicts(), Vec::new());
    }

    #[test]
    fn paste_next_has_a_default_chord() {
        let chords = Settings::new_install().hotkeys;
        assert!(chords.chord(HotkeyAction::PasteNext).is_some());
    }

    #[test]
    fn capture_defaults_for_new_installs_and_reset_but_an_old_file_keeps_none() {
        assert_eq!(HotkeyAction::Capture.default_chord(), "Ctrl+Alt+C");
        assert_eq!(Settings::new_install().hotkeys.capture, "Ctrl+Alt+C");
        // Reset takes the new-install chords, including Capture's.
        let mut s = Settings::default();
        s.hotkeys.capture.clear();
        s.reset_section(0);
        assert_eq!(s.hotkeys, Hotkeys::new_install());
        assert_eq!(s.hotkeys.capture, "Ctrl+Alt+C");
        // A chord chosen earlier stays.
        let old = Settings::from_json(r#"{"hotkeys":{"capture":"Ctrl+Shift+2"}}"#);
        assert_eq!(old.hotkeys.capture, "Ctrl+Shift+2");
        // A missing one is off, not the new default.
        assert_eq!(Settings::from_json("{}").hotkeys.capture, "");
    }

    #[test]
    fn paste_back_and_restart_are_off_until_the_user_picks_a_chord() {
        for hotkeys in [Settings::new_install().hotkeys, Hotkeys::default()] {
            assert_eq!(hotkeys.chord(HotkeyAction::PasteBack), None);
            assert_eq!(hotkeys.chord(HotkeyAction::PasteRestart), None);
        }
        let read = Hotkeys::from_value(&serde_json::json!({
            "paste_back": "Ctrl+Shift+B",
            "paste_restart": 5,
        }))
        .expect("an object");
        assert_eq!(read.paste_back, "Ctrl+Shift+B");
        assert_eq!(read.paste_restart, "", "a chord that is not text stays off");
        assert_eq!(
            read.paste_next, "Ctrl+Alt+V",
            "an old file keeps its legacy Paste next"
        );
    }

    #[test]
    fn the_text_size_defaults_to_the_system_one_and_round_trips() {
        assert_eq!(Settings::default().text_size, TextSize::System);
        assert_eq!(Settings::from_json("{}").text_size, TextSize::System);
        for size in TextSize::ALL {
            let settings = Settings {
                text_size: size,
                ..Settings::default()
            };
            assert_eq!(Settings::from_json(&settings.to_json()).text_size, size);
        }
        assert!(
            Settings::default()
                .to_json()
                .contains("\"text_size\": \"system\"")
        );
        // An unknown value keeps the other fields and gives the default.
        let odd = Settings::from_json(r#"{"text_size":"huge","theme":"dark"}"#);
        assert_eq!(odd.text_size, TextSize::System);
        assert_eq!(odd.theme, Theme::Dark);
    }

    #[test]
    fn the_text_scale_is_the_fixed_percentage_or_windows_and_always_in_range() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(TextSize::P100.scale(2.0), 1.0));
        assert!(near(TextSize::P125.scale(1.0), 1.25));
        assert!(near(TextSize::P150.scale(1.0), 1.5));
        assert!(near(TextSize::P175.scale(1.0), 1.75));
        assert!(near(TextSize::P200.scale(1.0), 2.0));
        assert!(near(TextSize::P225.scale(1.0), 2.25));
        assert!(near(TextSize::System.scale(1.0), 1.0));
        assert!(near(TextSize::System.scale(1.5), 1.5));
        // Windows' value is held to 1.0 ..= 2.25, whatever it says.
        assert!(near(TextSize::System.scale(0.2), 1.0));
        assert!(near(TextSize::System.scale(9.0), 2.25));
        assert!(near(TextSize::System.scale(f32::NAN), 1.0));
        assert!(near(TextSize::System.scale(f32::INFINITY), 2.25));
    }

    #[test]
    fn a_new_file_starts_with_the_terminals_that_need_another_paste_key() {
        let settings = Settings::default();
        let find = |exe: &str| {
            settings
                .programs
                .iter()
                .find(|r| r.exe == exe)
                .map(|r| r.paste)
        };
        assert_eq!(find("mintty.exe"), Some(ProgramPaste::ShiftInsert));
        assert_eq!(find("alacritty.exe"), Some(ProgramPaste::CtrlShiftV));
        assert_eq!(find("notepad.exe"), None);
        assert_eq!(settings.no_paste_apps.len(), 0);
        // Those rules are what pastes: ShiftInsert for mintty.
        let rules = settings.paste_rules();
        assert_eq!(
            snipdeck_platform::keys::paste_key_for("MinTTY.exe", &rules),
            PasteKey::ShiftInsert
        );
    }

    #[test]
    fn an_old_file_with_a_no_paste_list_loads_into_never_paste_rules() {
        let old = Settings::from_json(
            r#"{"theme":"dark","no_paste_apps":[" KeePass.EXE ","mintty.exe","keepass.exe"]}"#,
        );
        let never: Vec<&str> = old
            .programs
            .iter()
            .filter(|r| r.paste == ProgramPaste::Never)
            .map(|r| r.exe.as_str())
            .collect();
        // An excluded program that already had a key keeps its place and becomes "never".
        assert_eq!(never, ["mintty.exe", "keepass.exe"]);
        assert_eq!(old.no_paste_apps, ["mintty.exe", "keepass.exe"]);
        assert_eq!(old.theme, Theme::Dark);
        // The rest of the built-in table is still there.
        assert!(
            old.programs
                .iter()
                .any(|r| r.exe == "putty.exe" && r.paste == ProgramPaste::ShiftInsert)
        );
        // And saving writes rules only: the old key is gone for good.
        let saved = old.to_json();
        assert!(!saved.contains("no_paste_apps"));
        assert_eq!(Settings::from_json(&saved), old);
    }

    #[test]
    fn rules_are_normalised_and_a_bad_one_keeps_the_rest() {
        let settings = Settings::from_json(
            r#"{"programs":[
                {"exe":" WT.EXE ","paste":"ctrl-shift-v"},
                {"exe":"wt.exe","paste":"never"},
                {"exe":"","paste":"ctrl-v"},
                {"exe":"zed.exe","paste":"flip"},
                5,
                {"exe":"nvim.exe","paste":"shift-insert"}
            ]}"#,
        );
        // A program named twice keeps its first place; "never" wins.
        assert_eq!(
            settings.programs,
            [
                rule("wt.exe", ProgramPaste::Never),
                rule("nvim.exe", ProgramPaste::ShiftInsert)
            ]
        );
        assert_eq!(settings.no_paste_apps, ["wt.exe"]);
        // Removing every row is a choice: no built-in rules come back.
        assert_eq!(Settings::from_json(r#"{"programs":[]}"#).programs, []);
        // A list of the wrong shape gives the starting rules.
        assert_eq!(
            Settings::from_json(r#"{"programs":7}"#).programs,
            Settings::default().programs
        );
    }

    #[test]
    fn row_density_is_comfortable_by_default_and_round_trips() {
        assert_eq!(
            Settings::from_json("{}").row_density,
            RowDensity::Comfortable
        );
        assert_eq!(
            Settings::from_json(r#"{"row_density":"compact"}"#).row_density,
            RowDensity::Compact
        );
        // A word we do not know keeps the default and leaves the other settings alone.
        let bad = Settings::from_json(r#"{"row_density":"tiny","theme":"dark"}"#);
        assert_eq!(
            (bad.row_density, bad.theme),
            (RowDensity::Comfortable, Theme::Dark)
        );
        let compact = Settings {
            row_density: RowDensity::Compact,
            ..Settings::default()
        };
        let back = Settings::from_json(&serde_json::to_string(&compact).unwrap());
        assert_eq!(back.row_density, RowDensity::Compact);
    }

    /// The date, time and date-time formats of a bare placeholder: an older file has none and
    /// reads as Windows regional; a hand-edited bad value is repaired, never fatal.
    #[test]
    fn the_date_formats_are_windows_regional_for_an_older_file() {
        use crate::moment_format::MomentChoice;
        let old = Settings::from_json(r#"{"theme":"dark","row_density":"compact"}"#);
        for format in [&old.date_format, &old.time_format, &old.datetime_format] {
            assert_eq!(format, &MomentFormat::default());
            assert_eq!(format.choice, MomentChoice::Regional);
        }
        assert_eq!(old.theme, Theme::Dark);
        assert_eq!(
            Settings::from_json("{}").date_format,
            MomentFormat::default()
        );
        assert_eq!(Settings::new_install().time_format, MomentFormat::default());
    }

    #[test]
    fn the_date_formats_round_trip_through_the_file() {
        let s = Settings {
            date_format: MomentFormat::default().with_custom("%A %-d %B").unwrap(),
            time_format: MomentFormat::default().choose(
                MomentKind::Time,
                crate::moment_format::MomentChoice::TwelveHour,
                snipdeck_core::template::Lang::En,
            ),
            datetime_format: MomentFormat::default().choose(
                MomentKind::DateTime,
                crate::moment_format::MomentChoice::Long,
                snipdeck_core::template::Lang::En,
            ),
            ..Settings::default()
        };
        let back = Settings::from_json(&serde_json::to_string(&s).unwrap());
        assert_eq!(back, s);
        // The saved word is a plain kebab-case string a person can edit.
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["date_format"]["choice"], "custom");
        assert_eq!(json["time_format"]["choice"], "twelve-hour");
    }

    #[test]
    fn a_bad_date_format_is_repaired_and_leaves_the_other_settings_alone() {
        use crate::moment_format::MomentChoice;
        let bad = Settings::from_json(
            r#"{"theme":"dark","date_format":{"choice":"weird"},
                "time_format":{"choice":"long"},
                "datetime_format":{"choice":"custom","custom":"%Q"}}"#,
        );
        assert_eq!(bad.theme, Theme::Dark);
        assert_eq!(
            bad.date_format.choice,
            MomentChoice::Regional,
            "unknown word"
        );
        assert_eq!(
            bad.time_format.choice,
            MomentChoice::Regional,
            "not a time choice"
        );
        assert_eq!(bad.datetime_format, MomentFormat::default(), "bad pattern");
        let kept = Settings::from_json(r#"{"date_format":{"choice":"iso"}}"#);
        assert_eq!(kept.date_format.choice, MomentChoice::Iso);
    }

    #[test]
    fn the_picker_side_is_below_by_default_and_old_files_load() {
        assert_eq!(Settings::from_json("{}").picker_side, PickerSide::Below);
        let old = Settings::from_json(r#"{"theme":"dark","row_density":"compact"}"#);
        assert_eq!(old.picker_side, PickerSide::Below);
        assert_eq!(old.theme, Theme::Dark);
        for (word, side) in [
            ("below", PickerSide::Below),
            ("above", PickerSide::Above),
            ("right", PickerSide::Right),
            ("left", PickerSide::Left),
        ] {
            let text = format!(r#"{{"picker_side":"{word}"}}"#);
            assert_eq!(Settings::from_json(&text).picker_side, side, "{word}");
        }
        // A word we do not know keeps the default and leaves the other settings alone.
        let bad = Settings::from_json(r#"{"picker_side":"diagonal","theme":"dark"}"#);
        assert_eq!(
            (bad.picker_side, bad.theme),
            (PickerSide::Below, Theme::Dark)
        );
        let right = Settings {
            picker_side: PickerSide::Right,
            ..Settings::default()
        };
        let back = Settings::from_json(&serde_json::to_string(&right).unwrap());
        assert_eq!(back.picker_side, PickerSide::Right);
    }

    #[test]
    fn the_panel_v2_settings_default_to_the_documented_values() {
        let d = Settings::new_install();
        assert_eq!(
            (
                d.panel_layout,
                d.panel_search,
                d.panel_switcher,
                d.tray_click,
                d.panel_open_at,
                d.panel_hide_after_use,
                d.panel_start_visible,
            ),
            (
                PanelLayout::List,
                PanelSearch::OnType,
                PanelSwitcher::Tabs,
                TrayClick::Panel,
                PanelOpenAt::Last,
                true,
                false,
            )
        );
        assert_eq!(
            Settings::from_json(&d.to_json()),
            d,
            "a file that names every setting reads back as it was"
        );
    }

    #[test]
    fn the_panel_v2_settings_round_trip_with_kebab_case_words() {
        let set = Settings {
            panel_layout: PanelLayout::Cards,
            panel_search: PanelSearch::Always,
            panel_switcher: PanelSwitcher::Menu,
            tray_click: TrayClick::Main,
            panel_open_at: PanelOpenAt::Caret,
            panel_hide_after_use: true,
            panel_start_visible: true,
            ..Settings::default()
        };
        let json = set.to_json();
        for word in [
            r#""panel_layout": "cards""#,
            r#""panel_search": "always""#,
            r#""panel_switcher": "menu""#,
            r#""tray_click": "main""#,
            r#""panel_open_at": "caret""#,
            r#""panel_hide_after_use": true"#,
            r#""panel_start_visible": true"#,
        ] {
            assert!(json.contains(word), "{word} in {json}");
        }
        assert_eq!(Settings::from_json(&json), set);
        for (word, layout) in [
            ("list", PanelLayout::List),
            ("cards", PanelLayout::Cards),
            ("compact", PanelLayout::Compact),
        ] {
            let text = format!(r#"{{"panel_layout":"{word}"}}"#);
            assert_eq!(Settings::from_json(&text).panel_layout, layout, "{word}");
        }
        for (word, at) in [
            ("last", PanelOpenAt::Last),
            ("mouse", PanelOpenAt::Mouse),
            ("caret", PanelOpenAt::Caret),
        ] {
            let text = format!(r#"{{"panel_open_at":"{word}"}}"#);
            assert_eq!(Settings::from_json(&text).panel_open_at, at, "{word}");
        }
    }

    #[test]
    fn the_click_settings_default_to_todays_behaviour_and_round_trip() {
        for d in [
            Settings::default(),
            Settings::new_install(),
            Settings::from_json("{}"),
        ] {
            assert_eq!(
                (
                    d.panel_click,
                    d.panel_middle_click,
                    d.panel_enter,
                    d.main_click
                ),
                (
                    PanelClick::Single,
                    PanelMiddleClick::Pin,
                    PanelEnter::Paste,
                    MainClick::Double
                )
            );
        }
        let set = Settings {
            panel_click: PanelClick::Paste,
            panel_middle_click: PanelMiddleClick::Nothing,
            panel_enter: PanelEnter::Copy,
            main_click: MainClick::Single,
            ..Settings::default()
        };
        let json = set.to_json();
        for word in [
            r#""panel_click": "paste""#,
            r#""panel_middle_click": "nothing""#,
            r#""panel_enter": "copy""#,
            r#""main_click": "single""#,
        ] {
            assert!(json.contains(word), "{word} in {json}");
        }
        assert_eq!(Settings::from_json(&json), set);
        for (word, mode) in [
            ("single", PanelClick::Single),
            ("double", PanelClick::Double),
            ("paste", PanelClick::Paste),
        ] {
            let text = format!(r#"{{"panel_click":"{word}"}}"#);
            assert_eq!(Settings::from_json(&text).panel_click, mode, "{word}");
        }
        // A word nobody wrote keeps the default and spoils nothing else.
        let bad = Settings::from_json(r#"{"panel_click":"triple","panel_enter":5,"theme":"dark"}"#);
        assert_eq!(
            (bad.panel_click, bad.panel_enter),
            (PanelClick::Single, PanelEnter::Paste)
        );
        assert_eq!(bad.theme, Settings::from_json(r#"{"theme":"dark"}"#).theme);
    }

    #[test]
    fn the_colour_settings_default_round_trip_and_survive_bad_entries() {
        use snipdeck_colour::{Format, InputModel, PickerStyle, Scheme};
        let d = Settings::default();
        assert!(d.show_colours_tab && d.colour_adjust_open && d.colour_copy_on_pick);
        assert_eq!(
            (
                d.colour_format,
                d.colour_scheme,
                d.colour_picker_style,
                d.colour_input_model
            ),
            (
                Format::Hex,
                Scheme::Complementary,
                PickerStyle::Square,
                InputModel::Hex
            )
        );
        assert_eq!(
            (d.colour_current.as_str(), d.colour_contrast_with.as_str()),
            ("#2870d4", "#ffffff")
        );
        assert_eq!(d.colour_save_list, None);
        let set = Settings {
            colour_format: Format::Oklch,
            colour_scheme: Scheme::Triadic,
            colour_picker_style: PickerStyle::Wheel,
            colour_input_model: InputModel::Cmyk,
            colour_current: "#3a7bd580".to_owned(),
            colour_save_list: Some("0192a3b4-0000-7000-8000-000000000001".to_owned()),
            colour_shown_list: Some("0192a3b4-0000-7000-8000-000000000002".to_owned()),
            colours_list_renamed: true,
            colours_recent: vec![snipdeck_colour::RecentColour {
                hex: "#3a7bd5".to_owned(),
                used_at: 1_789_000_000_000,
            }],
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&set.to_json()), set);
        // "name" is not a usable default; a bad colour takes the default; one bad recent goes alone.
        let odd = Settings::from_json(
            r##"{"colour_format":"name","colour_current":"blurple","colour_contrast_with":"#000000",
            "colours_recent":[{"hex":"#112233","used_at":5},{"nonsense":1},{"hex":"zzz","used_at":6}]}"##,
        );
        assert_eq!(odd.colour_format, Format::Hex);
        assert_eq!(odd.colour_current, d.colour_current);
        assert_eq!(odd.colour_contrast_with, "#000000");
        assert_eq!(odd.colours_recent.len(), 1);
    }

    #[test]
    fn each_out_of_range_symbol_or_colour_value_is_repaired_alone_in_a_valid_file() {
        use snipdeck_colour::Format;
        let d = Settings::default();
        // Valid JSON with well-typed values: `from_fields` never runs, `sanitize` must repair them.
        let tone = Settings::from_json(r#"{"symbol_tone":99}"#);
        assert_eq!(tone.symbol_tone, 5);
        let px = Settings::from_json(r#"{"symbol_icon_px":5000}"#);
        assert_eq!(px.symbol_icon_px, 64);
        let current = Settings::from_json(r#"{"colour_current":"blurple"}"#);
        assert_eq!(current.colour_current, d.colour_current);
        let with = Settings::from_json(r#"{"colour_contrast_with":"nope"}"#);
        assert_eq!(with.colour_contrast_with, d.colour_contrast_with);
        let format = Settings::from_json(r#"{"colour_format":"name"}"#);
        assert_eq!(format.colour_format, Format::Hex);
        let recent = Settings::from_json(
            r##"{"colours_recent":[{"hex":"#112233","used_at":5},{"hex":"zzz","used_at":6}]}"##,
        );
        assert_eq!(recent.colours_recent.len(), 1);
        // The tips list is bounded like the hints list.
        let tips: Vec<String> = (0..200).map(|i| format!("tip-{i}")).collect();
        let many = Settings::from_json(&format!(
            r#"{{"shortcut_tips_shown":{}}}"#,
            serde_json::to_string(&tips).unwrap_or_default()
        ));
        assert_eq!(many.shortcut_tips_shown.len(), 64);
    }

    #[test]
    fn the_symbols_tab_is_on_by_default_and_the_choice_round_trips() {
        assert!(Settings::default().show_symbols_tab);
        assert!(Settings::from_json(r#"{"version":1}"#).show_symbols_tab);
        let off = Settings {
            show_symbols_tab: false,
            ..Settings::default()
        };
        let back = Settings::from_json(&off.to_json());
        assert!(!back.show_symbols_tab);
    }

    #[test]
    fn a_version_one_file_without_the_panel_v2_fields_loads_the_defaults_and_keeps_the_rest() {
        let old = Settings::from_json(
            r#"{"version":1,"theme":"dark","picker_side":"right","show_numbers":false,"panel_width":400}"#,
        );
        let d = Settings::default();
        assert_eq!(
            (
                old.theme,
                old.picker_side,
                old.show_numbers,
                old.panel_width
            ),
            (Theme::Dark, PickerSide::Right, false, 400)
        );
        assert_eq!(
            (old.panel_layout, old.panel_search, old.panel_switcher),
            (d.panel_layout, d.panel_search, d.panel_switcher)
        );
        assert_eq!(
            (
                old.tray_click,
                old.panel_open_at,
                old.panel_hide_after_use,
                old.panel_start_visible,
            ),
            (d.tray_click, d.panel_open_at, false, false)
        );
        assert_eq!(old.version, VERSION);
        assert_eq!(
            VERSION, 1,
            "the new fields are additive: the format stays at version 1"
        );
    }

    #[test]
    fn an_unknown_panel_v2_word_falls_back_to_that_default_and_keeps_the_rest() {
        let bad = Settings::from_json(
            r#"{"panel_layout":"grid","panel_search":"sometimes","panel_switcher":"dropdown","tray_click":"both","panel_open_at":"centre","panel_hide_after_use":"yes","theme":"dark","panel_start_visible":true}"#,
        );
        let d = Settings::default();
        assert_eq!(
            (
                bad.panel_layout,
                bad.panel_search,
                bad.panel_switcher,
                bad.tray_click,
                bad.panel_open_at,
                bad.panel_hide_after_use,
            ),
            (
                d.panel_layout,
                d.panel_search,
                d.panel_switcher,
                d.tray_click,
                d.panel_open_at,
                d.panel_hide_after_use,
            )
        );
        assert_eq!(bad.theme, Theme::Dark);
        assert!(
            bad.panel_start_visible,
            "a good field next to bad ones is kept"
        );
    }

    #[test]
    fn showing_the_panel_at_sign_in_needs_start_with_windows() {
        let mut s = Settings {
            panel_start_visible: true,
            ..Settings::default()
        };
        assert!(!s.starts_visible(), "no autostart, no effect");
        s.autostart = true;
        assert!(s.starts_visible());
        s.panel_start_visible = false;
        assert!(!s.starts_visible());
        // Turning autostart off does not forget the choice.
        let kept = Settings {
            autostart: false,
            panel_start_visible: true,
            ..Settings::default()
        };
        let back = Settings::from_json(&kept.to_json());
        assert!(back.panel_start_visible);
    }

    /// The file the Windows 1.0 check starts with. A renamed or refused field would fall back to its default there without
    /// a word, and the check would then wait for a shortcut or a time that is not set.
    #[test]
    fn the_settings_of_the_windows_check_are_all_read() {
        let text = include_str!("../../../tools/windows-test/release/settings.json");
        let read = Settings::from_json(text);
        assert!(read.later.is_empty(), "unknown: {:?}", read.later);
        assert!(
            read.hotkeys.later.is_empty(),
            "unknown: {:?}",
            read.hotkeys.later
        );
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let back: serde_json::Value = serde_json::from_str(&read.to_json()).unwrap();
        for (name, value) in file.as_object().unwrap() {
            if name == "hotkeys" {
                for (key, chord) in value.as_object().unwrap() {
                    assert_eq!(&back["hotkeys"][key], chord, "{key}");
                }
            } else {
                assert_eq!(&back[name], value, "{name}");
            }
        }
    }
}
