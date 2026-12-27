//! The default format of a bare `{date}`, `{time}` and `{datetime}` (Settings > Typing). A fixed
//! clock throughout: `2026-10-17T14:05:09Z`, a Saturday.

use super::*;

fn now() -> Timestamp {
    "2026-10-17T14:05:09Z".parse().unwrap()
}

static NO_ANSWERS: BTreeMap<String, String> = BTreeMap::new();

fn render_with(src: &str, formats: MomentFormats) -> String {
    let ctx = RenderContext::new(now(), &NO_ANSWERS)
        .with_locale(Locale::for_tag("en-US"))
        .with_moment_formats(formats);
    Template::parse(src).unwrap().render(&ctx).text
}

fn all(date: &str, time: &str, datetime: &str) -> MomentFormats {
    MomentFormats::new(Some(date), Some(time), Some(datetime))
}

#[test]
fn without_a_setting_the_locale_decides() {
    assert_eq!(
        render_with("{date} {time} {datetime}", MomentFormats::default()),
        "10/17/2026 2:05 PM 10/17/2026 2:05 PM"
    );
}

#[test]
fn each_bare_placeholder_uses_its_own_pattern() {
    let formats = all("%d/%m/%Y", "%H:%M", "%F %R");
    assert_eq!(
        render_with("{date}|{time}|{datetime}", formats),
        "17/10/2026|14:05|2026-10-17 14:05"
    );
}

#[test]
fn the_named_choices_write_what_the_owner_listed() {
    for (pattern, expect) in [
        ("%Y-%m-%d", "2026-10-17"),
        ("%d/%m/%Y", "17/10/2026"),
        ("%m/%d/%Y", "10/17/2026"),
        ("%-d %B %Y", "17 October 2026"),
    ] {
        let formats = MomentFormats::new(Some(pattern), None, None);
        assert_eq!(render_with("{date}", formats), expect, "{pattern}");
    }
}

#[test]
fn a_part_left_unset_keeps_the_locale() {
    let formats = MomentFormats::new(Some("%F"), None, None);
    assert_eq!(
        render_with("{date} {time} {datetime}", formats),
        "2026-10-17 2:05 PM 10/17/2026 2:05 PM"
    );
}

#[test]
fn an_explicit_format_wins_over_the_setting() {
    let formats = all("%d/%m/%Y", "%H:%M", "%F %R");
    assert_eq!(
        render_with("{date:%Y}|{time:%I %p}|{datetime:%A}", formats),
        "2026|02 PM|Saturday"
    );
}

#[test]
fn the_help_word_format_means_no_format_and_uses_the_setting() {
    let formats = all("%d/%m/%Y", "%H:%M", "%F %R");
    assert_eq!(render_with("{date:FORMAT}", formats), "17/10/2026");
}

#[test]
fn offsets_shift_first_and_then_the_setting_writes() {
    let formats = all("%d/%m/%Y", "%H:%M", "%F %R");
    assert_eq!(
        render_with("{date+3d}|{date-1w}|{date+1mo-1d}", formats.clone()),
        "20/10/2026|10/10/2026|16/11/2026"
    );
    assert_eq!(
        render_with("{time+90min}|{time-14h}", formats.clone()),
        "15:35|00:05"
    );
    assert_eq!(
        render_with("{datetime+1d}|{datetime+2h}", formats),
        "2026-10-18 14:05|2026-10-17 16:05"
    );
}

#[test]
fn an_offset_with_an_explicit_format_still_wins() {
    let formats = all("%d/%m/%Y", "%H:%M", "%F %R");
    assert_eq!(render_with("{date+1d:%A}", formats), "Sunday");
}

#[test]
fn the_setting_follows_the_time_zone_and_the_locale_names() {
    let ctx = RenderContext::new(now(), &NO_ANSWERS)
        .with_tz(TimeZone::fixed(jiff::tz::offset(10)))
        .with_locale(Locale::for_tag("de"))
        .with_moment_formats(MomentFormats::new(Some("%A, %-d. %B %Y"), None, None));
    let text = Template::parse("{date}").unwrap().render(&ctx).text;
    assert_eq!(text, "Sonntag, 18. Oktober 2026");
}

#[test]
fn an_invalid_pattern_is_dropped_and_the_locale_is_used() {
    let formats = MomentFormats::new(Some("%Q"), Some("%"), Some(""));
    assert_eq!(
        render_with("{date} {time} {datetime}", formats),
        "10/17/2026 2:05 PM 10/17/2026 2:05 PM"
    );
}

#[test]
fn check_format_names_what_is_wrong() {
    assert_eq!(check_format("%Y-%m-%d"), Ok(()));
    assert_eq!(check_format("%-d %B %Y at %H:%M"), Ok(()));
    assert_eq!(
        check_format("%Q"),
        Err(FormatProblem::UnknownSpecifier('Q'))
    );
    assert_eq!(check_format("%Y-%"), Err(FormatProblem::TrailingPercent));
    assert_eq!(check_format(""), Err(FormatProblem::Empty));
    assert_eq!(check_format("   "), Err(FormatProblem::Empty));
    assert_eq!(
        check_format(&"%Y".repeat(MAX_FORMAT_CHARS)),
        Err(FormatProblem::TooLong)
    );
}

#[test]
fn a_literal_percent_and_text_are_allowed() {
    let formats = MomentFormats::new(Some("Week %V, 100%%"), None, None);
    assert_eq!(render_with("{date}", formats), "Week 42, 100%");
}
