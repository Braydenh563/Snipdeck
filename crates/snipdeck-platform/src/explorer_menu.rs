//! The Explorer right-click entries of an unpackaged Snipdeck ("Save contents to Snipdeck" and "Save path
//! to Snipdeck"), as registry values.
//!
//! Portable, so the exact keys, the command lines and the quoting are tested on any platform;
//! `windows::explorer_menu` writes them under `HKCU\Software\Classes\*\shell`.
//!
//! **Which menu this reaches.** A classic shell verb in the registry shows on Windows 11 only under
//! "Show more options" (Shift+F10 opens it at once); Windows 10 shows it in the one menu. The
//! Windows 11 top-level menu takes only an `IExplorerCommand` handler from a package with identity,
//! which the Store (MSIX) build declares (`crates/snipdeck-shell`, `packaging/msix`). A packaged app
//! cannot write these keys for Explorer to see (its HKCU writes are redirected), so the packaged
//! build uses the manifest entry alone.
//!
//! One verb handles one file: the verbs use the `Document` selection model, so Explorer starts
//! `snipdeck.exe` once per selected file (and hides the verb past 15 files). Each start hands its
//! file to the running instance (`crate::handover`) and exits.

use crate::handover::SaveMode;

/// The key under `HKCU\Software\Classes\*\shell` of "Save contents to Snipdeck".
pub const SAVE_FILES_VERB: &str = "Snipdeck.SaveFile";
/// The key under `HKCU\Software\Classes\*\shell` of "Save path to Snipdeck".
pub const SAVE_PATH_VERB: &str = "Snipdeck.SavePath";
/// The parent of the verbs: every file, for the current user.
pub const SHELL_KEY: &str = r"Software\Classes\*\shell";
/// The shell's stand-in for the one selected file in a verb's command.
pub const FILE_ARGUMENT: &str = "\"%1\"";

/// The texts Explorer shows, in the language Snipdeck shows now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    /// "Save contents to Snipdeck".
    pub save_files: String,
    /// "Save path to Snipdeck".
    pub save_path: String,
}

/// Where the Store build keeps the switch and the words for its handler DLL: values of
/// `HKCU\Software\Snipdeck`, which the app and the DLL of one package read and write alike (a
/// packaged app's registry writes are private to its package). The DLL cannot reach the app's
/// settings or translations, so the app copies what it needs here.
pub const STATE_KEY: &str = r"Software\Snipdeck";
/// `"1"` (shown) or `"0"` (hidden); absent counts as shown, like the setting's default.
pub const STATE_ENABLED: &str = "ExplorerMenu";
/// The words of "Save contents to Snipdeck" in the language Snipdeck shows.
pub const STATE_SAVE_FILES: &str = "ExplorerMenuSaveFiles";
/// The words of "Save path to Snipdeck".
pub const STATE_SAVE_PATH: &str = "ExplorerMenuSavePath";

/// How many files one menu choice hands over: one more than the running instance saves, so it can
/// say that some were left out.
pub const MAX_FILES_HANDED: usize = crate::handover::MAX_SAVE_FILES + 1;

/// The arguments for `snipdeck.exe` that hand over the files an Explorer handler was given: the
/// mode's flag and a word for each of the first [`MAX_FILES_HANDED`] paths. A path the running
/// instance would accept is passed as it is; one it would refuse (a network share, WSL, too long)
/// is passed as an empty word, which the app counts as left out, so the user is told nothing was
/// added instead of the choice doing nothing. `None` when there are no paths at all.
#[must_use]
pub fn invocation(mode: SaveMode, paths: &[String]) -> Option<Vec<String>> {
    if paths.is_empty() {
        return None;
    }
    let mut args = vec![mode.flag().to_owned()];
    args.extend(paths.iter().take(MAX_FILES_HANDED).map(|p| {
        if crate::handover::parse_save_path(p).is_ok() {
            p.clone()
        } else {
            String::new()
        }
    }));
    Some(args)
}

/// Why the entries cannot be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MenuError {
    /// The executable path is empty or holds a character a command line cannot (a `"` or NUL).
    #[error("the executable path cannot be put in a command line")]
    BadExe,
    /// A label is empty or has a NUL.
    #[error("a menu text is empty or has a NUL")]
    BadLabel,
}

/// One `REG_SZ` value to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    /// The key, under `HKCU`.
    pub subkey: String,
    /// The value's name; `None` is the key's default value.
    pub name: Option<&'static str>,
    /// Its text.
    pub data: String,
}

/// The verbs, with the mode each one asks for.
pub const VERBS: [(&str, SaveMode); 2] = [
    (SAVE_FILES_VERB, SaveMode::Files),
    (SAVE_PATH_VERB, SaveMode::Paths),
];

/// The command a verb runs: `"<exe>" --save-files "%1"`.
///
/// # Errors
///
/// [`MenuError::BadExe`].
pub fn command(exe: &str, mode: SaveMode) -> Result<String, MenuError> {
    if exe.is_empty() || exe.contains(['"', '\0']) {
        return Err(MenuError::BadExe);
    }
    Ok(format!("\"{exe}\" {} {FILE_ARGUMENT}", mode.flag()))
}

/// Every value the two verbs need, for the executable `exe`.
///
/// Each verb has its text (`MUIVerb`), the program's icon, the `Document` selection model and its
/// command. The text is written as a plain string, not a resource reference, so it follows
/// [`Labels`] and is rewritten when the language changes.
///
/// # Errors
///
/// See [`MenuError`].
pub fn values(exe: &str, labels: &Labels) -> Result<Vec<Value>, MenuError> {
    let bad = |t: &str| t.trim().is_empty() || t.contains('\0');
    if bad(&labels.save_files) || bad(&labels.save_path) {
        return Err(MenuError::BadLabel);
    }
    let mut out = Vec::new();
    for (verb, mode) in VERBS {
        let text = match mode {
            SaveMode::Files => &labels.save_files,
            SaveMode::Paths => &labels.save_path,
        };
        let key = format!(r"{SHELL_KEY}\{verb}");
        out.push(Value {
            subkey: key.clone(),
            name: Some("MUIVerb"),
            data: text.clone(),
        });
        out.push(Value {
            subkey: key.clone(),
            name: Some("Icon"),
            data: format!("\"{exe}\",0"),
        });
        out.push(Value {
            subkey: key.clone(),
            name: Some("MultiSelectModel"),
            data: "Document".to_owned(),
        });
        out.push(Value {
            subkey: format!(r"{key}\command"),
            name: None,
            data: command(exe, mode)?,
        });
    }
    Ok(out)
}

/// The keys to delete (with everything under them) to remove the entries.
#[must_use]
pub fn keys() -> Vec<String> {
    VERBS
        .iter()
        .map(|(verb, _)| format!(r"{SHELL_KEY}\{verb}"))
        .collect()
}

/// One change to the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Write a `REG_SZ` value, creating its key.
    Write(Value),
    /// Delete a key and everything under it.
    DeleteTree(String),
}

/// What to change in the registry so the entries are on (`want` is the executable and the words)
/// or off (`None`). `stored` returns the text of a value under `HKCU`.
///
/// On: only the values that are missing or differ, so a current install gets no edits and a
/// moved install or another language gets exactly what is stale. Off: a delete for each verb key
/// that holds any of the values Snipdeck writes, and nothing when none does, so the start-up check
/// of a switched-off setting reads the registry and writes nothing.
///
/// # Errors
///
/// See [`MenuError`] (only when `want` is given).
pub fn plan(
    want: Option<(&str, &Labels)>,
    stored: &dyn Fn(&str, Option<&str>) -> Option<String>,
) -> Result<Vec<Edit>, MenuError> {
    let Some((exe, labels)) = want else {
        return Ok(keys()
            .into_iter()
            .filter(|key| {
                let held = |sub: &str, name| stored(sub, name).is_some();
                held(key, Some("MUIVerb"))
                    || held(key, Some("Icon"))
                    || held(&format!(r"{key}\command"), None)
            })
            .map(Edit::DeleteTree)
            .collect());
    };
    Ok(values(exe, labels)?
        .into_iter()
        .filter(|v| !stored(&v.subkey, v.name).is_some_and(|s| s.eq_ignore_ascii_case(&v.data)))
        .map(Edit::Write)
        .collect())
}

/// Runs `f`; a panic in it becomes the error `on_panic` makes, so it never unwinds into the caller.
///
/// The Explorer handler DLL (`crates/snipdeck-shell`) runs inside `explorer.exe`, where a panic
/// that reached the COM boundary would end Explorer. Every entry point goes through here.
///
/// # Errors
///
/// What `f` returns, or `on_panic()` when `f` panicked.
pub fn contained<T, E>(
    on_panic: impl FnOnce() -> E,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(on_panic()))
}

/// How many objects the handler DLL has handed out and how many clients hold `LockServer`:
/// `DllCanUnloadNow` answers `S_OK` only when both are zero, so the surrogate process can end
/// instead of keeping the DLL for the whole session after the first right-click.
#[derive(Debug, Default)]
pub struct Live {
    objects: std::sync::atomic::AtomicUsize,
    locks: std::sync::atomic::AtomicUsize,
}

impl Live {
    /// No object and no lock.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            objects: std::sync::atomic::AtomicUsize::new(0),
            locks: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    /// An object (a class factory or a command) was made.
    pub fn object_made(&self) {
        self.objects
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }

    /// An object was dropped. Never below zero: a stray extra call cannot wrap around and keep the
    /// DLL loaded for good.
    pub fn object_gone(&self) {
        let _ = self.objects.try_update(
            std::sync::atomic::Ordering::AcqRel,
            std::sync::atomic::Ordering::Acquire,
            |n| n.checked_sub(1),
        );
    }

    /// `LockServer(lock)`: one more or one fewer client that wants the DLL kept.
    pub fn lock(&self, on: bool) {
        if on {
            self.locks.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        } else {
            let _ = self.locks.try_update(
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
                |n| n.checked_sub(1),
            );
        }
    }

    /// Whether nothing is alive or locked, so the DLL may be unloaded.
    #[must_use]
    pub fn can_unload(&self) -> bool {
        use std::sync::atomic::Ordering::Acquire;
        self.objects.load(Acquire) == 0 && self.locks.load(Acquire) == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\Ann\AppData\Local\Programs\Snipdeck\snipdeck.exe";

    fn labels() -> Labels {
        Labels {
            save_files: "Save contents to Snipdeck".into(),
            save_path: "Save path to Snipdeck".into(),
        }
    }

    #[test]
    fn a_verb_runs_the_program_with_its_flag_and_the_quoted_file() {
        assert_eq!(
            command(EXE, SaveMode::Files).unwrap(),
            format!("\"{EXE}\" --save-files \"%1\"")
        );
        assert_eq!(
            command(r"C:\Program Files\S\snipdeck.exe", SaveMode::Paths).unwrap(),
            r#""C:\Program Files\S\snipdeck.exe" --save-paths "%1""#
        );
    }

    #[test]
    fn a_bad_executable_or_text_is_refused() {
        for exe in ["", "C:\\a\"b.exe", "C:\\a\0b.exe"] {
            assert_eq!(command(exe, SaveMode::Files), Err(MenuError::BadExe));
            assert_eq!(values(exe, &labels()), Err(MenuError::BadExe));
        }
        for bad in ["", "  ", "a\0b"] {
            let mut l = labels();
            l.save_path = bad.to_owned();
            assert_eq!(values(EXE, &l), Err(MenuError::BadLabel), "{bad:?}");
        }
    }

    #[test]
    fn two_verbs_with_text_icon_selection_model_and_command() {
        let all = values(EXE, &labels()).unwrap();
        let of = |sub: &str, name: Option<&str>| {
            all.iter()
                .find(|v| v.subkey == sub && v.name == name)
                .map(|v| v.data.as_str())
        };
        let files = r"Software\Classes\*\shell\Snipdeck.SaveFile";
        let path = r"Software\Classes\*\shell\Snipdeck.SavePath";
        assert_eq!(
            of(files, Some("MUIVerb")),
            Some("Save contents to Snipdeck")
        );
        assert_eq!(of(path, Some("MUIVerb")), Some("Save path to Snipdeck"));
        for key in [files, path] {
            assert_eq!(of(key, Some("MultiSelectModel")), Some("Document"));
            assert_eq!(of(key, Some("Icon")), Some(&*format!("\"{EXE}\",0")));
        }
        assert_eq!(
            of(&format!(r"{files}\command"), None),
            Some(&*format!("\"{EXE}\" --save-files \"%1\""))
        );
        assert_eq!(
            of(&format!(r"{path}\command"), None),
            Some(&*format!("\"{EXE}\" --save-paths \"%1\""))
        );
        assert_eq!(all.len(), 8);
    }

    #[test]
    fn removal_names_exactly_the_two_verb_keys() {
        assert_eq!(
            keys(),
            [
                r"Software\Classes\*\shell\Snipdeck.SaveFile",
                r"Software\Classes\*\shell\Snipdeck.SavePath"
            ]
        );
        for value in values(EXE, &labels()).unwrap() {
            assert!(
                keys().iter().any(|k| value.subkey.starts_with(k.as_str())),
                "{} would be left behind by a removal",
                value.subkey
            );
        }
    }

    /// A registry holding `values(exe, labels)` (or nothing), as the `stored` reader of [`plan`].
    fn registry(held: &[Value]) -> impl Fn(&str, Option<&str>) -> Option<String> + use<'_> {
        move |sub, name| {
            held.iter()
                .find(|v| v.subkey == sub && v.name == name)
                .map(|v| v.data.clone())
        }
    }

    #[test]
    fn turning_on_writes_everything_to_an_empty_registry_and_nothing_to_a_current_one() {
        let all = values(EXE, &labels()).unwrap();
        let fresh = plan(Some((EXE, &labels())), &|_, _| None).unwrap();
        assert_eq!(
            fresh,
            all.iter().cloned().map(Edit::Write).collect::<Vec<_>>()
        );
        assert_eq!(fresh.len(), 8);
        assert_eq!(plan(Some((EXE, &labels())), &registry(&all)).unwrap(), []);
    }

    #[test]
    fn turning_on_rewrites_only_what_a_move_or_another_language_left_stale() {
        let held = values(EXE, &labels()).unwrap();
        // Another install folder: the icon and the command of both verbs.
        let moved = plan(
            Some((r"D:\Moved\snipdeck.exe", &labels())),
            &registry(&held),
        )
        .unwrap();
        assert_eq!(moved.len(), 4);
        for edit in &moved {
            let Edit::Write(v) = edit else {
                panic!("{edit:?}")
            };
            assert!(matches!(v.name, Some("Icon") | None), "{v:?}");
            assert!(v.data.contains(r"D:\Moved"));
        }
        // Another language: the one text.
        let mut german = labels();
        german.save_files = "Inhalt in Snipdeck speichern".into();
        let words = plan(Some((EXE, &german)), &registry(&held)).unwrap();
        assert_eq!(words.len(), 1);
        assert!(matches!(&words[0], Edit::Write(v)
            if v.name == Some("MUIVerb") && v.data == "Inhalt in Snipdeck speichern"));
        // Windows paths are not case-sensitive, so a different case is not stale.
        assert_eq!(
            plan(Some((&EXE.to_lowercase(), &labels())), &registry(&held)).unwrap(),
            []
        );
    }

    #[test]
    fn turning_off_deletes_the_verbs_that_are_there_and_nothing_when_none_is() {
        let held = values(EXE, &labels()).unwrap();
        assert_eq!(
            plan(None, &registry(&held)).unwrap(),
            keys().into_iter().map(Edit::DeleteTree).collect::<Vec<_>>()
        );
        assert_eq!(plan(None, &|_, _| None).unwrap(), []);
    }

    #[test]
    fn turning_off_deletes_a_half_written_verb_and_leaves_other_keys_alone() {
        // A write that stopped after the first value.
        let first = vec![Value {
            subkey: keys()[1].clone(),
            name: Some("MUIVerb"),
            data: "Save path to Snipdeck".into(),
        }];
        assert_eq!(
            plan(None, &registry(&first)).unwrap(),
            [Edit::DeleteTree(keys()[1].clone())]
        );
        // Someone else's verb under the same parent is never named.
        let other = |sub: &str, name: Option<&str>| {
            (sub.contains("OtherApp") && name == Some("MUIVerb")).then(|| "x".to_owned())
        };
        assert_eq!(plan(None, &other).unwrap(), []);
        // Turning off needs no executable or words, so a bad one cannot block it.
        assert!(plan(None, &registry(&first)).is_ok());
    }

    #[test]
    fn a_bad_executable_or_text_blocks_turning_on_only() {
        assert_eq!(
            plan(Some(("", &labels())), &|_, _| None),
            Err(MenuError::BadExe)
        );
        let mut blank = labels();
        blank.save_files = " ".into();
        assert_eq!(
            plan(Some((EXE, &blank)), &|_, _| None),
            Err(MenuError::BadLabel)
        );
    }

    #[test]
    fn a_panic_in_a_handler_becomes_its_error_and_never_unwinds() {
        assert_eq!(contained(|| "failed", || Ok::<_, &str>(7)), Ok(7));
        assert_eq!(contained(|| "failed", || Err::<u8, _>("no")), Err("no"));
        let mut calls = 0;
        let out = contained(
            || {
                calls += 1;
                "failed"
            },
            || -> Result<u8, &str> { panic!("a bug in the handler") },
        );
        assert_eq!(out, Err("failed"));
        assert_eq!(calls, 1);
    }

    #[test]
    fn the_handler_hands_over_the_flag_and_an_empty_word_for_each_refused_path() {
        let paths = vec![
            r"C:\a\one.txt".to_owned(),
            "relative.txt".to_owned(),
            "C:\\a\\bad\u{7}.txt".to_owned(),
            r"\\wsl.localhost\Ubuntu\a.txt".to_owned(),
            r"C:\a\two.txt".to_owned(),
        ];
        assert_eq!(
            invocation(SaveMode::Files, &paths),
            Some(vec![
                "--save-files".to_owned(),
                r"C:\a\one.txt".to_owned(),
                String::new(),
                String::new(),
                String::new(),
                r"C:\a\two.txt".to_owned()
            ])
        );
        assert_eq!(
            invocation(SaveMode::Paths, &paths).expect("some")[0],
            "--save-paths"
        );
        assert_eq!(
            invocation(SaveMode::Files, &paths[1..4]),
            Some(vec![
                "--save-files".to_owned(),
                String::new(),
                String::new(),
                String::new()
            ]),
            "all refused still starts the app, which says nothing was added"
        );
        assert_eq!(invocation(SaveMode::Files, &[]), None);
    }

    #[test]
    fn the_dll_unloads_only_when_no_object_and_no_lock_is_left() {
        let live = Live::new();
        assert!(live.can_unload(), "nothing made yet");
        live.object_made();
        live.object_made();
        assert!(!live.can_unload());
        live.object_gone();
        assert!(!live.can_unload());
        live.lock(true);
        live.object_gone();
        assert!(!live.can_unload(), "a lock holds it");
        live.lock(false);
        assert!(live.can_unload());
        // Stray extra releases never wrap around.
        live.object_gone();
        live.lock(false);
        assert!(live.can_unload());
        live.object_made();
        assert!(!live.can_unload());
    }

    #[test]
    fn a_big_selection_hands_over_one_more_than_is_saved() {
        let paths: Vec<String> = (0..500).map(|n| format!(r"C:\a\f{n}.txt")).collect();
        let args = invocation(SaveMode::Files, &paths).expect("some");
        assert_eq!(args.len(), 1 + MAX_FILES_HANDED);
        assert_eq!(MAX_FILES_HANDED, crate::handover::MAX_SAVE_FILES + 1);
    }
}
