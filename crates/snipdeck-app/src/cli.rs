//! The command line: a handful of flags, parsed by hand (no dependency for five flags).

use std::{ffi::OsString, path::PathBuf};

use snipdeck_platform::handover::{self, Request, SaveBatch, SaveMode};

/// What the command line asked for.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent command-line flags, not a state machine"
)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Args {
    /// Run on a seeded in-memory library instead of the user's data.
    pub demo: bool,
    /// Start with the Panel hidden (Start with Windows).
    pub hidden: bool,
    /// Use the dark theme whatever the settings say (dev).
    pub dark: bool,
    /// Where the data folder is, instead of the default.
    pub data_dir: Option<PathBuf>,
    /// Render the demo Panel to this PNG and exit.
    pub screenshot: Option<PathBuf>,
    /// Run the library's integrity check, print the result and exit.
    pub check_db: bool,
    /// Print the Troubleshoot report and exit.
    pub troubleshoot: bool,
    /// Ask the Snipdeck running in this Windows session to quit, then exit.
    pub quit: bool,
    /// What the shell asked for: a `.snipdeck` file to open or a `snipdeck:` address. Acted on by
    /// the running instance (handed over), or by this one when it is the first.
    pub request: Option<Request>,
    /// Write a backup of the library to this file and exit.
    pub backup: Option<PathBuf>,
    /// Print the version and exit.
    pub version: bool,
    /// Print the usage and exit.
    pub help: bool,
}

impl Args {
    /// Whether this launch starts with every window hidden: `--hidden`, or a save from Explorer's
    /// menu (a cold start for it shows the toast and nothing else, as when Snipdeck was already
    /// running).
    #[must_use]
    pub fn starts_hidden(&self) -> bool {
        self.hidden || matches!(self.request, Some(Request::Save(_)))
    }
}

/// A command line that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ArgError {
    /// A flag Snipdeck does not know.
    #[error("unknown option `{0}`")]
    Unknown(String),
    /// A flag that needs a value came last, or the next word is another option.
    #[error("`{0}` needs a value")]
    MissingValue(&'static str),
    /// A file or address that is not something Snipdeck opens (or a second one).
    #[error("`{0}` is not a .snipdeck file or a snipdeck:// address Snipdeck can open")]
    NotOpenable(String),
    /// A file or address given with other arguments (a flag could redirect where data goes).
    #[error("a .snipdeck file or snipdeck: address cannot be combined with other options")]
    NotAlone,
}

/// The text of `--help`.
pub const USAGE: &str = "\
Usage: snipdeck [options]

  --demo                 run on a seeded in-memory library (nothing is saved)
  --screenshot <file>    render the demo Panel to a PNG and exit (implies --demo)
  --dark                 use the dark theme for this run (the saved theme is not changed)
  --hidden               start with the Panel hidden
  --data-dir <folder>    keep the library in <folder>
  --check-db             check the library for damage and exit (exit code 0: healthy, 1: problems
                         found, 2: the check could not run)
  --troubleshoot         print the Troubleshoot report and exit (close Snipdeck first)
  --backup <file>        write a backup of the library to <file> and exit (sensitive items are
                         left out; close Snipdeck first or not, it only reads)
  --version              print the version and exit
  --save-files <file>... save each text file as a Text item and each PNG picture as an Image item
                         in the list the Panel shows (the Explorer right-click entry; the running
                         Snipdeck, or this one, does it). It must be the only option
  --save-paths <file>... save each file's full path as a Text item, the same way
  --quit                 ask the running Snipdeck to quit, as the tray's Quit does, and exit (0
                         whether or not one was running; Windows only)
  --help                 show this text

Snipdeck is a Windows program without a console. Its text appears in the console it was started
from, but the prompt does not wait for it, and %ERRORLEVEL% is not set. To wait and read the
exit code, start it like this:

  Command Prompt:  start /wait snipdeck.exe --check-db
                   echo %ERRORLEVEL%
  PowerShell:      Start-Process -Wait -NoNewWindow snipdeck.exe --check-db
                   $LASTEXITCODE is not set; use (Start-Process ... -PassThru -Wait).ExitCode
  To a file:       snipdeck.exe --check-db > result.txt   (works as it is)
";

/// The value of `flag`: the next word, which must not be another option (`--data-dir --hidden`
/// is a missing folder, not a folder named `--hidden`).
fn value(
    args: &mut impl Iterator<Item = OsString>,
    flag: &'static str,
) -> Result<PathBuf, ArgError> {
    match args.next() {
        Some(v) if !v.to_str().is_some_and(|t| t.starts_with("--")) => Ok(v.into()),
        _ => Err(ArgError::MissingValue(flag)),
    }
}

/// Parses the arguments after the program name.
///
/// # Errors
///
/// See [`ArgError`].
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Args, ArgError> {
    let mut parsed = Args::default();
    let args: Vec<OsString> = args.into_iter().collect();
    let words: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    handover::check_alone(&words).map_err(|_| ArgError::NotAlone)?;
    if let Some(mode) = words.first().and_then(|w| SaveMode::of_flag(w)) {
        parsed.request = Some(Request::Save(save_request(mode, &args[1..])?));
        return Ok(parsed);
    }
    let count = args.len();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str().unwrap_or_default() {
            "--demo" => parsed.demo = true,
            "--hidden" => parsed.hidden = true,
            "--dark" => parsed.dark = true,
            "--check-db" => parsed.check_db = true,
            "--troubleshoot" => parsed.troubleshoot = true,
            "--quit" => parsed.quit = true,
            "--help" | "-h" => parsed.help = true,
            "--version" | "-V" => parsed.version = true,
            "--data-dir" => parsed.data_dir = Some(value(&mut args, "--data-dir")?),
            "--backup" => parsed.backup = Some(value(&mut args, "--backup")?),
            "--screenshot" => {
                parsed.screenshot = Some(value(&mut args, "--screenshot")?);
                parsed.demo = true;
            }
            other if !other.starts_with('-') && !other.is_empty() => {
                parsed.request = Some(open_request(&arg, parsed.request.is_some())?);
            }
            _ => return Err(ArgError::Unknown(arg.to_string_lossy().into_owned())),
        }
    }
    // A file (or address) takes the whole line: no flag before or after it.
    if parsed.request.is_some() && count > 1 {
        return Err(ArgError::NotAlone);
    }
    Ok(parsed)
}

/// The files after `--save-files` or `--save-paths`. A relative path is made absolute here, against
/// this process's folder: the running instance has its own. A word that is no savable path (a
/// network share, a path over the cap, an empty or non-text word) is counted as left out, never an
/// error: the file was chosen in Explorer, so the answer is the running instance's toast, not a
/// usage message.
fn save_request(mode: SaveMode, files: &[OsString]) -> Result<SaveBatch, ArgError> {
    if files.is_empty() {
        return Err(ArgError::MissingValue(match mode {
            SaveMode::Files => "--save-files",
            SaveMode::Paths => "--save-paths",
        }));
    }
    let texts: Vec<String> = files
        .iter()
        .filter_map(|file| {
            // A network or WSL path (`\\server\share`, `\\wsl.localhost\...`) is refused on the raw
            // word, on every platform, before it is made absolute against this folder.
            let text = file
                .to_str()
                .filter(|t| !t.is_empty() && !t.starts_with(r"\\"))?;
            std::path::absolute(text).ok()?.to_str().map(str::to_owned)
        })
        .collect();
    let unreadable = files.len() - texts.len();
    let words: Vec<&str> = texts.iter().map(String::as_str).collect();
    let mut batch = SaveBatch::from_arguments(mode, &words).unwrap_or(SaveBatch {
        mode,
        paths: Vec::new(),
        left_out: 0,
    });
    batch.left_out += unreadable;
    Ok(batch)
}

/// The one file or address the shell passed. A relative path is made absolute here, against this
/// process's folder: the running instance has its own.
fn open_request(arg: &OsString, already_has_one: bool) -> Result<Request, ArgError> {
    let not_openable = || ArgError::NotOpenable(arg.to_string_lossy().into_owned());
    let text = arg.to_str().ok_or_else(not_openable)?;
    if already_has_one {
        return Err(not_openable());
    }
    let text = if handover::is_url_argument(text) {
        text.to_owned()
    } else {
        std::path::absolute(text)
            .ok()
            .and_then(|p| p.to_str().map(str::to_owned))
            .ok_or_else(not_openable)?
    };
    handover::classify_argument(&text).map_err(|_| not_openable())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(args: &[&str]) -> Result<Args, ArgError> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_is_the_normal_start() {
        assert_eq!(parse_all(&[]), Ok(Args::default()));
    }

    #[test]
    fn flags_and_values_are_read() {
        let args =
            parse_all(&["--demo", "--dark", "--hidden", "--data-dir", "C:\\Snip"]).expect("args");
        assert!(args.demo && args.dark && args.hidden);
        assert_eq!(args.data_dir, Some(PathBuf::from("C:\\Snip")));
    }

    #[cfg(unix)]
    #[test]
    fn a_data_dir_that_is_not_utf8_is_kept_not_a_panic() {
        use std::os::unix::ffi::OsStringExt;
        let folder = OsString::from_vec(vec![b'/', 0xff, b'x']);
        let args = parse(["--data-dir".into(), folder.clone()]).expect("args");
        assert_eq!(args.data_dir, Some(PathBuf::from(folder)));
    }

    #[test]
    fn the_check_flags_are_read() {
        let args = parse_all(&["--check-db", "--troubleshoot"]).expect("args");
        assert!(args.check_db && args.troubleshoot);
        assert!(!parse_all(&[]).expect("args").check_db);
    }

    #[test]
    fn a_snipdeck_file_or_address_becomes_a_request() {
        use snipdeck_platform::handover::UrlAction;
        let file = std::env::temp_dir().join("backup.snipdeck");
        let file = file.to_str().expect("utf-8 temp dir");
        let args = parse_all(&[file]).expect("args");
        assert_eq!(args.request, Some(Request::OpenFile(PathBuf::from(file))));
        let args = parse_all(&["snipdeck://settings"]).expect("args");
        assert_eq!(args.request, Some(Request::Url(UrlAction::Settings)));
        assert_eq!(parse_all(&[]).expect("args").request, None);
    }

    #[test]
    fn a_request_refuses_every_other_argument() {
        let file = std::env::temp_dir().join("a.snipdeck");
        let file = file.to_str().expect("utf-8 temp dir");
        let url = "snipdeck://open";
        for line in [
            vec![url, "--screenshot", "x.png"],
            vec![url, "--data-dir", "C:\\x"],
            vec![url, "--hidden"],
            vec![url, "--wat"],
            vec!["--hidden", url],
            vec!["--data-dir", "C:\\x", url],
            vec![file, "--screenshot", "x.png"],
            vec![file, "--data-dir", "C:\\x"],
            vec!["--hidden", file],
        ] {
            assert_eq!(parse_all(&line), Err(ArgError::NotAlone), "{line:?}");
        }
        assert!(parse_all(&[url]).is_ok());
        assert!(parse_all(&[file]).is_ok());
    }

    #[test]
    fn a_relative_file_is_made_absolute_here() {
        let args = parse_all(&["backup.snipdeck"]).expect("args");
        let Some(Request::OpenFile(path)) = args.request else {
            panic!("a file request");
        };
        assert!(path.is_absolute(), "{path:?}");
        assert!(path.ends_with("backup.snipdeck"));
    }

    #[test]
    fn anything_else_is_refused_by_name() {
        for bad in [
            "notes.txt",
            "snipdeck://evil",
            "snipdeck://open?x=1",
            "x.exe",
        ] {
            assert_eq!(
                parse_all(&[bad]),
                Err(ArgError::NotOpenable(bad.to_owned())),
                "{bad}"
            );
        }
        // Only one thing to open per launch.
        let file = std::env::temp_dir().join("a.snipdeck");
        let file = file.to_str().expect("utf-8 temp dir");
        assert!(parse_all(&[file, file]).is_err());
        assert!(parse_all(&["snipdeck://open", file]).is_err());
    }

    #[test]
    fn the_help_says_how_to_wait_for_the_output_and_the_exit_code() {
        assert!(USAGE.contains("start /wait snipdeck.exe --check-db"));
        assert!(USAGE.contains("Start-Process -Wait"));
    }

    #[test]
    fn the_help_names_the_check_db_exit_codes_as_codes_not_counts() {
        // "1 problems" read as a count; each code is now named as a code.
        let help = USAGE.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(!help.contains("1 problems"));
        for code in [
            "0: healthy",
            "1: problems found",
            "2: the check could not run",
        ] {
            assert!(help.contains(code), "{code}");
        }
    }

    #[test]
    fn quit_is_a_flag_on_its_own() {
        assert!(parse_all(&["--quit"]).expect("args").quit);
        assert!(!parse_all(&[]).expect("args").quit);
        assert!(USAGE.contains("--quit"));
    }

    #[test]
    fn a_value_that_is_another_option_is_a_missing_value() {
        for flag in ["--data-dir", "--backup", "--screenshot"] {
            assert_eq!(
                parse_all(&[flag, "--hidden"]),
                Err(ArgError::MissingValue(flag)),
                "{flag}"
            );
            assert_eq!(parse_all(&[flag]), Err(ArgError::MissingValue(flag)));
        }
    }

    #[test]
    fn version_and_backup_are_read_and_the_usage_names_the_installed_program() {
        let args = parse_all(&["--version", "--backup", "out.snipdeck"]).expect("args");
        assert!(args.version);
        assert_eq!(args.backup, Some(PathBuf::from("out.snipdeck")));
        assert!(USAGE.contains("Usage: snipdeck [options]"));
        assert!(USAGE.contains("--version") && USAGE.contains("--backup"));
    }

    #[test]
    fn a_screenshot_implies_the_demo() {
        let args = parse_all(&["--screenshot", "out.png"]).expect("args");
        assert!(args.demo);
        assert_eq!(args.screenshot, Some(PathBuf::from("out.png")));
    }

    #[test]
    fn mistakes_are_named() {
        assert_eq!(
            parse_all(&["--wat"]),
            Err(ArgError::Unknown("--wat".into()))
        );
        assert_eq!(
            parse_all(&["--data-dir"]),
            Err(ArgError::MissingValue("--data-dir"))
        );
        assert_eq!(
            parse_all(&["--screenshot"]),
            Err(ArgError::MissingValue("--screenshot"))
        );
        assert!(parse_all(&["-h"]).expect("args").help);
    }

    /// A full path on this system: Windows gives one without a drive the current drive's letter.
    fn full(rest: &str) -> String {
        format!("{}{rest}", if cfg!(windows) { "C:/" } else { "/" })
    }

    #[test]
    fn save_flags_take_the_files_after_them() {
        let (one, two) = (full("a/one.txt"), full("a/two.png"));
        let args = parse_all(&["--save-files", &one, &two]).expect("args");
        let Some(Request::Save(batch)) = args.request else {
            panic!("a save request");
        };
        assert_eq!(batch.mode, SaveMode::Files);
        assert_eq!(batch.paths, [PathBuf::from(&one), PathBuf::from(&two)]);
        assert_eq!(batch.left_out, 0);
        let args = parse_all(&["--save-paths", &one]).expect("args");
        assert!(matches!(
            args.request,
            Some(Request::Save(SaveBatch {
                mode: SaveMode::Paths,
                ..
            }))
        ));
        assert!(!args.hidden && !args.demo, "nothing else is switched on");
    }

    #[test]
    fn a_save_from_explorer_starts_hidden_and_other_requests_do_not() {
        assert!(
            parse_all(&["--save-files", "/a/x.txt"])
                .expect("args")
                .starts_hidden()
        );
        assert!(
            parse_all(&["--save-paths", r"\\srv\s\a.txt"])
                .expect("args")
                .starts_hidden(),
            "also a refused one: it only toasts"
        );
        assert!(parse_all(&["--hidden"]).expect("args").starts_hidden());
        assert!(!parse_all(&[]).expect("args").starts_hidden());
        assert!(!parse_all(&["/a/x.snipdeck"]).expect("args").starts_hidden());
    }

    #[test]
    fn a_relative_save_path_is_made_absolute_here() {
        let args = parse_all(&["--save-files", "note.txt"]).expect("args");
        let Some(Request::Save(batch)) = args.request else {
            panic!("a save request");
        };
        assert!(batch.paths[0].is_absolute());
        assert!(batch.paths[0].ends_with("note.txt"));
    }

    #[test]
    fn a_save_cannot_be_combined_with_other_options() {
        for line in [
            vec!["--save-files", "/a/x.txt", "--data-dir", "/b"],
            vec!["--save-paths", "--hidden", "/a/x.txt"],
            vec!["--hidden", "--save-files", "/a/x.txt"],
            vec!["--save-files", "/a/x.txt", "--screenshot", "x.png"],
            vec!["--save-files", "/a/x.txt", "--save-paths", "/a/y.txt"],
            vec!["--save-files", "snipdeck://open"],
            vec!["/a/x.snipdeck", "--save-files", "/a/x.txt"],
        ] {
            assert_eq!(parse_all(&line), Err(ArgError::NotAlone), "{line:?}");
        }
    }

    #[test]
    fn a_save_without_files_is_an_error() {
        assert_eq!(
            parse_all(&["--save-files"]),
            Err(ArgError::MissingValue("--save-files"))
        );
        assert_eq!(
            parse_all(&["--save-paths"]),
            Err(ArgError::MissingValue("--save-paths"))
        );
    }

    #[test]
    fn a_save_of_files_that_are_refused_is_a_request_with_its_count_never_an_error() {
        // A share, a WSL path, a path over the cap, an empty word, a control character: the user
        // picked these in Explorer, so the running instance says "not added", not a usage box.
        let long = format!("C:\\{}", "a".repeat(2000));
        let (good, bad) = (full("a/x.txt"), full("a/bad\u{7}.txt"));
        for mode in ["--save-files", "--save-paths"] {
            let args = parse_all(&[
                mode,
                good.as_str(),
                r"\\srv\share\a.txt",
                r"\\wsl.localhost\Ubuntu\a.txt",
                long.as_str(),
                "",
                bad.as_str(),
            ])
            .expect("a request");
            let Some(Request::Save(batch)) = args.request else {
                panic!("a save request");
            };
            assert_eq!(batch.paths, [PathBuf::from(&good)], "{mode}");
            assert_eq!(batch.left_out, 5, "{mode}");
            let args = parse_all(&[mode, r"\\srv\share\a.txt"]).expect("a request");
            let Some(Request::Save(batch)) = args.request else {
                panic!("a save request");
            };
            assert_eq!(batch.paths.len(), 0);
            assert_eq!(batch.left_out, 1);
        }
    }

    #[test]
    fn the_usage_names_the_save_flags() {
        assert!(USAGE.contains("--save-files") && USAGE.contains("--save-paths"));
    }
}
