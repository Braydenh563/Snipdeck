//! The crash log: a panic hook that writes `logs/crash-<yyyy-mm-dd-hhmmss>.txt` (UTC) in the data
//! folder, and the check at the next start that tells the user.
//!
//! A report holds the panic message only when it is a string literal (a `String` payload is
//! formatted at run time and can quote library text, so only its length is written), where it
//! happened, the thread, a backtrace, the app version and the operating system. It never holds
//! library content: the hook reads nothing from the store. File names carry UTC, so they sort by
//! real time across daylight-saving changes and travel; the header line has local time. Only the newest [`MAX_FILES`] reports are kept.
//!
//! The hook is installed first thing in `main` with [`install`]; the data folder is not known
//! then, so [`set_data_dir`] gives it later (a panic before that writes nothing). Everything that
//! decides something (the file name, the pruning, whether a report is new) is a plain function
//! of a folder and a time, so tests run without a real panic or the real clock.

use std::{
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use jiff::{Timestamp, Zoned, tz::TimeZone};

/// The folder inside the data folder that holds the reports.
pub const LOG_DIR: &str = "logs";
/// How many reports are kept; the oldest go first.
pub const MAX_FILES: usize = 10;
/// The longest panic message written, in characters.
const MAX_MESSAGE: usize = 300;

const PREFIX: &str = "crash-";
const EXTENSION: &str = ".txt";

/// Where the hook writes, once known.
static DATA_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// What a report says about one panic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The panic message when it was a string literal, cut to a few hundred characters; else a
    /// note with the payload's length.
    pub message: String,
    /// `file:line:column` of the panic, if known.
    pub location: Option<String>,
    /// The panicking thread's name, if it has one.
    pub thread: Option<String>,
    /// The backtrace as text.
    pub backtrace: String,
}

impl Report {
    /// The line printed to stderr: thread, place and the scrubbed message, never the raw payload.
    #[must_use]
    pub fn stderr_line(&self) -> String {
        format!(
            "thread '{}' panicked at {}:\n{}",
            self.thread.as_deref().unwrap_or("<unnamed>"),
            self.location.as_deref().unwrap_or("<unknown>"),
            self.message
        )
    }

    /// The text of the file.
    #[must_use]
    pub fn render(&self, now: &Zoned) -> String {
        let mut text = String::new();
        let _ = writeln!(text, "Snipdeck crash report");
        let _ = writeln!(text, "time: {}", now.strftime("%Y-%m-%d %H:%M:%S %:z"));
        let _ = writeln!(text, "version: {}", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(
            text,
            "os: {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        let _ = writeln!(text, "thread: {}", self.thread.as_deref().unwrap_or("?"));
        let _ = writeln!(
            text,
            "location: {}",
            self.location.as_deref().unwrap_or("unknown")
        );
        let _ = writeln!(text, "message: {}", self.message);
        // Addresses in the backtrace are absolute (ASLR moves the exe). This one is a known
        // function: subtract its address in the symbols (the release's PDB) to get the offset.
        let _ = writeln!(text, "anchor: crash::install is at {:#x}", anchor());
        let _ = writeln!(text, "\nbacktrace:\n{}", self.backtrace);
        text
    }
}

/// The address of [`install`]: a known function, so a backtrace address or a native fault's address minus this
/// one is an offset in the release's PDB (ASLR moves the exe).
#[must_use]
pub fn anchor() -> usize {
    install as fn(fn() -> Timestamp) as usize
}

/// The reports folder of data folder `data_dir`.
#[must_use]
pub fn logs_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(LOG_DIR)
}

/// The file name for a report made at `now`: `crash-2026-10-18-093045.txt`, in UTC so that names
/// sort by real time whatever the local clock does. The header line has the local time.
#[must_use]
pub fn file_name(now: &Zoned) -> String {
    let utc = now.with_time_zone(TimeZone::UTC);
    format!("{PREFIX}{}{EXTENSION}", utc.strftime("%Y-%m-%d-%H%M%S"))
}

/// Whether `name` is exactly a report's file name.
#[must_use]
pub fn is_report_name(name: &str) -> bool {
    let Some(stamp) = name
        .strip_prefix(PREFIX)
        .and_then(|rest| rest.strip_suffix(EXTENSION))
    else {
        return false;
    };
    // yyyy-mm-dd-hhmmss
    stamp.len() == 17
        && stamp.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 | 10 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

/// The report file names in `data_dir`'s log folder, oldest first. A missing folder is empty.
#[must_use]
pub fn report_names(data_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(logs_dir(data_dir)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| is_report_name(name))
        .collect();
    names.sort();
    names
}

/// Writes `report` for a panic at `now` and keeps only the newest [`MAX_FILES`] reports. Two
/// panics in the same second go into one file. Returns the file.
///
/// # Errors
///
/// The folder or file cannot be written. Pruning problems are ignored.
pub fn write_report(data_dir: &Path, now: &Zoned, report: &Report) -> io::Result<PathBuf> {
    let dir = logs_dir(data_dir);
    fs::create_dir_all(&dir)?;
    let path = dir.join(file_name(now));
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    io::Write::write_all(&mut file, report.render(now).as_bytes())?;
    file.sync_all()?;
    prune(data_dir);
    Ok(path)
}

/// Deletes all but the newest [`MAX_FILES`] reports.
fn prune(data_dir: &Path) {
    let names = report_names(data_dir);
    let excess = names.len().saturating_sub(MAX_FILES);
    for name in names.into_iter().take(excess) {
        let _ = fs::remove_file(logs_dir(data_dir).join(name));
    }
}

/// The newest report's file name, if any.
#[must_use]
pub fn newest(data_dir: &Path) -> Option<String> {
    report_names(data_dir).pop()
}

/// The newest report's file name when it is newer than `acknowledged` (the last one the user was
/// told about), else `None`.
#[must_use]
pub fn unacknowledged(data_dir: &Path, acknowledged: Option<&str>) -> Option<String> {
    newest(data_dir).filter(|name| acknowledged.is_none_or(|seen| name.as_str() > seen))
}

/// Panics that happened before the data folder was known, written when it is.
static EARLY: Mutex<Vec<(Timestamp, Report)>> = Mutex::new(Vec::new());

/// Tells the hook where to write, and writes the panics that came before. Call it once the data
/// folder is known.
pub fn set_data_dir(data_dir: &Path) {
    if let Ok(mut slot) = DATA_DIR.lock() {
        *slot = Some(data_dir.to_path_buf());
    }
    // A native crash writes its report from the operating system's filter, which cannot make the folder or
    // prune: both happen here, and the filter is told the folder as a wide path it can use without the heap.
    if fs::create_dir_all(logs_dir(data_dir)).is_ok() {
        prune(data_dir);
        #[cfg(windows)]
        snipdeck_platform::windows::exception::set_logs_dir(&logs_dir(data_dir));
    }
    let early = EARLY.lock().map(|mut v| std::mem::take(&mut *v));
    for (at, report) in early.unwrap_or_default() {
        let _ = write_report(data_dir, &at.to_zoned(TimeZone::system()), &report);
    }
}

/// Writes `report` into `dir` when the data folder is known, else keeps it for
/// [`set_data_dir`]. Never blocks: a hook must not hang on a lock.
fn record(dir: Option<&Path>, at: Timestamp, report: Report) {
    if let Some(dir) = dir {
        let _ = write_report(dir, &at.to_zoned(TimeZone::system()), &report);
    } else if let Ok(mut early) = EARLY.try_lock() {
        early.push((at, report));
    }
}

/// The folder set by [`set_data_dir`].
fn data_dir() -> Option<PathBuf> {
    // `try_lock`: a panic inside `set_data_dir` itself must not hang the hook.
    DATA_DIR.try_lock().ok()?.clone()
}

/// Installs the panic hook: it writes a report with the time `now` returns (a function, so a test
/// can pass a fixed one), then calls the hook that was set before.
pub fn install(now: fn() -> Timestamp) {
    // The default hook prints the whole payload, which for a built message can quote library
    // text. It is replaced, not called: stderr gets the same scrubbed message as the file.
    drop(std::panic::take_hook());
    std::panic::set_hook(Box::new(move |info| {
        let report = report_of(info);
        #[allow(clippy::print_stderr, reason = "the panic hook's only way to speak")]
        {
            eprintln!("{}", Report::stderr_line(&report));
        }
        record(data_dir().as_deref(), now(), report);
    }));
}

/// Messages the standard library builds at run time that hold no user text: the part before the
/// first `: ` of a failed `unwrap`, or a bounds failure (which has only numbers after it).
const SAFE_PREFIXES: [&str; 6] = [
    "called `Result::unwrap()` on an `Err` value",
    "called `Result::expect_err()` on an `Ok` value",
    "index out of bounds",
    "range end index",
    "range start index",
    "slice index starts at",
];

/// The part of a run-time panic message that is known to carry no text of the user's.
fn safe_part(text: &str) -> Option<&str> {
    let head = text.split(": ").next().unwrap_or(text);
    SAFE_PREFIXES
        .iter()
        .any(|p| head.starts_with(p))
        .then_some(head)
}

/// The message to write for a panic payload. A `&'static str` is a literal in the source and
/// safe. A `String` is built at run time (a slice panic quotes the text it sliced, an `unwrap`
/// prints the error's `Debug`), so only the standard library's own wording ([`SAFE_PREFIXES`])
/// and the size are written.
fn message_of(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&'static str>() {
        text.chars().take(MAX_MESSAGE).collect()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        match safe_part(text) {
            Some(head) => format!("{head} (rest omitted, {} bytes)", text.len()),
            None => format!("(message omitted, {} bytes)", text.len()),
        }
    } else {
        "(no message)".to_owned()
    }
}

/// The report for one panic.
fn report_of(info: &std::panic::PanicHookInfo<'_>) -> Report {
    Report {
        message: message_of(info.payload()),
        location: info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column())),
        thread: std::thread::current().name().map(str::to_owned),
        backtrace: format!("{:#}", std::backtrace::Backtrace::force_capture()),
    }
}

/// Opens the reports folder in the file manager (what "Open the log?" does).
///
/// # Errors
///
/// The data folder is not known yet, or the file manager cannot be started.
pub fn open_log_folder() -> io::Result<()> {
    let dir = data_dir().ok_or_else(|| io::Error::other("the data folder is not known"))?;
    let dir = logs_dir(&dir);
    fs::create_dir_all(&dir)?;
    crate::help_binding::launch(dir.as_os_str()).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{Clock, FixedClock};

    fn start() -> Timestamp {
        "2026-10-18T09:30:45Z".parse().expect("timestamp")
    }

    fn zoned(at: Timestamp) -> Zoned {
        at.to_zoned(TimeZone::UTC)
    }

    fn report(message: &str) -> Report {
        Report {
            message: message.to_owned(),
            location: Some("src/x.rs:1:2".to_owned()),
            thread: Some("main".to_owned()),
            backtrace: "frame".to_owned(),
        }
    }

    #[test]
    fn a_native_crash_file_is_named_like_a_panic_report() {
        use snipdeck_platform::native_crash::{FixedText, Utc, write_file_name};
        let at = Utc {
            year: 2026,
            month: 10,
            day: 18,
            hour: 9,
            minute: 30,
            second: 45,
        };
        let mut name = FixedText::<48>::new();
        write_file_name(&mut name, &at).expect("fits");
        assert!(is_report_name(name.as_str()), "{}", name.as_str());
        assert_eq!(
            name.as_str(),
            file_name(&zoned(start())),
            "the same name as a panic at that second"
        );
    }

    #[test]
    fn the_anchor_is_the_install_function() {
        assert_eq!(anchor(), install as fn(fn() -> Timestamp) as usize);
        assert!(
            report("x")
                .render(&zoned(start()))
                .contains(&format!("{:#x}", anchor()))
        );
    }

    #[test]
    fn setting_the_data_dir_makes_the_logs_folder_and_prunes_old_reports() {
        let dir = tempfile::tempdir().expect("tempdir");
        let logs = logs_dir(dir.path());
        fs::create_dir_all(&logs).expect("logs");
        for day in 1..=12 {
            fs::write(logs.join(format!("crash-2026-10-{day:02}-000000.txt")), "x")
                .expect("report");
        }
        set_data_dir(dir.path());
        assert_eq!(report_names(dir.path()).len(), MAX_FILES);
        assert_eq!(
            report_names(dir.path()).first().map(String::as_str),
            Some("crash-2026-10-03-000000.txt")
        );
    }

    #[test]
    fn an_unwrap_or_bounds_panic_keeps_the_standard_wording_and_drops_the_rest() {
        let unwrap = String::from(
            "called `Result::unwrap()` on an `Err` value: Os { path: \"C:\\\\Users\\\\me\" }",
        );
        let said = message_of(&unwrap);
        assert!(said.starts_with("called `Result::unwrap()` on an `Err` value (rest omitted"));
        assert!(!said.contains("Users"), "{said}");
        let index = String::from("index out of bounds: the len is 3 but the index is 5");
        assert!(message_of(&index).starts_with("index out of bounds (rest omitted"));
        // A message the app built, or a slice panic that quotes text, stays out.
        let quoted =
            String::from("byte index 1 is not a char boundary; it is inside 'x' of `secret`");
        assert_eq!(
            message_of(&quoted),
            format!("(message omitted, {} bytes)", quoted.len())
        );
        let own = String::from("failed to open My Passwords: denied");
        assert!(message_of(&own).starts_with("(message omitted"));
    }

    #[test]
    fn a_panic_before_the_data_folder_is_known_is_written_when_it_is() {
        let dir = tempfile::tempdir().unwrap();
        record(None, start(), report("early"));
        assert_eq!(report_names(dir.path()), Vec::<String>::new());
        set_data_dir(dir.path());
        let names = report_names(dir.path());
        assert_eq!(names.len(), 1, "{names:?}");
        let text = fs::read_to_string(logs_dir(dir.path()).join(&names[0])).unwrap();
        assert!(text.contains("message: early"));
        assert!(text.contains("anchor: crash::install is at 0x"));
        // Once the folder is known a report goes straight to it.
        record(
            Some(dir.path()),
            "2026-10-18T09:31:00Z".parse().unwrap(),
            report("later"),
        );
        assert_eq!(report_names(dir.path()).len(), 2);
        *DATA_DIR.lock().unwrap() = None;
    }

    #[test]
    fn the_stderr_line_carries_the_scrubbed_message_only() {
        let report = Report {
            message: message_of(&String::from("secret library text")),
            location: Some("a.rs:1:2".to_owned()),
            thread: Some("worker".to_owned()),
            backtrace: String::new(),
        };
        let line = report.stderr_line();
        assert_eq!(
            line,
            "thread 'worker' panicked at a.rs:1:2:\n(message omitted, 19 bytes)"
        );
        assert!(!line.contains("secret"));
    }

    #[test]
    fn the_file_name_is_the_time_and_sorts_by_it() {
        let clock = FixedClock::new(start());
        let a = file_name(&zoned(clock.now()));
        assert_eq!(a, "crash-2026-10-18-093045.txt");
        clock.set("2026-10-18T09:30:46Z".parse().unwrap());
        assert!(file_name(&zoned(clock.now())) > a);
        clock.set("2027-01-02T00:00:00Z".parse().unwrap());
        assert!(file_name(&zoned(clock.now())) > a);
    }

    #[test]
    fn the_file_name_uses_utc_whatever_the_local_zone() {
        let at = start();
        let plus_two = at.to_zoned(TimeZone::fixed(jiff::tz::offset(2)));
        assert_eq!(file_name(&plus_two), "crash-2026-10-18-093045.txt");
        assert_eq!(file_name(&plus_two), file_name(&zoned(at)));
    }

    #[test]
    fn a_later_crash_stays_newest_when_the_local_clock_goes_back() {
        // Local time falls back an hour between two crashes (DST end): the later crash has the
        // earlier local wall time but the later real time.
        let dir = tempfile::tempdir().unwrap();
        let first: Timestamp = "2026-10-25T00:30:00Z".parse().unwrap(); // 02:30 local (+02:00)
        let second: Timestamp = "2026-10-25T01:10:00Z".parse().unwrap(); // 02:10 local (+01:00)
        let before = first.to_zoned(TimeZone::fixed(jiff::tz::offset(2)));
        let after = second.to_zoned(TimeZone::fixed(jiff::tz::offset(1)));
        write_report(dir.path(), &before, &report("a")).unwrap();
        let seen = newest(dir.path()).unwrap();
        write_report(dir.path(), &after, &report("b")).unwrap();
        let latest = newest(dir.path()).unwrap();
        assert!(latest > seen, "{latest} vs {seen}");
        assert_eq!(unacknowledged(dir.path(), Some(&seen)), Some(latest));
    }

    #[test]
    fn a_runtime_built_panic_message_is_not_written() {
        let literal: Box<dyn std::any::Any + Send> = Box::new("plain words");
        assert_eq!(message_of(&*literal), "plain words");
        let built: Box<dyn std::any::Any + Send> = Box::new(String::from("quotes `héllo`"));
        let text = message_of(&*built);
        assert_eq!(text, "(message omitted, 15 bytes)");
        assert!(!text.contains("llo"));
        let other: Box<dyn std::any::Any + Send> = Box::new(7_u8);
        assert_eq!(message_of(&*other), "(no message)");
    }

    #[test]
    fn only_exact_report_names_count() {
        assert!(is_report_name("crash-2026-10-18-093045.txt"));
        for bad in [
            "crash-2026-10-18-093045.txt.bak",
            "crash-2026-10-18-09304.txt",
            "crash-2026-10-18-0930455.txt",
            "crash-2026_10-18-093045.txt",
            "crash-abcd-10-18-093045.txt",
            "crash.txt",
            "notes.txt",
        ] {
            assert!(!is_report_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_report_names_the_panic_and_the_build_but_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_report(dir.path(), &zoned(start()), &report("boom")).unwrap();
        assert_eq!(path.parent().unwrap(), dir.path().join("logs"));
        let text = fs::read_to_string(path).unwrap();
        assert!(text.contains("message: boom"), "{text}");
        assert!(text.contains("location: src/x.rs:1:2"));
        assert!(text.contains("thread: main"));
        assert!(text.contains(&format!("version: {}", env!("CARGO_PKG_VERSION"))));
        assert!(text.contains("os: "));
        assert!(text.contains("backtrace:\nframe"));
        assert!(text.contains("time: 2026-10-18 09:30:45 +00:00"));
    }

    #[test]
    fn two_panics_in_one_second_share_a_file() {
        let dir = tempfile::tempdir().unwrap();
        write_report(dir.path(), &zoned(start()), &report("one")).unwrap();
        write_report(dir.path(), &zoned(start()), &report("two")).unwrap();
        let names = report_names(dir.path());
        assert_eq!(names.len(), 1);
        let text = fs::read_to_string(logs_dir(dir.path()).join(&names[0])).unwrap();
        assert!(text.contains("message: one") && text.contains("message: two"));
    }

    #[test]
    fn the_newest_ten_reports_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let clock = FixedClock::new(start());
        for i in 0..13 {
            write_report(dir.path(), &zoned(clock.now()), &report(&format!("n{i}"))).unwrap();
            clock.set(clock.now() + std::time::Duration::from_mins(1));
        }
        let names = report_names(dir.path());
        assert_eq!(names.len(), MAX_FILES);
        // The first three (09:30, 09:31, 09:32) went; 09:33 is the oldest left.
        assert_eq!(names[0], "crash-2026-10-18-093345.txt");
        assert_eq!(names[9], "crash-2026-10-18-094245.txt");
    }

    #[test]
    fn files_that_are_not_reports_are_left_alone_by_the_pruning() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(logs_dir(dir.path())).unwrap();
        fs::write(logs_dir(dir.path()).join("notes.txt"), "mine").unwrap();
        let clock = FixedClock::new(start());
        for _ in 0..12 {
            write_report(dir.path(), &zoned(clock.now()), &report("x")).unwrap();
            clock.set(clock.now() + std::time::Duration::from_secs(1));
        }
        assert_eq!(report_names(dir.path()).len(), MAX_FILES);
        assert!(logs_dir(dir.path()).join("notes.txt").exists());
    }

    #[test]
    fn a_report_is_new_only_when_newer_than_the_acknowledged_one() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            unacknowledged(dir.path(), None),
            None,
            "no folder, no crash"
        );

        let clock = FixedClock::new(start());
        write_report(dir.path(), &zoned(clock.now()), &report("a")).unwrap();
        let first = "crash-2026-10-18-093045.txt";
        assert_eq!(unacknowledged(dir.path(), None).as_deref(), Some(first));
        assert_eq!(unacknowledged(dir.path(), Some(first)), None);

        clock.set(clock.now() + std::time::Duration::from_secs(5));
        write_report(dir.path(), &zoned(clock.now()), &report("b")).unwrap();
        assert_eq!(
            unacknowledged(dir.path(), Some(first)).as_deref(),
            Some("crash-2026-10-18-093050.txt")
        );
        assert_eq!(
            unacknowledged(dir.path(), Some("crash-2026-10-18-093050.txt")),
            None
        );
    }
}
