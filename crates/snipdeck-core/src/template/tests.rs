use std::collections::BTreeMap;

use proptest::prelude::*;

use super::*;

fn now() -> Timestamp {
    // Saturday 17 October 2026, day 290 of the year.
    "2026-10-17T14:05:09Z".parse().unwrap()
}

fn answers(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

static NO_ANSWERS: BTreeMap<String, String> = BTreeMap::new();

fn render_with(
    src: &str,
    build: impl FnOnce(RenderContext<'static>) -> RenderContext<'static>,
) -> Rendered {
    let ctx = build(RenderContext::new(now(), &NO_ANSWERS));
    Template::parse(src).unwrap().render(&ctx)
}

fn render(src: &str) -> String {
    render_with(src, |c| c).text
}

fn parse_err(src: &str) -> TemplateError {
    Template::parse(src).unwrap_err()
}

// ---- static placeholders -------------------------------------------------------------

#[test]
fn plain_text_renders_unchanged() {
    assert_eq!(render("Hello, world\nline two"), "Hello, world\nline two");
    assert_eq!(render(""), "");
}

#[test]
fn date_and_time_default_to_iso_in_utc() {
    assert_eq!(render("{date} {time}"), "2026-10-17 14:05");
}

#[test]
fn date_and_time_follow_the_time_zone() {
    let out = render_with("{date} {time}", |c| {
        c.with_tz(TimeZone::fixed(jiff::tz::offset(10)))
    });
    assert_eq!(out.text, "2026-10-18 00:05");
}

#[test]
fn date_and_time_follow_the_locale() {
    let cases = [
        ("en", "10/17/2026 2:05 PM"),
        ("de", "17.10.2026 14:05"),
        ("fr", "17/10/2026 14:05"),
        ("es", "17/10/2026 14:05"),
        ("pt-BR", "17/10/2026 14:05"),
        ("ja", "2026/10/17 14:05"),
        ("zh-Hans", "2026/10/17 14:05"),
        ("xx", "2026-10-17 14:05"),
    ];
    for (tag, expected) in cases {
        let out = render_with("{date} {time}", |c| c.with_locale(Locale::for_tag(tag)));
        assert_eq!(out.text, expected, "locale {tag}");
    }
}

#[test]
fn locale_tags_are_matched_loosely() {
    assert_eq!(Locale::for_tag("DE_de"), Locale::for_tag("de"));
    assert_eq!(Locale::for_tag("en-GB").date, DateStyle::DAY_MONTH_YEAR);
    assert_eq!(Locale::for_tag("en-GB").clock, ClockStyle::H24);
    assert_eq!(Locale::for_tag(""), Locale::default());
}

#[test]
fn twelve_hour_clock_handles_midnight_and_noon() {
    let twelve = Locale::for_tag("en");
    for (stamp, expected) in [
        ("2026-10-17T00:07:00Z", "12:07 AM"),
        ("2026-10-17T12:07:00Z", "12:07 PM"),
        ("2026-10-17T23:59:00Z", "11:59 PM"),
    ] {
        let empty = BTreeMap::new();
        let ctx = RenderContext::new(stamp.parse().unwrap(), &empty).with_locale(twelve);
        assert_eq!(
            Template::parse("{time}").unwrap().render(&ctx).text,
            expected
        );
    }
}

#[test]
fn datetime_formats_each_supported_specifier() {
    let cases = [
        ("%Y", "2026"),
        ("%y", "26"),
        ("%m", "10"),
        ("%d", "17"),
        ("%e", "17"),
        ("%H", "14"),
        ("%I", "02"),
        ("%M", "05"),
        ("%S", "09"),
        ("%p", "PM"),
        ("%A", "Saturday"),
        ("%a", "Sat"),
        ("%B", "October"),
        ("%b", "Oct"),
        ("%j", "290"),
        ("%z", "+0000"),
        ("%F", "2026-10-17"),
        ("%T", "14:05:09"),
        ("%%", "%"),
        ("%d/%m/%Y at %H:%M", "17/10/2026 at 14:05"),
        ("no specifiers", "no specifiers"),
        ("année %Y", "année 2026"),
    ];
    for (format, expected) in cases {
        assert_eq!(
            render(&format!("{{datetime:{format}}}")),
            expected,
            "{format}"
        );
    }
}

#[test]
fn datetime_space_pads_the_day_for_percent_e() {
    let empty = BTreeMap::new();
    let ctx = RenderContext::new("2026-10-05T01:00:00Z".parse().unwrap(), &empty);
    assert_eq!(
        Template::parse("[{datetime:%e}]")
            .unwrap()
            .render(&ctx)
            .text,
        "[ 5]"
    );
}

#[test]
fn datetime_offset_shows_the_zone_offset() {
    let out = render_with("{datetime:%z}", |c| {
        c.with_tz(TimeZone::fixed(jiff::tz::offset(-5)))
    });
    assert_eq!(out.text, "-0500");
}

#[test]
fn clipboard_is_inserted_or_empty() {
    assert_eq!(render("[{clipboard}]"), "[]");
    let out = render_with("[{clipboard}]", |c| c.with_clipboard("{date}"));
    assert_eq!(out.text, "[{date}]", "clipboard text is never re-parsed");
}

// ---- cursor --------------------------------------------------------------------------

#[test]
fn cursor_reports_characters_after_it() {
    let out = render_with("Dear {cursor},\nThanks", |c| c);
    assert_eq!(out.text, "Dear ,\nThanks");
    assert_eq!(out.cursor_from_end, Some(",\nThanks".chars().count()));
}

#[test]
fn cursor_counts_crlf_as_one() {
    let out = render_with("a{cursor}é😀\r\nb", |c| c);
    assert_eq!(out.cursor_from_end, Some(4));
}

#[test]
fn cursor_at_the_end_is_zero_and_absent_is_none() {
    assert_eq!(render_with("x{cursor}", |c| c).cursor_from_end, Some(0));
    assert_eq!(render_with("x", |c| c).cursor_from_end, None);
}

#[test]
fn cursor_accounts_for_text_inserted_after_it() {
    let out = render_with("{cursor}{clipboard}!", |c| c.with_clipboard("abc"));
    assert_eq!(out.cursor_from_end, Some(4));
}

#[test]
fn a_second_cursor_is_an_error() {
    let err = parse_err("a{cursor}b{cursor}");
    assert_eq!(err.kind, TemplateErrorKind::DuplicateCursor);
    assert_eq!(err.span, 10..18);
}

// ---- prompted ------------------------------------------------------------------------

#[test]
fn fields_and_choices_render_their_answers() {
    let t = Template::parse("Hi {field:Name}, {choice:Tone|warm|formal}").unwrap();
    let a = answers(&[("Name", "Ada"), ("Tone", "formal")]);
    let ctx = RenderContext::new(now(), &a);
    assert_eq!(t.render(&ctx).text, "Hi Ada, formal");
}

#[test]
fn missing_answers_fall_back_to_defaults() {
    let t = Template::parse("{field:A}|{field:B|dflt}|{choice:C|x|y}").unwrap();
    let a = BTreeMap::new();
    assert_eq!(t.render(&RenderContext::new(now(), &a)).text, "|dflt|x");
}

#[test]
fn an_empty_answer_is_respected_over_the_default() {
    let t = Template::parse("{field:B|dflt}").unwrap();
    let a = answers(&[("B", "")]);
    assert_eq!(t.render(&RenderContext::new(now(), &a)).text, "");
}

#[test]
fn answers_are_not_re_parsed() {
    let t = Template::parse("{field:A}").unwrap();
    let a = answers(&[("A", "{date}")]);
    assert_eq!(t.render(&RenderContext::new(now(), &a)).text, "{date}");
}

#[test]
fn prompts_are_deduplicated_in_first_use_order() {
    let t = Template::parse(
        "{field:Zed} {choice:Tone|a|b} {field:Alpha|hi} {field:Zed} {choice:Tone|a|b} {date}",
    )
    .unwrap();
    assert_eq!(
        t.prompts(),
        vec![
            Prompt {
                name: "Zed".into(),
                kind: PromptKind::Field { default: None }
            },
            Prompt {
                name: "Tone".into(),
                kind: PromptKind::Choice {
                    options: vec!["a".into(), "b".into()],
                    default: Some(0)
                }
            },
            Prompt {
                name: "Alpha".into(),
                kind: PromptKind::Field {
                    default: Some("hi".into())
                }
            },
        ]
    );
}

#[test]
fn the_first_default_of_a_repeated_field_is_the_prompt_default() {
    let t = Template::parse("{field:N} {field:N|first} {field:N|second}").unwrap();
    assert_eq!(
        t.prompts()[0].kind,
        PromptKind::Field {
            default: Some("first".into())
        }
    );
    let a = BTreeMap::new();
    assert_eq!(
        t.render(&RenderContext::new(now(), &a)).text,
        "first first first"
    );
}

#[test]
fn names_and_options_are_trimmed() {
    let t = Template::parse("{field: Name | hi there }{choice: T | a | b }").unwrap();
    let p = t.prompts();
    assert_eq!(p[0].name, "Name");
    assert_eq!(
        p[0].kind,
        PromptKind::Field {
            default: Some("hi there".into())
        }
    );
    assert_eq!(
        p[1].kind,
        PromptKind::Choice {
            options: vec!["a".into(), "b".into()],
            default: Some(0)
        }
    );
}

#[test]
fn reusing_a_name_for_a_different_prompt_is_an_error() {
    assert_eq!(
        parse_err("{field:X} {choice:X|a|b}").kind,
        TemplateErrorKind::ConflictingPrompt { name: "X".into() }
    );
    assert_eq!(
        parse_err("{choice:X|a|b} {choice:X|a|c}").kind,
        TemplateErrorKind::ConflictingPrompt { name: "X".into() }
    );
}

#[test]
fn more_than_the_limit_of_distinct_prompts_is_an_error_but_a_reused_name_is_not() {
    let many = |n: usize| {
        (0..n).fold(String::new(), |mut out, i| {
            out.push_str("{field:F");
            out.push_str(&i.to_string());
            out.push('}');
            out
        })
    };
    assert!(Template::parse(&many(MAX_PROMPTS)).is_ok());
    assert_eq!(
        parse_err(&many(MAX_PROMPTS + 1)).kind,
        TemplateErrorKind::TooManyPrompts { max: MAX_PROMPTS }
    );
    assert!(Template::parse(&format!("{} {{field:F0}}", many(MAX_PROMPTS))).is_ok());
}

// ---- prompts ---------------------------------------------------------------------------

#[test]
fn static_templates_have_no_prompts() {
    let t = Template::parse("{date} {time} {datetime:%Y} {clipboard} {cursor}").unwrap();
    assert_eq!(t.prompts().len(), 0);
}

#[test]
fn prompted_templates_list_their_prompts() {
    for src in ["{field:A}", "x {choice:A|b|c}"] {
        let t = Template::parse(src).unwrap();
        assert_eq!(t.prompts().len(), 1, "{src}");
    }
}

// ---- escaping ------------------------------------------------------------------------

#[test]
fn doubled_braces_are_literal() {
    assert_eq!(render("{{date}} and }}"), "{date} and }");
    assert_eq!(render("{{{date}}}"), "{2026-10-17}");
}

#[test]
fn escape_helper_doubles_braces() {
    assert_eq!(escape("a{b}c"), "a{{b}}c");
}

// ---- errors --------------------------------------------------------------------------

#[test]
fn unknown_placeholders_are_errors_with_a_span_and_a_hint() {
    let err = parse_err("Hi {nam} there");
    assert_eq!(err.span, 3..8);
    assert_eq!(
        err.kind,
        TemplateErrorKind::Unknown {
            found: "nam".into(),
            suggestion: None
        }
    );
    let msg = err.to_string();
    assert!(msg.contains("unknown placeholder `{nam}`"), "{msg}");
    assert!(msg.contains("{{") && msg.contains("{field:Name}"), "{msg}");
}

#[test]
fn near_misses_get_a_suggestion() {
    for (src, want) in [
        ("{Date}", "date"),
        ("{dat}", "date"),
        ("{clipbaord}", "clipboard"),
        ("{feild:A}", "field"),
    ] {
        match parse_err(src).kind {
            TemplateErrorKind::Unknown { suggestion, .. } => {
                assert_eq!(suggestion, Some(want), "{src}");
            }
            other => panic!("{src}: {other:?}"),
        }
    }
    assert!(
        parse_err("{dat}")
            .to_string()
            .contains("did you mean `{date}`")
    );
}

#[test]
fn argument_rules_are_enforced() {
    assert_eq!(
        parse_err("{cursor:1}").kind,
        TemplateErrorKind::UnexpectedArgument {
            placeholder: "cursor"
        }
    );
    assert_eq!(
        parse_err("{datetime:}").kind,
        TemplateErrorKind::MissingArgument {
            placeholder: "datetime"
        }
    );
    assert_eq!(
        parse_err("{field}").kind,
        TemplateErrorKind::MissingArgument {
            placeholder: "field"
        }
    );
    assert_eq!(parse_err("{field: |x}").kind, TemplateErrorKind::EmptyName);
    assert_eq!(
        parse_err("{choice:T}").kind,
        TemplateErrorKind::NoOptions { choose: false }
    );
    assert_eq!(
        parse_err("{choice:T|a||}").kind,
        TemplateErrorKind::EmptyOption,
        "one empty option is the 'none' choice, two are a mistake"
    );
    assert_eq!(
        parse_err("{choice:T|}").kind,
        TemplateErrorKind::EmptyOption
    );
    assert_eq!(parse_err("{}").kind, TemplateErrorKind::EmptyPlaceholder);
}

#[test]
fn bad_datetime_formats_point_at_the_specifier() {
    let err = parse_err("at {datetime:%H:%Q}");
    assert_eq!(
        err.kind,
        TemplateErrorKind::UnknownFormatSpecifier { specifier: 'Q' }
    );
    assert_eq!(&"at {datetime:%H:%Q}"[err.span.clone()], "%Q");
    let err = parse_err("{datetime:%Y%}");
    assert_eq!(err.kind, TemplateErrorKind::TrailingPercent);
    assert_eq!(&"{datetime:%Y%}"[err.span.clone()], "%");
    let err = parse_err("{datetime:%é}");
    assert_eq!(
        err.kind,
        TemplateErrorKind::UnknownFormatSpecifier { specifier: 'é' }
    );
    assert_eq!(&"{datetime:%é}"[err.span.clone()], "%é");
}

#[test]
fn braces_must_balance() {
    let err = parse_err("a } b");
    assert_eq!(
        (err.kind, err.span),
        (TemplateErrorKind::UnmatchedClose, 2..3)
    );
    assert!(parse_err("a } b").to_string().contains("}}"));

    let err = parse_err("ab {date");
    assert_eq!(
        (err.kind, err.span),
        (TemplateErrorKind::Unterminated, 3..8)
    );

    let err = parse_err("{date {time}");
    assert_eq!(
        (err.kind, err.span),
        (TemplateErrorKind::Unterminated, 0..6)
    );

    assert_eq!(parse_err("{").kind, TemplateErrorKind::Unterminated);
}

#[test]
fn spans_are_byte_offsets_after_multibyte_text() {
    let src = "é😀 {nope}";
    let err = parse_err(src);
    assert_eq!(&src[err.span], "{nope}");
}

#[test]
fn the_first_error_wins() {
    assert_eq!(parse_err("{a} {b}").span, 0..3);
}

// ---- cursor in grapheme clusters -------------------------------------------------------

#[test]
fn cursor_counts_grapheme_clusters_like_left_arrow_presses() {
    // An editor's caret moves one extended grapheme cluster per Left press.
    for (src, left_presses) in [
        // "e" + combining acute, then a ZWJ family: two clusters.
        ("{cursor}e\u{301}\u{1F468}\u{200D}\u{1F469}", 2),
        // Flags are two regional indicators each.
        ("{cursor}\u{1F1E9}\u{1F1EA}\u{1F1EB}\u{1F1F7}", 2),
        // A skin-tone modifier and a variation selector stay with their base.
        ("x{cursor}\u{1F44D}\u{1F3FD}\u{2764}\u{FE0F}", 2),
        // Hangul syllable built from jamo, and a Devanagari conjunct cluster.
        (
            "{cursor}\u{1112}\u{1161}\u{11AB}\u{0915}\u{094D}\u{0937}",
            2,
        ),
        ("{cursor}a\r\nb", 3),
        ("{cursor}", 0),
    ] {
        assert_eq!(
            render_with(src, |c| c).cursor_from_end,
            Some(left_presses),
            "{src:?}"
        );
    }
}

// ---- output bound ----------------------------------------------------------------------

#[test]
fn rendering_stops_at_the_output_limit_instead_of_exhausting_memory() {
    let t = Template::parse("{clipboard}{clipboard}").unwrap();
    let big = "a".repeat(MAX_RENDERED_BYTES / 2 + 1);
    let a = BTreeMap::new();
    let ctx = RenderContext::new(now(), &a).with_clipboard(&big);
    assert_eq!(
        t.try_render(&ctx),
        Err(RenderError::OutputTooLarge {
            limit: MAX_RENDERED_BYTES
        })
    );
    // The plain `render` degrades: the output is cut at the limit, never larger.
    let cut = t.render(&ctx);
    assert_eq!(cut.text.len(), MAX_RENDERED_BYTES);
    assert!(cut.text.bytes().all(|b| b == b'a'));
}

#[test]
fn output_exactly_at_the_limit_is_allowed() {
    let a = BTreeMap::new();
    let exact = "é".repeat(MAX_RENDERED_BYTES / 2);
    let ctx = RenderContext::new(now(), &a).with_clipboard(&exact);
    let out = Template::parse("{clipboard}")
        .unwrap()
        .try_render(&ctx)
        .unwrap();
    assert_eq!(out.text.len(), MAX_RENDERED_BYTES);
    let one_more = Template::parse("{clipboard}x").unwrap().try_render(&ctx);
    assert!(matches!(one_more, Err(RenderError::OutputTooLarge { .. })));
}

#[test]
fn the_reviewers_amplification_case_is_bounded() {
    // 65 527 bytes of `{clipboard}` with a 10 KB clipboard used to render 59.6 MB.
    let src = "{clipboard}".repeat(5957);
    let clip = "c".repeat(10_000);
    let a = BTreeMap::new();
    let ctx = RenderContext::new(now(), &a).with_clipboard(&clip);
    let t = Template::parse(&src).unwrap();
    assert!(matches!(
        t.try_render(&ctx),
        Err(RenderError::OutputTooLarge { .. })
    ));
    assert!(t.render(&ctx).text.len() <= MAX_RENDERED_BYTES);
}

#[test]
fn truncation_never_splits_a_character_and_keeps_a_valid_cursor() {
    let a = BTreeMap::new();
    let clip = "😀".repeat(MAX_RENDERED_BYTES / 4 + 1);
    let ctx = RenderContext::new(now(), &a).with_clipboard(&clip);
    let out = Template::parse("{cursor}{clipboard}").unwrap().render(&ctx);
    assert_eq!(out.text.len(), MAX_RENDERED_BYTES);
    assert_eq!(out.cursor_from_end, Some(MAX_RENDERED_BYTES / 4));
}

#[test]
fn prompt_answers_count_towards_the_limit() {
    let t = Template::parse("{field:A}{field:A}").unwrap();
    let a = answers(&[("A", &"z".repeat(MAX_RENDERED_BYTES))]);
    let ctx = RenderContext::new(now(), &a);
    assert!(matches!(
        t.try_render(&ctx),
        Err(RenderError::OutputTooLarge { .. })
    ));
}

// ---- bounded rendering -----------------------------------------------------------------

#[test]
fn try_render_renders_prompts_for_everyone() {
    let t = Template::parse("Hi {field:Name|there}").unwrap();
    let a = BTreeMap::new();
    let ctx = RenderContext::new(now(), &a);
    assert_eq!(t.render(&ctx).text, "Hi there");
    assert_eq!(t.try_render(&ctx), Ok(t.render(&ctx)));
}

#[test]
fn try_render_bounds_the_output() {
    let t = Template::parse("{clipboard}{clipboard}").unwrap();
    let big = "a".repeat(MAX_RENDERED_BYTES);
    let a = BTreeMap::new();
    let ctx = RenderContext::new(now(), &a).with_clipboard(&big);
    assert!(matches!(
        t.try_render(&ctx),
        Err(RenderError::OutputTooLarge { .. })
    ));
}

// ---- extra parts, duplicate options, padded keys ---------------------------------------

#[test]
fn a_field_takes_at_most_a_name_and_a_default() {
    for src in [
        "{field:Name|default|EXTRA}",
        "{field:Name|default|EXTRA|MORE}",
        "{field:Name||x}",
        "{field:Name|default|}",
    ] {
        let err = parse_err(src);
        assert_eq!(err.kind, TemplateErrorKind::TooManyParts, "{src}");
        assert_eq!(err.span, 0..src.len(), "{src}");
        assert!(err.to_string().contains("{field:Name|default}"), "{err}");
    }
    assert!(Template::parse("{field:Name|default}").is_ok());
}

#[test]
fn a_choice_may_not_repeat_an_option() {
    for src in ["{choice:x|a|a|a}", "{choice:x|a|b|a}", "{choice:x| a |a}"] {
        assert_eq!(
            parse_err(src).kind,
            TemplateErrorKind::DuplicateOption {
                option: "a".to_owned()
            },
            "{src}"
        );
    }
    // Options that differ only in case are different options.
    assert!(Template::parse("{choice:x|a|A}").is_ok());
}

#[test]
fn placeholder_keys_are_trimmed_like_names_and_options() {
    assert_eq!(render("{ date }"), "2026-10-17");
    assert_eq!(render("{\tcursor\n}x"), "x");
    assert_eq!(render("{ clipboard }"), "");
    assert_eq!(
        render("{ datetime : %Y}"),
        " 2026",
        "the format itself is not trimmed"
    );
    assert_eq!(render("{ datetime:%Y}"), "2026");
    assert_eq!(render("{datetime :%Y}"), "2026");
    let t = Template::parse("{ field : A }{ choice : B | x | y }").unwrap();
    assert_eq!(t.prompts().len(), 2);
    // Padding does not make a key valid.
    let err = parse_err("{ dat }");
    assert_eq!(
        err.kind,
        TemplateErrorKind::Unknown {
            found: "dat".into(),
            suggestion: Some("date")
        }
    );
    assert_eq!(parse_err("{ }").kind, TemplateErrorKind::EmptyPlaceholder);
    assert_eq!(render("{ time:%Y}"), "2026");
}

#[test]
fn spans_stay_exact_when_the_key_is_padded() {
    let src = "x {  datetime : %H:%Q}";
    let err = parse_err(src);
    assert_eq!(&src[err.span], "%Q");
}

// ---- properties ----------------------------------------------------------------------

fn brace_heavy() -> impl Strategy<Value = String> {
    proptest::string::string_regex("[{}a-zA-Z0-9:|% \\n\u{e9}\u{1F600}]{0,60}").unwrap()
}

fn valid_template() -> impl Strategy<Value = String> {
    let word = "[a-zA-Z][a-zA-Z0-9 ]{0,6}";
    let piece = prop_oneof![
        "[a-z \\n\u{e9}]{0,8}".prop_map(|s| escape(&s)),
        Just("{{".to_owned()),
        Just("}}".to_owned()),
        Just("{date}".to_owned()),
        Just("{time}".to_owned()),
        Just("{clipboard}".to_owned()),
        "[%YmdHMSpAaBbjzFT ,:/-]{1,8}".prop_filter_map("bad %", |f| {
            let ok = Template::parse(&format!("{{datetime:{f}}}")).is_ok();
            ok.then(|| format!("{{datetime:{f}}}"))
        }),
        word.prop_map(|n| format!("{{field:{n}}}")),
        (word, word).prop_map(|(n, d)| format!("{{field:{n}|{d}}}")),
        (word, word, word)
            .prop_filter("options must differ", |(_, a, b)| a.trim() != b.trim())
            .prop_map(|(n, a, b)| format!("{{choice:{n}|{a}|{b}}}")),
    ];
    proptest::collection::vec(piece, 0..8).prop_map(|v| v.concat())
}

/// `(source text, what it renders as)` for rendering at `now()` in UTC with ISO dates, the
/// answers `a = ANS` and `c = q`, and `<clip>` standing for the clipboard.
fn model_piece() -> impl Strategy<Value = (String, String)> {
    prop_oneof![
        "[a-z \\n\u{e9}]{0,8}".prop_map(|s| (escape(&s), s)),
        Just(("{{".to_owned(), "{".to_owned())),
        Just(("}}".to_owned(), "}".to_owned())),
        Just(("{date}".to_owned(), "2026-10-17".to_owned())),
        Just(("{ time }".to_owned(), "14:05".to_owned())),
        Just((
            "{datetime:%F %T}".to_owned(),
            "2026-10-17 14:05:09".to_owned()
        )),
        Just((
            "{datetime:%A %e %B %%}".to_owned(),
            "Saturday 17 October %".to_owned()
        )),
        Just(("{clipboard}".to_owned(), "<clip>".to_owned())),
        Just(("{field:a}".to_owned(), "ANS".to_owned())),
        Just(("{field: a | unused }".to_owned(), "ANS".to_owned())),
        Just(("{field:b|dflt}".to_owned(), "dflt".to_owned())),
        Just(("{field:e}".to_owned(), String::new())),
        Just(("{choice:c|p|q}".to_owned(), "q".to_owned())),
        Just(("{choice:d|p|q}".to_owned(), "p".to_owned())),
    ]
}

proptest! {
    #[test]
    fn parse_and_render_never_panic(src in prop_oneof![brace_heavy(), any::<String>()]) {
        if let Ok(t) = Template::parse(&src) {
            let a = BTreeMap::new();
            let _ = t.render(&RenderContext::new(now(), &a));
            let _ = t.prompts();
        }
    }

    #[test]
    fn errors_have_valid_spans(src in brace_heavy()) {
        if let Err(e) = Template::parse(&src) {
            prop_assert!(e.span.start <= e.span.end && e.span.end <= src.len());
            prop_assert!(src.is_char_boundary(e.span.start) && src.is_char_boundary(e.span.end));
            prop_assert_ne!(e.to_string().len(), 0);
        }
    }

    #[test]
    fn escaped_text_round_trips(text in any::<String>()) {
        let t = Template::parse(&escape(&text)).unwrap();
        let a = BTreeMap::new();
        let out = t.render(&RenderContext::new(now(), &a));
        prop_assert_eq!(out.text, text);
        prop_assert_eq!(out.cursor_from_end, None);
        prop_assert_eq!(t.prompts().len(), 0);
    }

    /// A model check: the expected output is built piece by piece from what each placeholder
    /// means, independently of the renderer, and compared with the real thing. Pieces use
    /// letters that never combine, so the expected cursor is a plain `chars().count()`.
    #[test]
    fn rendering_matches_a_model(
        pieces in proptest::collection::vec(model_piece(), 0..10),
        cursor_at in any::<prop::sample::Index>(),
        with_cursor in any::<bool>(),
        clip in "[a-z \\n\u{e9}]{0,12}",
    ) {
        let a = answers(&[("a", "ANS"), ("c", "q")]);
        let ctx = RenderContext::new(now(), &a).with_clipboard(&clip);
        let at = cursor_at.index(pieces.len() + 1);
        let mut src = String::new();
        let mut expected = String::new();
        let mut after = String::new();
        for (i, (source, shown)) in pieces.iter().enumerate() {
            if with_cursor && i == at {
                src.push_str("{cursor}");
            }
            src.push_str(source);
            let shown = shown.replace("<clip>", &clip);
            expected.push_str(&shown);
            if with_cursor && i >= at {
                after.push_str(&shown);
            }
        }
        if with_cursor && at == pieces.len() {
            src.push_str("{cursor}");
        }
        let out = Template::parse(&src).unwrap().render(&ctx);
        prop_assert_eq!(out.text, expected);
        prop_assert_eq!(out.cursor_from_end, with_cursor.then(|| after.chars().count()));
    }

    #[test]
    fn generated_templates_parse_and_prompts_are_unique(src in valid_template()) {
        let t = Template::parse(&src);
        // Reusing a name with a different prompt kind is the only way a valid mix can fail.
        match t {
            Ok(t) => {
                let names: Vec<_> = t.prompts().into_iter().map(|p| p.name).collect();
                let unique: std::collections::BTreeSet<_> = names.iter().collect();
                prop_assert_eq!(unique.len(), names.len());
            }
            Err(e) => prop_assert!(
                matches!(
                    e.kind,
                    TemplateErrorKind::ConflictingPrompt { .. } | TemplateErrorKind::TooManyPrompts { .. }
                ),
                "{e}"
            ),
        }
    }
}

#[test]
fn only_a_clipboard_placeholder_uses_the_clipboard() {
    assert!(
        Template::parse("a {clipboard} b")
            .expect("parses")
            .uses_clipboard()
    );
    assert!(
        !Template::parse("{date} {cursor}")
            .expect("parses")
            .uses_clipboard()
    );
    assert!(
        !Template::parse("{{clipboard}}")
            .expect("parses")
            .uses_clipboard()
    );
}

// ---- {uuid} and date maths (v1.1 slice 2a) -----------------------------------------------

fn render_at(at: &str, src: &str) -> String {
    let ctx = RenderContext::new(at.parse().unwrap(), &NO_ANSWERS);
    Template::parse(src).unwrap().render(&ctx).text
}

fn render_in(tz: &str, at: &str, src: &str) -> String {
    // POSIX rules, not a zone name: the Linux build has no zone database.
    let ctx = RenderContext::new(at.parse().unwrap(), &NO_ANSWERS)
        .with_tz(TimeZone::posix(tz).expect("time zone"));
    Template::parse(src).unwrap().render(&ctx).text
}

fn bytes_from(first: u8) -> [u8; 16] {
    core::array::from_fn(|i| first.wrapping_add(u8::try_from(i).unwrap()))
}

#[test]
fn uuid_renders_the_given_bytes_as_v4() {
    let ids = [bytes_from(0)];
    let ctx = RenderContext::new(now(), &NO_ANSWERS).with_uuids(&ids);
    let out = Template::parse("id={uuid}").unwrap().render(&ctx).text;
    // Byte 6 gets version 4 (0x06 -> 0x46), byte 8 the RFC 4122 variant (0x08 -> 0x88).
    assert_eq!(out, "id=00010203-0405-4607-8809-0a0b0c0d0e0f");
}

#[test]
fn each_uuid_occurrence_is_new() {
    let ids = [bytes_from(0), bytes_from(16)];
    let ctx = RenderContext::new(now(), &NO_ANSWERS).with_uuids(&ids);
    let template = Template::parse("{uuid} {uuid}").unwrap();
    assert_eq!(template.uuid_count(), 2);
    let out = template.render(&ctx).text;
    assert_eq!(
        out,
        "00010203-0405-4607-8809-0a0b0c0d0e0f 10111213-1415-4617-9819-1a1b1c1d1e1f"
    );
    // Without bytes it still renders (all-zero randomness), never fails.
    assert_eq!(render("{uuid}"), "00000000-0000-4000-8000-000000000000");
    assert_eq!(
        parse_err("{uuid:x}").kind,
        TemplateErrorKind::UnexpectedArgument {
            placeholder: "uuid"
        }
    );
}

#[test]
fn date_offsets_add_days_weeks_months_years() {
    assert_eq!(render("{date+3d}"), "2026-10-20");
    assert_eq!(render("{date-1w}"), "2026-10-10");
    assert_eq!(render("{date+1mo}"), "2026-11-17");
    assert_eq!(render("{date+1y}"), "2027-10-17");
    assert_eq!(render("{date+1mo-1d}"), "2026-11-16");
    assert_eq!(render("{ date + 3 d }"), "2026-10-20");
    assert_eq!(render("{date-1w:%Y-%m-%d}"), "2026-10-10");
    assert_eq!(render("{datetime+1mo:%F %H:%M}"), "2026-11-17 14:05");
    assert_eq!(render("{datetime-0d:%F}"), "2026-10-17");
}

#[test]
fn month_end_clamps() {
    assert_eq!(
        render_at("2026-01-31T10:00:00Z", "{date+1mo}"),
        "2026-02-28"
    );
    assert_eq!(
        render_at("2028-01-31T10:00:00Z", "{date+1mo}"),
        "2028-02-29"
    );
    assert_eq!(render_at("2028-02-29T10:00:00Z", "{date+1y}"), "2029-02-28");
    assert_eq!(
        render_at("2026-03-31T10:00:00Z", "{date-1mo}"),
        "2026-02-28"
    );
    assert_eq!(
        render_at("2026-12-31T10:00:00Z", "{date+2mo}"),
        "2027-02-28"
    );
}

#[test]
fn time_offsets_cross_midnight() {
    assert_eq!(render_at("2026-10-17T23:30:00Z", "{time+90min}"), "01:00");
    assert_eq!(
        render_at("2026-10-17T23:30:00Z", "{datetime+90min:%F %H:%M}"),
        "2026-10-18 01:00"
    );
    assert_eq!(render_at("2026-10-17T01:00:00Z", "{time-2h}"), "23:00");
    assert_eq!(
        render_at("2026-10-17T23:30:00Z", "{date+90min}"),
        "2026-10-18"
    );
}

#[test]
fn offsets_follow_the_calendar_across_a_dst_change() {
    // New York springs forward on 2026-03-08 at 02:00. 12:00 EST on the 7th.
    let zone = "EST5EDT,M3.2.0,M11.1.0";
    let at = "2026-03-07T17:00:00Z";
    // A day is a wall-clock day: still 12:00 the next day, now EDT.
    assert_eq!(
        render_in(zone, at, "{datetime+1d:%F %H:%M %z}"),
        "2026-03-08 12:00 -0400"
    );
    // 24 hours is elapsed time: one hour later on the wall clock.
    assert_eq!(
        render_in(zone, at, "{datetime+24h:%F %H:%M %z}"),
        "2026-03-08 13:00 -0400"
    );
    // 02:30 on the 8th does not exist: the compatible reading is 03:30 EDT.
    assert_eq!(
        render_in(zone, "2026-03-07T07:30:00Z", "{datetime+1d:%F %H:%M}"),
        "2026-03-08 03:30"
    );
    // Falling back on 2026-11-01: 12:00 EDT on the 31st plus a day is 12:00 EST.
    assert_eq!(
        render_in(zone, "2026-10-31T16:00:00Z", "{datetime+1d:%F %H:%M %z}"),
        "2026-11-01 12:00 -0500"
    );
}

#[test]
fn date_takes_a_format_like_datetime() {
    assert_eq!(render("{date:%d.%m.%Y}"), "17.10.2026");
    assert_eq!(render("{date:%A}"), render("{datetime:%A}"));
    assert_eq!(
        parse_err("{date:}").kind,
        TemplateErrorKind::MissingArgument {
            placeholder: "date"
        }
    );
}

#[test]
fn offsets_past_the_bound_are_errors_with_a_span() {
    let e = parse_err("a {date+101y}");
    assert_eq!(e.span, 7..12, "{e}");
    assert_eq!(
        e.kind,
        TemplateErrorKind::OffsetOutOfRange {
            unit: "y",
            max: 100
        }
    );
    for (src, unit, max) in [
        ("{date+1201mo}", "mo", 1200),
        ("{date+36501d}", "d", 36500),
        ("{date+5215w}", "w", 5214),
        ("{time+876001h}", "h", 876_000),
        ("{time-52560001min}", "min", 52_560_000),
        ("{date+99999999999999999999d}", "d", 36500),
    ] {
        assert_eq!(
            parse_err(src).kind,
            TemplateErrorKind::OffsetOutOfRange { unit, max },
            "{src}"
        );
    }
    // The bound itself is fine.
    assert!(Template::parse("{date+100y}").is_ok());
    let chain = |n: usize| format!("{{date{}}}", "+1d".repeat(n));
    assert!(Template::parse(&chain(MAX_OFFSETS)).is_ok());
    assert_eq!(
        parse_err(&chain(MAX_OFFSETS + 1)).kind,
        TemplateErrorKind::TooManyOffsets { max: MAX_OFFSETS }
    );
    // The largest legal offsets render without failing.
    assert_eq!(render("{date+100y+100y+100y}"), "2326-10-17");
    assert_eq!(render("{date-100y}"), "1926-10-17");
}

#[test]
fn unknown_units_get_a_hint() {
    let TemplateErrorKind::UnknownOffsetUnit { found, hint } = parse_err("{date+3m}").kind else {
        panic!("expected an unknown unit");
    };
    assert_eq!(found, "m");
    let hint = hint.text();
    assert!(hint.contains("mo") && hint.contains("min"), "{hint}");
    for (src, found, hint) in [
        ("{date+3days}", "days", "d"),
        ("{date+2weeks}", "weeks", "w"),
        ("{date+1M}", "M", "mo"),
        ("{time+1hr}", "hr", "h"),
        ("{date+1yr}", "yr", "y"),
        ("{date+1x}", "x", "d, w, mo, y, h, min"),
    ] {
        let TemplateErrorKind::UnknownOffsetUnit { found: f, hint: h } = parse_err(src).kind else {
            panic!("{src}");
        };
        assert_eq!(f, found);
        let h = h.text();
        assert!(h.contains(hint), "{src}: {h}");
    }
    // The span covers the term, sign to unit.
    assert_eq!(parse_err("{date+3m}").span, 5..8);
}

#[test]
fn a_malformed_offset_is_an_error_not_a_guess() {
    for src in [
        "{date+}",
        "{date+d}",
        "{date+3}",
        "{date+3d5}",
        "{date+-3d}",
        "{date 3d}",
        "{date+3 d x}",
    ] {
        assert!(Template::parse(src).is_err(), "{src}");
    }
    assert_eq!(parse_err("{date+3}").kind, TemplateErrorKind::BadOffset);
    // Names that merely start with date are still unknown placeholders.
    assert!(matches!(
        parse_err("{dates+1d}").kind,
        TemplateErrorKind::Unknown { .. }
    ));
}

// ---- richer fill-ins: multiline, pickdate, optional sections -------------------------

fn render_answered(src: &str, pairs: &[(&str, &str)]) -> Rendered {
    let given = answers(pairs);
    let ctx = RenderContext::new(now(), &given);
    Template::parse(src).unwrap().render(&ctx)
}

fn kind_of(src: &str) -> PromptKind {
    Template::parse(src).unwrap().prompts().remove(0).kind
}

#[test]
fn multiline_answers_keep_their_newlines() {
    let out = render_answered("Notes:\n{multiline:Body}", &[("Body", "one\ntwo\r\nthree")]);
    assert_eq!(out.text, "Notes:\none\ntwo\r\nthree");
    assert_eq!(
        kind_of("{multiline:Body|hi}"),
        PromptKind::Multiline {
            default: Some("hi".to_owned())
        }
    );
    assert_eq!(render("{multiline:Body|hi}"), "hi");
    assert_eq!(render("{multiline:Body}"), "");
}

#[test]
fn a_multiline_and_a_field_of_one_name_conflict() {
    let e = parse_err("{field:A}{multiline:A}");
    assert_eq!(
        e.kind,
        TemplateErrorKind::ConflictingPrompt { name: "A".into() }
    );
    // Same kind merges, first default wins.
    let t = Template::parse("{multiline:A}{multiline:A|x}").unwrap();
    assert_eq!(t.prompts().len(), 1);
    assert_eq!(render("{multiline:A}{multiline:A|x}"), "xx");
}

#[test]
fn the_word_format_from_the_help_list_means_no_format() {
    // The editor's chips once inserted `{pickdate:Name|FORMAT}` and `{datetime:FORMAT}` as written.
    assert_eq!(render("{pickdate:When|FORMAT}"), render("{pickdate:When}"));
    assert_eq!(render("{datetime:FORMAT}"), render("{datetime}"));
}

#[test]
fn pickdate_defaults_to_today_in_format() {
    assert_eq!(render("{pickdate:When|%d %B %Y}"), "17 October 2026");
    assert_eq!(render("{pickdate:When}"), "2026-10-17");
    let out = render_with("{pickdate:When}", |c| {
        c.with_locale(Locale::for_tag("en-US"))
    });
    assert_eq!(out.text, "10/17/2026");
    // Today follows the zone: +10h is already the 18th.
    let out = render_with("{pickdate:When|%F}", |c| {
        c.with_tz(TimeZone::fixed(jiff::tz::offset(10)))
    });
    assert_eq!(out.text, "2026-10-18");
}

#[test]
fn a_typed_pickdate_is_formatted() {
    let out = render_answered("{pickdate:When|%A %e %b %Y}", &[("When", " 2027-02-28 ")]);
    assert_eq!(out.text, "Sunday 28 Feb 2027");
    // Blank means unanswered: today.
    assert_eq!(
        render_answered("{pickdate:When|%F}", &[("When", " ")]).text,
        "2026-10-17"
    );
    // Not a real day renders nothing rather than a wrong date.
    for bad in ["2027-02-30", "tomorrow", "2027-13-01", "27", "1/2"] {
        assert_eq!(
            render_answered("[{pickdate:When}]", &[("When", bad)]).text,
            "[]",
            "{bad}"
        );
        assert!(parse_pick_date(bad, DateStyle::ISO).is_none(), "{bad}");
    }
    assert!(parse_pick_date("2028-02-29", DateStyle::ISO).is_some());
    assert_eq!(
        today_text(&RenderContext::new(now(), &NO_ANSWERS)),
        "2026-10-17"
    );
}

#[test]
fn a_bad_pickdate_format_is_an_error_at_its_place() {
    for src in [
        "x {pickdate:When|%Q}",
        "{ pickdate : When |%Q}",
        "{pickdate:Whén\u{3000}|%Q}",
        "{pickdate:日本語 |é%Q}",
    ] {
        let e = parse_err(src);
        assert_eq!(
            e.kind,
            TemplateErrorKind::UnknownFormatSpecifier { specifier: 'Q' }
        );
        assert!(src.is_char_boundary(e.span.start) && src.is_char_boundary(e.span.end));
        assert_eq!(&src[e.span.clone()], "%Q", "{src}");
    }
    assert_eq!(
        parse_err("{pickdate}").kind,
        TemplateErrorKind::MissingArgument {
            placeholder: "pickdate"
        }
    );
    assert_eq!(
        parse_err("{pickdate:|%F}").kind,
        TemplateErrorKind::EmptyName
    );
}

#[test]
fn one_date_name_can_be_used_with_different_formats() {
    let src = "{pickdate:A|%F} {pickdate:A} {pickdate:A|%d.%m.%y}";
    let t = Template::parse(src).unwrap();
    assert_eq!(t.prompts().len(), 1);
    assert_eq!(
        render_answered(src, &[("A", "2027-02-03")]).text,
        "2027-02-03 2027-02-03 03.02.27"
    );
    assert_eq!(
        parse_err("{field:A}{pickdate:A}").kind,
        TemplateErrorKind::ConflictingPrompt { name: "A".into() }
    );
}

#[test]
fn the_format_keeps_its_spaces() {
    assert_eq!(render("{pickdate:A| %F }"), " 2026-10-17 ");
}

#[test]
fn a_date_that_cannot_be_shown_is_not_accepted() {
    assert!(parse_pick_date("9999-12-31", DateStyle::ISO).is_none());
    assert_eq!(
        render_answered("[{pickdate:A}]", &[("A", "9999-12-31")]).text,
        "[]"
    );
    for d in ["9999-12-30", "0001-01-01", "2027-03-14"] {
        assert!(parse_pick_date(d, DateStyle::ISO).is_some(), "{d}");
        assert!(
            !render_answered("{pickdate:A|%F}", &[("A", d)])
                .text
                .is_empty(),
            "{d}"
        );
    }
}

#[test]
fn an_unanswered_pickdate_is_the_start_of_today_in_the_zone() {
    let out = render_with("{pickdate:A|%F %H:%M}", |c| {
        c.with_tz(TimeZone::fixed(jiff::tz::offset(-12)))
    });
    assert_eq!(out.text, "2026-10-17 00:00");
}

#[test]
fn an_unticked_section_renders_nothing() {
    let src = "Hi{optional:Sig}\n-- Bob{/optional}.";
    assert_eq!(render(src), "Hi.");
    assert_eq!(render_answered(src, &[("Sig", "false")]).text, "Hi.");
    assert_eq!(render_answered(src, &[("Sig", "")]).text, "Hi.");
    assert_eq!(render_answered(src, &[("Sig", "true")]).text, "Hi\n-- Bob.");
    assert_eq!(
        Template::parse(src).unwrap().prompts(),
        vec![Prompt {
            name: "Sig".into(),
            kind: PromptKind::Toggle
        }]
    );
}

#[test]
fn sections_do_not_nest() {
    let src = "{optional:A}{optional:B}x{/optional}{/optional}";
    let e = parse_err(src);
    assert_eq!(e.kind, TemplateErrorKind::NestedSection);
    assert_eq!(&src[e.span], "{optional:B}");
    // Two in a row are fine.
    assert_eq!(
        render_answered(
            "{optional:A}a{/optional}{optional:B}b{/optional}",
            &[("A", "true"), ("B", "true")]
        )
        .text,
        "ab"
    );
}

#[test]
fn an_unclosed_section_is_an_error() {
    let src = "text {optional:A}never closed";
    let e = parse_err(src);
    assert_eq!(e.kind, TemplateErrorKind::UnclosedSection);
    assert_eq!(&src[e.span], "{optional:A}");
    assert_eq!(
        parse_err("a{/optional}").kind,
        TemplateErrorKind::UnmatchedSectionEnd
    );
    assert_eq!(
        parse_err("{optional}x{/optional}").kind,
        TemplateErrorKind::MissingArgument {
            placeholder: "optional"
        }
    );
    assert_eq!(
        parse_err("{optional:A|b}x{/optional}").kind,
        TemplateErrorKind::TooManyParts
    );
}

#[test]
fn a_cursor_in_an_unticked_section_is_ignored() {
    let src = "ab{optional:A}[{cursor}]{/optional}cd";
    assert_eq!(render_answered(src, &[]).cursor_from_end, None);
    assert_eq!(render_answered(src, &[]).text, "abcd");
    let on = render_answered(src, &[("A", "true")]);
    assert_eq!(on.text, "ab[]cd");
    assert_eq!(on.cursor_from_end, Some(3));
    // Only one cursor in the whole template, inside or out.
    assert_eq!(
        parse_err("{cursor}{optional:A}{cursor}{/optional}").kind,
        TemplateErrorKind::DuplicateCursor
    );
}

#[test]
fn a_cursor_outside_survives_an_unticked_section() {
    let out = render_answered("a{optional:A}zz{/optional}{cursor}b", &[]);
    assert_eq!((out.text.as_str(), out.cursor_from_end), ("ab", Some(1)));
}

#[test]
fn a_section_can_hold_fields_and_a_name_can_be_reused_across_it() {
    let src = "{field:Who}{optional:Extra}, {field:Who} again {field:What|x}{/optional}";
    let t = Template::parse(src).unwrap();
    let names: Vec<String> = t.prompts().into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["Who", "Extra", "What"]);
    assert_eq!(render_answered(src, &[("Who", "Ann")]).text, "Ann");
    assert_eq!(
        render_answered(src, &[("Who", "Ann"), ("Extra", "true")]).text,
        "Ann, Ann again x"
    );
    // The toggle's name cannot also be a field.
    assert_eq!(
        parse_err("{field:A}{optional:A}x{/optional}").kind,
        TemplateErrorKind::ConflictingPrompt { name: "A".into() }
    );
    // Two sections of one name share one tick box.
    let two = "{optional:A}1{/optional}-{optional:A}2{/optional}";
    assert_eq!(Template::parse(two).unwrap().prompts().len(), 1);
    assert_eq!(render_answered(two, &[("A", "true")]).text, "1-2");
}

#[test]
fn braces_around_and_in_sections_are_escaped_as_before() {
    let src = "{{{optional:A}{{x}}{/optional}}}";
    assert_eq!(render_answered(src, &[]).text, "{}");
    assert_eq!(render_answered(src, &[("A", "true")]).text, "{{x}}");
    assert_eq!(escape("{optional:A}"), "{{optional:A}}");
    assert_eq!(
        render(&escape("{optional:A}x{/optional}")),
        "{optional:A}x{/optional}"
    );
}

#[test]
fn uuids_stay_aligned_when_a_section_is_unticked() {
    let ids = [[1u8; 16], [2u8; 16], [3u8; 16]];
    let src = "{uuid}{optional:A}{uuid}{/optional}{uuid}";
    let t = Template::parse(src).unwrap();
    assert_eq!(t.uuid_count(), 3);
    let given = answers(&[]);
    let off = t.render(&RenderContext::new(now(), &given).with_uuids(&ids));
    let id = |b: u8| {
        uuid::Builder::from_random_bytes([b; 16])
            .into_uuid()
            .to_string()
    };
    assert_eq!(off.text, format!("{}{}", id(1), id(3)));
}

#[test]
fn clipboard_inside_a_section_is_still_noticed() {
    assert!(
        Template::parse("{optional:A}{clipboard}{/optional}")
            .unwrap()
            .uses_clipboard()
    );
}

#[test]
fn the_new_prompts_count_toward_the_limit() {
    for src in ["{multiline:A}", "{pickdate:A}", "{optional:A}x{/optional}"] {
        let t = Template::parse(src).unwrap();
        assert_eq!(t.prompts().len(), 1, "{src}");
    }
    let mut src = String::new();
    for i in 0..MAX_PROMPTS {
        let _ = std::fmt::Write::write_fmt(&mut src, format_args!("{{field:F{i}}}"));
    }
    assert!(Template::parse(&src).is_ok());
    for extra in ["{multiline:X}", "{pickdate:X}", "{optional:X}y{/optional}"] {
        let e = parse_err(&format!("{src}{extra}"));
        assert_eq!(
            e.kind,
            TemplateErrorKind::TooManyPrompts { max: MAX_PROMPTS }
        );
    }
}

#[test]
fn misspelled_new_keywords_get_a_hint() {
    let e = parse_err("{multline:A}");
    assert!(matches!(
        e.kind,
        TemplateErrorKind::Unknown {
            suggestion: Some("multiline"),
            ..
        }
    ));
}

// ---- typed numbers (round 6, row 34) -------------------------------------------------

fn sum_in(locale: Locale, typed: &str) -> (String, String) {
    let given = answers(&[("Qty", typed)]);
    let ctx = RenderContext::new(now(), &given).with_locale(locale);
    let template = Template::parse("{number:Qty}|{calc:Qty*2|2}").unwrap();
    let text = template.render(&ctx).text;
    let (shown, sum) = text.split_once('|').unwrap();
    (shown.to_owned(), sum.to_owned())
}

/// A number with thousands separators is that number in the user's format, never "1".
#[test]
fn a_grouped_number_is_read_by_the_users_format() {
    let cases = [
        ("en", "1,000", "1,000", "2000.00"),
        ("en", "1,000.5", "1,000.5", "2001.00"),
        ("en", "1 000", "1 000", "2000.00"),
        ("en", "1.000", "1.000", "2.00"),
        ("en", "1,5", "1.5", "3.00"),
        ("en", "1.5", "1.5", "3.00"),
        ("en-IN", "12,34,567", "12,34,567", "2469134.00"),
        ("en-IN", "1,234,567", "1,234,567", "2469134.00"),
        ("de", "1.000", "1.000", "2000,00"),
        ("de", "1,000", "1,000", "2,00"),
        ("de", "1.000,5", "1.000,5", "2001,00"),
        ("de", "1,000.5", "1.000,5", "2001,00"),
        ("de", "1,5", "1,5", "3,00"),
        ("de", "1.5", "1,5", "3,00"),
        ("es", "1.000", "1.000", "2000,00"),
        ("pt-BR", "1.000", "1.000", "2000,00"),
        ("fr", "1 000", "1 000", "2000,00"),
        ("fr", "1\u{202f}000,5", "1\u{202f}000,5", "2001,00"),
        ("fr", "1,000", "1,000", "2,00"),
        ("ja", "1,000", "1,000", "2000.00"),
        ("zh-Hans", "1,000", "1,000", "2000.00"),
    ];
    for (tag, typed, shown, sum) in cases {
        let got = sum_in(Locale::for_tag(tag), typed);
        assert_eq!(got, (shown.to_owned(), sum.to_owned()), "{tag}: {typed:?}");
    }
}

/// A number that cannot be read for sure never becomes a sum.
#[test]
fn an_unclear_number_never_makes_a_sum() {
    let cases = [
        ("fr", "1.000"),
        ("en", "12,34,567"),
        ("en", "1,00,000"),
        ("en", "1 00"),
        ("de", "1.00.000"),
    ];
    for (tag, typed) in cases {
        let (_, sum) = sum_in(Locale::for_tag(tag), typed);
        assert_eq!(sum, "#NUM!", "{tag}: {typed:?}");
    }
}

/// The Windows number format, not the interface language, decides.
#[test]
fn the_regional_number_format_overrides_the_language() {
    let english_dot_groups =
        Locale::for_tag("en").with_number_format(Some(","), Some("."), Some("3;0"));
    assert_eq!(sum_in(english_dot_groups, "1.000").1, "2000,00");
    assert_eq!(sum_in(english_dot_groups, "1,000").1, "2,00");
    let swiss = Locale::for_tag("de").with_number_format(Some("."), Some("\u{2019}"), None);
    assert_eq!(sum_in(swiss, "1\u{2019}000.5").1, "2001.00");
    assert_eq!(sum_in(swiss, "1'000").1, "2000.00");
    assert_eq!(sum_in(swiss, "1,000").1, "#NUM!");
    let spaced = Locale::for_tag("en").with_number_format(Some("."), Some("\u{a0}"), None);
    assert_eq!(sum_in(spaced, "1,000").1, "#NUM!");
    let indian = Locale::for_tag("en").with_number_format(Some("."), Some(","), Some("3;2;0"));
    assert_eq!(sum_in(indian, "12,34,567").1, "2469134.00");
    let missing = Locale::for_tag("de").with_number_format(None, None, None);
    assert_eq!(missing, Locale::for_tag("de"));
}

/// A sum of money lands on the cent an invoice (or a spreadsheet) has: half a cent goes up.
#[test]
fn a_sum_rounds_half_a_cent_up() {
    let template = Template::parse("{number:Price}|{number:Rate}|{calc:Price*Rate/100|2}").unwrap();
    let mut wrong = Vec::new();
    for (price, rate, want) in [
        ("2.50", "5", "0.13"),
        ("1.05", "10", "0.11"),
        ("1.50", "19", "0.29"),
        ("20.00", "20", "4.00"),
        ("-2.50", "5", "-0.13"),
        ("1,000.50", "1", "10.01"),
        ("1,234,567.50", "1", "12345.68"),
    ] {
        let given = answers(&[("Price", price), ("Rate", rate)]);
        let text = template.render(&RenderContext::new(now(), &given)).text;
        let got = text.rsplit('|').next().unwrap_or_default().to_owned();
        if got != want {
            wrong.push(format!("{rate} % of {price}: {got}, not {want}"));
        }
    }
    assert_eq!(wrong, Vec::<String>::new(), "rounded to the cent");
}

#[test]
fn a_choose_starts_with_nothing_chosen() {
    let src = "Day: {choose:Day|Friday|b}.";
    let choice = |default| PromptKind::Choice {
        options: vec!["Friday".into(), "b".into()],
        default,
    };
    assert_eq!(kind_of(src), choice(None));
    assert_eq!(render(src), "Day: .");
    assert_eq!(render_answered(src, &[("Day", "b")]).text, "Day: b.");
    let gaps = std::collections::BTreeSet::from(["Day".to_owned()]);
    let marked = Template::parse(src)
        .unwrap()
        .render(&RenderContext::new(now(), &NO_ANSWERS).with_gaps(&gaps));
    assert_eq!(marked.text, "Day: \u{2039}Day\u{203a}.");
    // A star still says where to start, and `choice` without one still starts on the first option.
    assert_eq!(kind_of("{choose:Day|Friday|*b}"), choice(Some(1)));
    assert_eq!(kind_of("{choice:Day|Friday|b}"), choice(Some(0)));
    // One question written both ways starts where the `choice` says.
    assert_eq!(
        kind_of("{choose:Day|Friday|b} {choice:Day|Friday|b}"),
        choice(Some(0))
    );
}

#[test]
fn a_placeholder_with_no_options_is_told_of_its_own_form() {
    for (source, form) in [
        ("{choose:Day}", "{choose:Name|a|b}"),
        ("{choice:Day}", "{choice:Name|a|b}"),
    ] {
        let words = parse_err(source).kind.to_string();
        assert!(words.contains(form), "{source}: {words}");
    }
}
