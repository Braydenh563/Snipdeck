//! The title an untitled card shows: the first line that says what the text is, not its greeting
//! (blind test 3 H7: three replies that all start "Hi," could not be told apart).

/// Opening words of a line that only greets.
const GREETINGS: [&str; 8] = [
    "hi",
    "hello",
    "hey",
    "hiya",
    "dear",
    "greetings",
    "good morning",
    "good afternoon",
];

/// Whether `line` is only a greeting: "Hi,", "Hello Sam,", "Dear Ms Lee,", "Good morning!".
fn is_greeting(line: &str) -> bool {
    let line = line.trim();
    let Some(body) = line.strip_suffix([',', '!', ':', '.']) else {
        return false;
    };
    if body.chars().count() > 28 || body.contains([',', '.', '!', ':']) {
        return false;
    }
    let lower = body.to_lowercase();
    GREETINGS.iter().any(|g| {
        lower == *g
            || lower
                .strip_prefix(g)
                .is_some_and(|rest| rest.starts_with(' '))
    })
}

/// The index of the line that titles `text`: the first line that is not blank and not a greeting;
/// the first non-blank line when every line is one; 0 for no text.
#[must_use]
pub fn title_line_index(text: &str) -> usize {
    let mut first_non_blank = None;
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        first_non_blank.get_or_insert(i);
        if !is_greeting(line) {
            return i;
        }
    }
    first_non_blank.unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_greeting_is_skipped() {
        assert_eq!(title_line_index("Hi,\n\nThanks for your note."), 2);
        assert_eq!(title_line_index("Hello Sam,\nYour invoice"), 1);
        assert_eq!(title_line_index("Dear Ms Lee,\nRe: lease"), 1);
    }

    #[test]
    fn other_text_is_the_title() {
        assert_eq!(
            title_line_index("Hi, thanks for your note, I will reply."),
            0
        );
        assert_eq!(title_line_index("Highlights, week 3\nx"), 0);
        assert_eq!(
            title_line_index("\n  hello\nworld"),
            1,
            "no comma or stop: not a greeting"
        );
    }

    #[test]
    fn only_greetings_fall_back_to_the_first_line() {
        assert_eq!(title_line_index("Hi,"), 0);
        assert_eq!(title_line_index(""), 0);
    }
}
