//! The Examples of the template help: a template in a code chip and what it produces.
//!
//! Every result is rendered by the real template engine with fixed sample inputs (a fixed
//! clock, a sample clipboard and sample answers), so an example never drifts from what the
//! engine does. Pure data; the real clock is never read.

use std::collections::BTreeMap;

use jiff::Timestamp;
use snipdeck_core::template::{RenderContext, Template, TimeZone, transform::Transform};

/// What the clipboard holds in the examples.
const CLIPBOARD: &str = "hello big world";

/// One example: the template text and what it produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpExample {
    /// The template text.
    pub code: String,
    /// What it produces.
    pub result: String,
}

/// The fixed moment of the examples: Saturday 17 October 2026, 14:05 UTC.
fn sample_now() -> Timestamp {
    // 2026-10-17T14:05:09Z; the epoch only if the constant were ever out of range.
    Timestamp::from_second(1_792_245_909).unwrap_or(Timestamp::UNIX_EPOCH)
}

fn render(src: &str, answers: &[(&str, &str)]) -> String {
    let answers: BTreeMap<String, String> = answers
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    let ctx = RenderContext::new(sample_now(), &answers)
        .with_tz(TimeZone::UTC)
        .with_clipboard(CLIPBOARD);
    match Template::parse(src) {
        Ok(t) => t.render(&ctx).text,
        Err(_) => String::new(),
    }
}

fn example(code: &str, answers: &[(&str, &str)]) -> HelpExample {
    HelpExample {
        code: code.to_owned(),
        result: render(code, answers),
    }
}

/// The general examples.
#[must_use]
pub fn examples() -> Vec<HelpExample> {
    vec![
        example("{clipboard|upper}", &[]),
        example("{date+1d}", &[]),
        example("{field:Name|Sam}", &[("Name", "Sam")]),
        example("{choice:Size|*Small|Large}", &[("Size", "Small")]),
        example("{{", &[]),
    ]
}

/// One example per text change (`{clipboard|keyword}`).
#[must_use]
pub fn transform_examples() -> Vec<HelpExample> {
    Transform::ALL
        .into_iter()
        .map(|t| example(&format!("{{clipboard|{}}}", t.keyword()), &[]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_example_shows_what_the_engine_produces() {
        let got: Vec<(String, String)> =
            examples().into_iter().map(|e| (e.code, e.result)).collect();
        let want = [
            ("{clipboard|upper}", "HELLO BIG WORLD"),
            ("{date+1d}", "2026-10-18"),
            ("{field:Name|Sam}", "Sam"),
            ("{choice:Size|*Small|Large}", "Small"),
            ("{{", "{"),
        ];
        let want: Vec<(String, String)> = want
            .iter()
            .map(|&(a, b)| (a.to_owned(), b.to_owned()))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn every_text_change_has_a_parsing_example() {
        let all = transform_examples();
        assert_eq!(all.len(), Transform::ALL.len());
        for e in &all {
            assert!(Template::parse(&e.code).is_ok(), "{}", e.code);
            assert!(!e.result.is_empty(), "{} shows nothing", e.code);
        }
        let by: BTreeMap<&str, &str> = all
            .iter()
            .map(|e| (e.code.as_str(), e.result.as_str()))
            .collect();
        assert_eq!(by["{clipboard|upper}"], "HELLO BIG WORLD");
        assert_eq!(by["{clipboard|title}"], "Hello Big World");
        assert_eq!(by["{clipboard|snake}"], "hello_big_world");
    }
}
