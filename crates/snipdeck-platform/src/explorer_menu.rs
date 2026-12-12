//! The Explorer right-click entries of an unpackaged Snipdeck ("Save to Snipdeck" and "Save path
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

/// The key under `HKCU\Software\Classes\*\shell` of "Save to Snipdeck".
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
    /// "Save to Snipdeck".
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
/// The words of "Save to Snipdeck" in the language Snipdeck shows.
pub const STATE_SAVE_FILES: &str = "ExplorerMenuSaveFiles";
/// The words of "Save path to Snipdeck".
pub const STATE_SAVE_PATH: &str = "ExplorerMenuSavePath";

/// How many files one menu choice hands over: one more than the running instance saves, so it can
/// say that some were left out.
pub const MAX_FILES_HANDED: usize = crate::handover::MAX_SAVE_FILES + 1;

/// The arguments for `snipdeck.exe` that hand over the files an Explorer handler was given: the
/// mode's flag and the first [`MAX_FILES_HANDED`] paths the running instance would accept.
/// `None` when none would be.
#[must_use]
pub fn invocation(mode: SaveMode, paths: &[String]) -> Option<Vec<String>> {
    let kept: Vec<&String> = paths
        .iter()
        .filter(|p| crate::handover::parse_save_path(p).is_ok())
        .take(MAX_FILES_HANDED)
        .collect();
    if kept.is_empty() {
        return None;
    }
    let mut args = vec![mode.flag().to_owned()];
    args.extend(kept.into_iter().cloned());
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

/// Whether the registry already holds exactly what [`values`] writes (`stored` returns the text
/// of a key's value). Used at start-up to rewrite entries a moved install or another language left
/// stale, and to leave a removed entry removed.
#[must_use]
pub fn is_current(
    exe: &str,
    labels: &Labels,
    stored: &dyn Fn(&str, Option<&str>) -> Option<String>,
) -> bool {
    values(exe, labels).is_ok_and(|all| {
        all.iter()
            .all(|v| stored(&v.subkey, v.name).is_some_and(|s| s.eq_ignore_ascii_case(&v.data)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\Ann\AppData\Local\Programs\Snipdeck\snipdeck.exe";

    fn labels() -> Labels {
        Labels {
            save_files: "Save to Snipdeck".into(),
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
        assert_eq!(of(files, Some("MUIVerb")), Some("Save to Snipdeck"));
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

    #[test]
    fn entries_are_current_only_when_every_value_matches() {
        let all = values(EXE, &labels()).unwrap();
        let store = |sub: &str, name: Option<&str>| {
            all.iter()
                .find(|v| v.subkey == sub && v.name == name)
                .map(|v| v.data.clone())
        };
        assert!(is_current(EXE, &labels(), &store));
        // Another install folder, another language and a missing entry are all stale.
        assert!(!is_current(r"D:\Moved\snipdeck.exe", &labels(), &store));
        let mut german = labels();
        german.save_files = "In Snipdeck speichern".into();
        assert!(!is_current(EXE, &german, &store));
        assert!(!is_current(EXE, &labels(), &|_, _| None));
    }

    #[test]
    fn the_handler_hands_over_the_flag_and_the_usable_paths_only() {
        let paths = vec![
            r"C:\a\one.txt".to_owned(),
            "relative.txt".to_owned(),
            "C:\\a\\bad\u{7}.txt".to_owned(),
            r"C:\a\two.txt".to_owned(),
        ];
        assert_eq!(
            invocation(SaveMode::Files, &paths),
            Some(vec![
                "--save-files".to_owned(),
                r"C:\a\one.txt".to_owned(),
                r"C:\a\two.txt".to_owned()
            ])
        );
        assert_eq!(
            invocation(SaveMode::Paths, &paths).expect("some")[0],
            "--save-paths"
        );
        assert_eq!(invocation(SaveMode::Files, &paths[1..3]), None);
        assert_eq!(invocation(SaveMode::Files, &[]), None);
    }

    #[test]
    fn a_big_selection_hands_over_one_more_than_is_saved() {
        let paths: Vec<String> = (0..500).map(|n| format!(r"C:\a\f{n}.txt")).collect();
        let args = invocation(SaveMode::Files, &paths).expect("some");
        assert_eq!(args.len(), 1 + MAX_FILES_HANDED);
        assert_eq!(MAX_FILES_HANDED, crate::handover::MAX_SAVE_FILES + 1);
    }
}
