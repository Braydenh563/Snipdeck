//! Where the app keeps things, and loading the settings file.

use std::path::{Path, PathBuf};

use crate::settings::Settings;

/// The settings file inside the data folder.
pub const SETTINGS_FILE: &str = "settings.json";
/// Where a settings file that could not be read as it stands is set aside.
pub const BAD_FILE: &str = "settings.json.bad";
/// How many earlier set-aside files are kept beside [`BAD_FILE`], as `.1` (newest) to `.3`.
const OLDER_BAD: u32 = 3;

/// The user's profile folder: `%USERPROFILE%` on Windows, `$HOME` elsewhere.
#[must_use]
pub fn home_dir() -> Option<PathBuf> {
    let home = if cfg!(windows) {
        std::env::var_os("USERPROFILE")
    } else {
        std::env::var_os("HOME")
    }?;
    Some(PathBuf::from(home))
}

/// The user's Documents folder, where exports go (not checked to exist).
#[must_use]
pub fn documents_folder() -> Option<PathBuf> {
    Some(home_dir()?.join("Documents"))
}

/// The data folder: `%LOCALAPPDATA%\Snipdeck` on Windows (the database must not roam),
/// `$XDG_DATA_HOME/snipdeck` or `~/.local/share/snipdeck` elsewhere. `env` reads an
/// environment variable; `windows` says which rule applies.
#[must_use]
pub fn data_dir(env: &dyn Fn(&str) -> Option<String>, windows: bool) -> Option<PathBuf> {
    let non_empty = |name: &str| env(name).filter(|v| !v.trim().is_empty());
    if windows {
        return non_empty("LOCALAPPDATA").map(|base| Path::new(&base).join("Snipdeck"));
    }
    non_empty("XDG_DATA_HOME")
        .map(|base| Path::new(&base).join("snipdeck"))
        .or_else(|| non_empty("HOME").map(|home| Path::new(&home).join(".local/share/snipdeck")))
}

/// `folder` when it is not `usual`, the folder a start without `--data-dir` uses: such a library
/// leaves the Explorer entries and "Start with Windows" alone.
#[must_use]
pub fn other_library(folder: &Path, usual: Option<&Path>) -> Option<String> {
    let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let folder = real(folder);
    (usual.map(real).as_ref() != Some(&folder)).then(|| folder.display().to_string())
}

/// What a Windows entry should be: `None` leaves it, `Some(on)` sets it. The usual
/// library follows its setting; another one only keeps up an entry switched on in it.
#[must_use]
pub fn windows_entry(setting_on: bool, other: Option<&str>, chosen_here: &str) -> Option<bool> {
    match other {
        None => Some(setting_on),
        Some(folder) => (setting_on && folder == chosen_here).then_some(true),
    }
}

/// The file whose presence next to the program makes it portable.
pub const PORTABLE_MARKER: &str = "portable";

/// The portable data folder: `data` beside the program when a [`PORTABLE_MARKER`] file sits there
/// (the unzipped portable build on a USB stick), so nothing is written to the machine.
#[must_use]
pub fn portable_dir(exe_dir: &Path) -> Option<PathBuf> {
    exe_dir
        .join(PORTABLE_MARKER)
        .is_file()
        .then(|| exe_dir.join("data"))
}

/// What reading the settings file found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadOutcome {
    /// There is no file yet: first run, defaults.
    Missing,
    /// The file was read (out-of-range values clamped; nothing to set aside).
    Read,
    /// The file did not parse as it stands and was moved to `settings.json.bad`; what could be
    /// salvaged is used, and the host writes it back at once with [`write_salvaged`] so the
    /// next launch finds it (not defaults).
    SetAside,
    /// A file exists but could not be read, or could not be set aside: it is the only copy of what
    /// the user had, and the defaults in use are **not** what it holds. It must not be
    /// overwritten (see [`Loaded::may_save`]).
    Untouchable,
}

/// The settings and how reading them went.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The settings to run with.
    pub settings: Settings,
    /// What was found.
    pub outcome: LoadOutcome,
}

impl LoadOutcome {
    /// The toast that tells the user their settings did not load as written, if one is due:
    /// a damaged file that was set aside, or one that could not be read (the defaults are in use
    /// and nothing will be saved).
    #[must_use]
    pub fn toast(self) -> Option<crate::toast::Toast> {
        use crate::toast::{Toast, ToastKind, ToastMessage};
        let message = match self {
            Self::Missing | Self::Read => return None,
            Self::SetAside => ToastMessage::SettingsDamaged,
            Self::Untouchable => ToastMessage::SettingsUnreadable,
        };
        Some(Toast {
            kind: ToastKind::Danger,
            message,
        })
    }
}

impl Loaded {
    /// Whether writing the settings file is safe. `false` when the file on disk holds something
    /// the app could not use and could not keep a copy of: saving would destroy it.
    #[must_use]
    pub fn may_save(&self) -> bool {
        self.outcome != LoadOutcome::Untouchable
    }
}

/// Decodes the file's bytes. Notepad adds a UTF-8 byte-order mark ("UTF-8 with BOM", and in older
/// versions by default) or saves UTF-16 with a mark ("Unicode"): both are accepted. Anything else
/// is read as UTF-8 with replacement characters.
fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], word: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| word(*c)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => {
            let text = String::from_utf8_lossy(bytes);
            text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned()
        }
    }
}

/// The settings in `folder`, read without changing anything: a damaged file is not set aside
/// (for diagnostics that may run beside a running app). Same values as [`read_settings`].
#[must_use]
pub fn peek_settings(folder: &Path) -> Settings {
    match std::fs::read(folder.join(SETTINGS_FILE)) {
        Ok(bytes) => Settings::from_json(&decode(&bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::new_install(),
        Err(_) => Settings::default(),
    }
}

/// Reads the settings from `folder`. A missing file gives the new-install settings
/// ([`Settings::new_install`]); an unreadable one gives the legacy defaults, and a damaged one keeps
/// whatever parses ([`Settings::from_json`] never fails).
///
/// A file that does not parse as it stands (not JSON, cut short, a field of the wrong type) is
/// moved to `settings.json.bad` first, so the next save does not overwrite the only copy of what
/// the user had; a previous `.bad` moves to `.bad.1`. Out-of-range values that parse are not damage:
/// they are clamped and the file is left alone. A file that cannot be read at all, or cannot be
/// moved, is left where it is and reported as [`LoadOutcome::Untouchable`].
#[must_use]
pub fn read_settings(folder: &Path) -> Loaded {
    let path = folder.join(SETTINGS_FILE);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Loaded {
                settings: Settings::new_install(),
                outcome: LoadOutcome::Missing,
            };
        }
        Err(_) => {
            return Loaded {
                settings: Settings::default(),
                outcome: LoadOutcome::Untouchable,
            };
        }
    };
    let text = decode(&bytes);
    let mut outcome = LoadOutcome::Read;
    if serde_json::from_str::<Settings>(&text).is_err() {
        let set_aside =
            make_room_for_bad(folder).and_then(|()| std::fs::rename(&path, folder.join(BAD_FILE)));
        outcome = match set_aside {
            Ok(()) => LoadOutcome::SetAside,
            Err(_) => LoadOutcome::Untouchable,
        };
    }
    Loaded {
        settings: Settings::from_json(&text),
        outcome,
    }
}

/// Frees the [`BAD_FILE`] name: an earlier set-aside moves to `.1`, `.1` to `.2` and so on, as
/// far as the first free number; with none free the oldest is dropped. Numbers rather than
/// times, so no clock is needed. An error (a file held by another program) leaves the damaged
/// file where it is.
fn make_room_for_bad(folder: &Path) -> std::io::Result<()> {
    if !folder.join(BAD_FILE).is_file() {
        return Ok(());
    }
    let older = |n| folder.join(format!("{BAD_FILE}.{n}"));
    let free = (1..OLDER_BAD)
        .find(|&n| !older(n).exists())
        .unwrap_or(OLDER_BAD);
    for n in (1..free).rev() {
        std::fs::rename(older(n), older(n + 1))?;
    }
    std::fs::rename(folder.join(BAD_FILE), older(1))
}

/// Writes the salvaged settings to a fresh `settings.json` when the old file was just set aside
/// ([`LoadOutcome::SetAside`]), and does nothing for any other outcome.
///
/// Without this the salvaged values (the no-paste list above all) would apply to this run only:
/// the next launch would find no file and use the defaults. The host calls it once, right after
/// [`read_settings`], when it may save at all.
///
/// # Errors
///
/// Any I/O error from [`write_atomic`](crate::settings_store::write_atomic); the `.bad` copy is
/// intact either way.
pub fn write_salvaged(folder: &Path, loaded: &Loaded) -> std::io::Result<()> {
    if loaded.outcome == LoadOutcome::SetAside {
        crate::settings_store::write_atomic(folder, &loaded.settings)?;
    }
    Ok(())
}

/// What the settings saver should take as "on disk now": the loaded settings, except when a
/// damaged file was set aside and writing the salvaged copy failed. Then no file exists, so the
/// baseline is the new-install settings a fresh launch would read, and the first change (or the first poll
/// with the salvaged values in use) writes the file.
#[must_use]
pub fn saver_baseline(loaded: &Loaded, salvage_written: bool) -> Settings {
    if loaded.outcome == LoadOutcome::SetAside && !salvage_written {
        Settings::new_install()
    } else {
        loaded.settings.clone()
    }
}

/// Opens the library in `folder`; `backups` is where the user's backups are (for the notice). One
/// that is damaged (not a database, corrupt, empty beside backups, another program's) is kept in
/// `snipdeck.damaged-<stamp>/` and a fresh one opens, with a Danger notice pointing at Settings >
/// Restore. Everything else (a failed migration of an intact database, another Snipdeck holding
/// the folder, a newer database, a full or read-only disk, a read that failed) is an error and
/// nothing moves: the start-up failure window ([`crate::open_failure`]) says which and offers
/// what can help.
///
/// # Errors
/// The store's error when the library cannot be opened and moving it aside is not safe.
pub fn open_library_folder(
    folder: &Path,
    backups: &Path,
    now: jiff::Timestamp,
) -> Result<(snipdeck_store::Store, Option<crate::toast::Toast>), snipdeck_store::Error> {
    open_folder_with(folder, backups, now, |f, stem| {
        snipdeck_store::Store::open_or_set_aside(f, stem)
    })
}

/// "Start a new library" in the start-up failure window: like [`open_library_folder`], but a
/// library that does not open is kept in `snipdeck.damaged-<stamp>/` whatever stopped it, and a
/// fresh one opens with the same notice. Nothing is deleted.
///
/// # Errors
/// The store's error when the folder is held by another Snipdeck, the library cannot be moved,
/// or the fresh one cannot be opened (the move is then undone).
pub fn open_library_folder_aside(
    folder: &Path,
    backups: &Path,
    now: jiff::Timestamp,
) -> Result<(snipdeck_store::Store, Option<crate::toast::Toast>), snipdeck_store::Error> {
    open_folder_with(folder, backups, now, |f, stem| {
        snipdeck_store::Store::open_setting_aside(f, stem)
    })
}

/// Whether `backups` holds a backup to restore.
#[must_use]
pub fn has_backup(backups: &Path) -> bool {
    snipdeck_portable::backup::list_backups(backups).is_ok_and(|list| !list.is_empty())
}

fn open_folder_with(
    folder: &Path,
    backups: &Path,
    now: jiff::Timestamp,
    open: impl FnOnce(
        &Path,
        &str,
    ) -> Result<(snipdeck_store::Store, Option<String>), snipdeck_store::Error>,
) -> Result<(snipdeck_store::Store, Option<crate::toast::Toast>), snipdeck_store::Error> {
    let stamp = now
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("%Y%m%d-%H%M");
    let stem = (0..100)
        .map(|n| {
            if n == 0 {
                format!("snipdeck.damaged-{stamp}")
            } else {
                format!("snipdeck.damaged-{stamp}-{n}")
            }
        })
        .find(|stem| !folder.join(stem).exists())
        .unwrap_or_else(|| format!("snipdeck.damaged-{stamp}-x"));
    let (store, kept) = open(folder, &stem)?;
    let has_backup = has_backup(backups);
    let toast = kept.map(|folder| crate::toast::Toast {
        kind: crate::toast::ToastKind::Danger,
        message: crate::toast::ToastMessage::LibrarySetAside { folder, has_backup },
    });
    Ok((store, toast))
}

/// The start-up warning for a data folder on a network drive or in a synced folder, `None` for a
/// plain local one. Judged from the path alone, as Help's check is.
#[must_use]
pub fn data_folder_risk_toast(folder: &std::path::Path) -> Option<crate::toast::Toast> {
    use snipdeck_portable::FolderRisk;
    let service = match snipdeck_portable::folder_risks(folder).first()? {
        FolderRisk::Network => String::new(),
        FolderRisk::Synced(name) => (*name).to_owned(),
    };
    Some(crate::toast::Toast {
        kind: crate::toast::ToastKind::Danger,
        message: crate::toast::ToastMessage::DataFolderAtRisk { service },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_data_folder_on_a_share_or_in_a_synced_folder_is_warned_about_at_start() {
        use crate::toast::ToastMessage::DataFolderAtRisk;
        let said = |p: &str| data_folder_risk_toast(std::path::Path::new(p)).map(|t| t.message);
        assert_eq!(said("C:/Users/me/AppData/Roaming/Snipdeck"), None);
        assert_eq!(
            said("//nas/share/snipdeck"),
            Some(DataFolderAtRisk {
                service: String::new()
            })
        );
        assert_eq!(
            said("D:/DropBox/snip"),
            Some(DataFolderAtRisk {
                service: "Dropbox".to_owned()
            })
        );
    }

    #[test]
    fn only_a_folder_other_than_the_usual_one_is_another_library() {
        let (usual, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        assert_eq!(other_library(usual.path(), Some(usual.path())), None);
        assert_eq!(
            other_library(&usual.path().join("."), Some(usual.path())),
            None
        );
        assert!(other_library(other.path(), Some(usual.path())).is_some());
        assert!(other_library(other.path(), None).is_some());
    }

    #[test]
    fn another_library_leaves_windows_alone_until_an_entry_is_switched_on_in_it() {
        assert_eq!(windows_entry(true, None, ""), Some(true));
        assert_eq!(windows_entry(false, None, ""), Some(false));
        assert_eq!(windows_entry(true, Some("B"), ""), None);
        assert_eq!(
            windows_entry(true, Some("B"), "A"),
            None,
            "a copied settings file"
        );
        assert_eq!(windows_entry(false, Some("B"), "B"), None);
        assert_eq!(windows_entry(true, Some("B"), "B"), Some(true));
    }

    #[test]
    fn a_portable_marker_beside_the_program_selects_its_data_folder() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert_eq!(portable_dir(dir.path()), None);
        std::fs::write(dir.path().join(PORTABLE_MARKER), "").expect("marker");
        assert_eq!(portable_dir(dir.path()), Some(dir.path().join("data")));
        // A folder of that name is not the marker.
        let other = tempfile::tempdir().expect("temp dir");
        std::fs::create_dir(other.path().join(PORTABLE_MARKER)).expect("dir");
        assert_eq!(portable_dir(other.path()), None);
    }

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn a_damaged_or_unreadable_settings_file_earns_a_toast_and_a_good_one_does_not() {
        use crate::toast::ToastMessage;
        let message = |o: LoadOutcome| o.toast().map(|t| t.message);
        assert_eq!(message(LoadOutcome::Missing), None);
        assert_eq!(message(LoadOutcome::Read), None);
        assert_eq!(
            message(LoadOutcome::SetAside),
            Some(ToastMessage::SettingsDamaged)
        );
        assert_eq!(
            message(LoadOutcome::Untouchable),
            Some(ToastMessage::SettingsUnreadable)
        );
    }

    #[test]
    fn windows_uses_local_app_data() {
        let vars = [("LOCALAPPDATA", "C:\\Users\\a\\AppData\\Local")];
        let dir = data_dir(&env(&vars), true).expect("dir");
        assert!(dir.ends_with("Snipdeck"), "{dir:?}");
        assert!(dir.starts_with("C:\\Users\\a\\AppData\\Local"), "{dir:?}");
        assert_eq!(data_dir(&env(&[]), true), None);
    }

    #[test]
    fn elsewhere_prefers_xdg_then_home() {
        let both = [("XDG_DATA_HOME", "/x"), ("HOME", "/home/a")];
        assert_eq!(
            data_dir(&env(&both), false),
            Some(PathBuf::from("/x/snipdeck"))
        );
        let home = [("HOME", "/home/a"), ("XDG_DATA_HOME", "  ")];
        assert_eq!(
            data_dir(&env(&home), false),
            Some(PathBuf::from("/home/a/.local/share/snipdeck"))
        );
        assert_eq!(data_dir(&env(&[]), false), None);
    }

    #[test]
    fn settings_load_tolerantly() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path().to_path_buf();
        assert_eq!(
            read_settings(&dir).settings,
            Settings::new_install(),
            "no file"
        );
        std::fs::write(dir.join(SETTINGS_FILE), "{ not json").expect("write");
        let damaged = read_settings(&dir).settings;
        assert!(
            !damaged.recent_history,
            "a damaged file is an existing install"
        );
        assert_eq!(damaged.hotkeys.toggle_panel, "Ctrl+Alt+Space");
        std::fs::write(
            dir.join(SETTINGS_FILE),
            r#"{"panel_width": 400, "theme": 7}"#,
        )
        .expect("write");
        let settings = read_settings(&dir).settings;
        assert_eq!(settings.panel_width, 400, "the good field is kept");
        assert_eq!(
            settings.theme,
            crate::settings::Theme::System,
            "the bad one is not"
        );
    }

    #[test]
    fn a_failed_salvage_write_starts_the_saver_from_the_defaults() {
        let salvaged = Settings {
            no_paste_apps: vec!["keepass.exe".to_owned()],
            ..Settings::default()
        };
        let loaded = Loaded {
            settings: salvaged.clone(),
            outcome: LoadOutcome::SetAside,
        };
        assert_eq!(saver_baseline(&loaded, true), salvaged, "the file holds it");
        assert_eq!(
            saver_baseline(&loaded, false),
            Settings::new_install(),
            "no file: the saver must write the salvaged values"
        );
        let read = Loaded {
            outcome: LoadOutcome::Read,
            ..loaded
        };
        assert_eq!(saver_baseline(&read, false), salvaged);
    }

    #[test]
    fn a_damaged_file_is_set_aside_as_bad_and_what_parses_is_kept() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let cut = r#"{"panel_width": 400, "no_paste_apps": ["keepass.exe", "bank"#;
        std::fs::write(dir.join(SETTINGS_FILE), cut).expect("write");
        let settings = read_settings(dir).settings;
        assert_eq!(
            settings.no_paste_apps,
            ["keepass.exe"],
            "the safety list survives"
        );
        assert!(!dir.join(SETTINGS_FILE).exists(), "moved, not copied");
        assert_eq!(
            std::fs::read_to_string(dir.join(BAD_FILE)).expect("bad"),
            cut
        );

        // A second damaged file takes the .bad name; the first moves to .bad.1.
        std::fs::write(dir.join(SETTINGS_FILE), "{ nope").expect("write");
        let _ = read_settings(dir).settings;
        assert_eq!(
            std::fs::read_to_string(dir.join(BAD_FILE)).expect("bad"),
            "{ nope"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("settings.json.bad.1")).expect("older"),
            cut
        );
    }

    #[test]
    fn only_the_oldest_of_five_set_asides_is_dropped() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        for n in 1..=5 {
            std::fs::write(dir.join(SETTINGS_FILE), format!("{{ broken {n}")).expect("write");
            assert_eq!(read_settings(dir).outcome, LoadOutcome::SetAside, "{n}");
        }
        let kept = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        for (name, n) in [("", 5), (".1", 4), (".2", 3), (".3", 2)] {
            assert_eq!(
                kept(&format!("{BAD_FILE}{name}")),
                Some(format!("{{ broken {n}")),
                "{name}"
            );
        }
        assert_eq!(kept(&format!("{BAD_FILE}.4")), None);
    }

    #[test]
    fn a_free_number_means_nothing_is_dropped() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        for (name, text) in [("", "new"), (".2", "old"), (".3", "oldest")] {
            std::fs::write(dir.join(format!("{BAD_FILE}{name}")), text).expect("write");
        }
        std::fs::write(dir.join(SETTINGS_FILE), "{ broken").expect("write");
        assert_eq!(read_settings(dir).outcome, LoadOutcome::SetAside);
        let kept = |name: &str| std::fs::read_to_string(dir.join(format!("{BAD_FILE}{name}"))).ok();
        assert_eq!(kept(".1").as_deref(), Some("new"));
        assert_eq!(kept(".2").as_deref(), Some("old"));
        assert_eq!(kept(".3").as_deref(), Some("oldest"));
    }

    #[test]
    fn salvaged_settings_are_written_at_once_so_the_next_launch_keeps_them() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let cut = r#"{"panel_width": 400, "no_paste_apps": ["keepass.exe", "bank"#;
        std::fs::write(dir.join(SETTINGS_FILE), cut).expect("write");
        let loaded = read_settings(dir);
        assert_eq!(loaded.outcome, LoadOutcome::SetAside);
        write_salvaged(dir, &loaded).expect("write salvaged");
        assert_eq!(
            std::fs::read_to_string(dir.join(BAD_FILE)).expect("bad"),
            cut,
            "the damaged text is still kept"
        );
        let next = read_settings(dir);
        assert_eq!(next.outcome, LoadOutcome::Read, "a fresh, valid file");
        assert_eq!(next.settings.no_paste_apps, ["keepass.exe"]);
        assert_eq!(
            next.settings, loaded.settings,
            "what was salvaged is what is on disk"
        );
    }

    #[test]
    fn write_salvaged_does_nothing_unless_a_file_was_set_aside() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let missing = read_settings(dir);
        write_salvaged(dir, &missing).expect("missing");
        assert!(
            !dir.join(SETTINGS_FILE).exists(),
            "first run writes nothing"
        );

        let good = r#"{"panel_width": 400}"#;
        std::fs::write(dir.join(SETTINGS_FILE), good).expect("write");
        let read = read_settings(dir);
        write_salvaged(dir, &read).expect("read");
        assert_eq!(
            std::fs::read_to_string(dir.join(SETTINGS_FILE)).expect("file"),
            good,
            "a good file is left byte for byte"
        );

        let untouchable = Loaded {
            settings: Settings::default(),
            outcome: LoadOutcome::Untouchable,
        };
        write_salvaged(dir, &untouchable).expect("untouchable");
        assert_eq!(
            std::fs::read_to_string(dir.join(SETTINGS_FILE)).expect("file"),
            good
        );
    }

    #[test]
    fn a_wrong_type_is_damage_but_an_out_of_range_number_is_not() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        std::fs::write(dir.join(SETTINGS_FILE), r#"{"theme": 7}"#).expect("write");
        let _ = read_settings(dir).settings;
        assert!(dir.join(BAD_FILE).exists());

        std::fs::remove_file(dir.join(BAD_FILE)).expect("remove");
        std::fs::write(dir.join(SETTINGS_FILE), r#"{"panel_width": 9999}"#).expect("write");
        assert_eq!(read_settings(dir).settings.panel_width, 480, "clamped");
        assert!(dir.join(SETTINGS_FILE).exists());
        assert!(!dir.join(BAD_FILE).exists());
    }

    #[test]
    fn a_good_or_missing_file_makes_no_bad_file() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let _ = read_settings(dir).settings;
        std::fs::write(dir.join(SETTINGS_FILE), Settings::default().to_json()).expect("write");
        let _ = read_settings(dir).settings;
        assert!(!dir.join(BAD_FILE).exists());
    }

    #[test]
    fn a_byte_order_mark_from_notepad_is_not_damage() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let json = r#"{"panel_width": 400, "no_paste_apps": ["keepass.exe"]}"#;
        std::fs::write(dir.join(SETTINGS_FILE), format!("\u{feff}{json}")).expect("write");
        let loaded = read_settings(dir);
        assert_eq!(loaded.outcome, LoadOutcome::Read);
        assert_eq!(loaded.settings.panel_width, 400);
        assert_eq!(loaded.settings.no_paste_apps, ["keepass.exe"]);
        assert!(dir.join(SETTINGS_FILE).exists(), "left in place");
        assert!(!dir.join(BAD_FILE).exists());
    }

    #[test]
    fn utf16_files_with_a_mark_are_read_too() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let json = r#"{"panel_width": 410}"#;
        let le: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(json.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        std::fs::write(dir.join(SETTINGS_FILE), &le).expect("write");
        assert_eq!(read_settings(dir).settings.panel_width, 410);
        let be: Vec<u8> = [0xFE, 0xFF]
            .into_iter()
            .chain(json.encode_utf16().flat_map(u16::to_be_bytes))
            .collect();
        std::fs::write(dir.join(SETTINGS_FILE), &be).expect("write");
        let loaded = read_settings(dir);
        assert_eq!(loaded.settings.panel_width, 410);
        assert_eq!(loaded.outcome, LoadOutcome::Read);
    }

    #[test]
    fn the_outcome_says_what_was_found() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let missing = read_settings(dir);
        assert_eq!(missing.outcome, LoadOutcome::Missing);
        assert!(missing.may_save());
        std::fs::write(dir.join(SETTINGS_FILE), "{ cut").expect("write");
        let aside = read_settings(dir);
        assert_eq!(aside.outcome, LoadOutcome::SetAside);
        assert!(aside.may_save(), "the old text is safe in .bad");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_to_be_overwritten() {
        // A directory where the file should be: reading fails with something other than "not found".
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        std::fs::create_dir(dir.join(SETTINGS_FILE)).expect("dir");
        let loaded = read_settings(dir);
        assert_eq!(loaded.outcome, LoadOutcome::Untouchable);
        assert!(!loaded.may_save());
        assert_eq!(loaded.settings, Settings::default());
        // Legacy values, not the new-install ones: a user who left Recent off stays off.
        assert!(!loaded.settings.recent_history);
        assert!(!loaded.settings.panel_hide_after_use);
        assert_eq!(loaded.settings.hotkeys.toggle_panel, "Ctrl+Alt+Space");
        assert_eq!(loaded.settings.hotkeys.paste_next, "Ctrl+Alt+V");
    }

    #[test]
    fn only_a_missing_file_gets_the_new_install_settings() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let fresh = read_settings(dir).settings;
        assert!(!fresh.recent_history && !fresh.recent_history_asked && fresh.panel_hide_after_use);
        assert_eq!(fresh.hotkeys.toggle_panel, "Ctrl+Shift+Y");
        std::fs::write(dir.join(SETTINGS_FILE), "{}").expect("write");
        assert_eq!(read_settings(dir).settings, Settings::default());
    }

    #[test]
    fn a_damaged_file_that_cannot_be_set_aside_is_left_alone_and_not_to_be_overwritten() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let cut = r#"{"no_paste_apps": ["keepass.exe", "bank"#;
        std::fs::write(dir.join(SETTINGS_FILE), cut).expect("write");
        // A non-empty directory at the .bad name: the rename onto it fails.
        std::fs::create_dir(dir.join(BAD_FILE)).expect("dir");
        std::fs::write(dir.join(BAD_FILE).join("keep"), "x").expect("write");
        let loaded = read_settings(dir);
        assert_eq!(loaded.outcome, LoadOutcome::Untouchable);
        assert!(!loaded.may_save());
        assert_eq!(
            loaded.settings.no_paste_apps,
            ["keepass.exe"],
            "the salvage still protects this run"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join(SETTINGS_FILE)).expect("still there"),
            cut
        );
    }
    #[test]
    fn a_library_that_cannot_be_opened_starts_fresh_with_a_danger_notice() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("snipdeck.db"), vec![7u8; 2048]).unwrap();
        let now: jiff::Timestamp = "2026-11-16T10:00:00Z".parse().unwrap();
        let (_store, toast) = open_library_folder(
            dir.path(),
            &snipdeck_portable::backup::backups_dir(dir.path()),
            now,
        )
        .unwrap();
        let toast = toast.expect("a notice");
        assert_eq!(toast.kind, crate::toast::ToastKind::Danger);
        let crate::toast::ToastMessage::LibrarySetAside { folder, has_backup } = &toast.message
        else {
            panic!("the set-aside notice");
        };
        assert!(folder.starts_with("snipdeck.damaged-"));
        assert!(!has_backup, "no backup in this folder");
        let kept: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("snipdeck.damaged-"))
            .collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(
            std::fs::read(dir.path().join(&kept[0]).join("snipdeck.db")).unwrap(),
            vec![7u8; 2048]
        );
    }

    #[test]
    fn the_set_aside_notice_finds_a_backup_in_the_chosen_folder() {
        let dir = tempfile::tempdir().unwrap();
        let chosen = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("snipdeck.db"), vec![7u8; 2048]).unwrap();
        std::fs::write(
            chosen.path().join("snipdeck-backup-20261115.snipdeck"),
            b"x",
        )
        .unwrap();
        let now: jiff::Timestamp = "2026-11-16T10:00:00Z".parse().unwrap();
        let (_store, toast) = open_library_folder(dir.path(), chosen.path(), now).unwrap();
        let crate::toast::ToastMessage::LibrarySetAside { has_backup, .. } =
            toast.expect("a notice").message
        else {
            panic!("the set-aside notice");
        };
        assert!(has_backup, "the chosen folder holds a backup");
    }

    #[test]
    fn a_library_held_by_another_snipdeck_is_not_moved() {
        let dir = tempfile::tempdir().unwrap();
        let _held = snipdeck_store::Store::open(dir.path()).unwrap();
        let now: jiff::Timestamp = "2026-11-16T10:00:00Z".parse().unwrap();
        assert!(open_library_folder(dir.path(), dir.path(), now).is_err());
        assert!(dir.path().join("snipdeck.db").is_file());
    }
}
