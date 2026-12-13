//! The diagnostic log never carries what items contain (audit 5 bindings 3): no log line may
//! interpolate the text of a search, a title or an item's text.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_log_line_interpolates_search_or_item_text() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty(), "the source folder was not found");
    let banned = [
        "{q}",
        "{query}",
        "{text}",
        "{title}",
        "{q:?}",
        "{query:?}",
        "{text:?}",
        "{title:?}",
    ];
    let mut hits = Vec::new();
    for file in files {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (n, line) in source.lines().enumerate() {
            let logs = ["trace!(", "warn!(", "eprintln!(", "info!("]
                .iter()
                .any(|m| line.contains(m));
            if logs && banned.iter().any(|b| line.contains(b)) {
                hits.push(format!("{}:{}: {}", file.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "log lines that carry content:\n{}",
        hits.join("\n")
    );
}
