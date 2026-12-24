//! A window that keeps a cache of what it drew, or words text in Rust only when a value changes,
//! must word everything again when the language changes (audit 5 bindings 7). The one helper that
//! says so is `language::changed_since`.

use std::{fs, path::Path};

#[test]
fn the_windows_that_word_text_in_rust_ask_whether_the_language_changed() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in [
        "binding.rs",
        "main_binding.rs",
        "toast_binding.rs",
        "editor_binding.rs",
    ] {
        let text = fs::read_to_string(src.join(file)).expect("a source file");
        assert!(
            text.contains("language::changed_since("),
            "{file} words text in Rust and must follow a language change"
        );
    }
}
