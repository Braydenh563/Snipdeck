//! The default format of a bare `{date}`, `{time}` and `{datetime}` (Settings > Typing, SPEC
//! 5.4a): the Windows regional format, one of a few named layouts, or the user's own pattern in
//! the placeholder format specifiers. The pure engine in `snipdeck-core` does the writing; this
//! file holds the choices, what is stored, and the preview each choice shows.

use serde::{Deserialize, Serialize};
use snipdeck_core::Timestamp;
use snipdeck_core::template::{
    FormatProblem, Lang, Locale, MomentFormats, RenderContext, Template, TimeZone, check_format,
};
use std::collections::BTreeMap;

/// Which placeholder a format is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MomentKind {
    /// `{date}`.
    Date,
    /// `{time}`.
    Time,
    /// `{datetime}`.
    DateTime,
}

impl MomentKind {
    /// Every kind, in the order Settings lists them.
    pub const ALL: [Self; 3] = [Self::Date, Self::Time, Self::DateTime];

    /// The choices Settings offers for this placeholder, in the order it lists them; the first is
    /// Windows regional and the last is Custom.
    #[must_use]
    pub const fn choices(self) -> &'static [MomentChoice] {
        match self {
            Self::Date | Self::DateTime => &[
                MomentChoice::Regional,
                MomentChoice::Iso,
                MomentChoice::DayMonthYear,
                MomentChoice::MonthDayYear,
                MomentChoice::Long,
                MomentChoice::Custom,
            ],
            Self::Time => &[
                MomentChoice::Regional,
                MomentChoice::Iso,
                MomentChoice::TwelveHour,
                MomentChoice::Custom,
            ],
        }
    }

    /// The placeholder as the template writes it.
    #[must_use]
    pub const fn placeholder(self) -> &'static str {
        match self {
            Self::Date => "{date}",
            Self::Time => "{time}",
            Self::DateTime => "{datetime}",
        }
    }

    /// The pattern a new Custom starts from when the choice before it has none.
    const fn starter(self) -> &'static str {
        match self {
            Self::Date => "%Y-%m-%d",
            Self::Time => "%H:%M",
            Self::DateTime => "%Y-%m-%d %H:%M",
        }
    }
}

/// One way to write a date, a time or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MomentChoice {
    /// The PC's regional short format (the UI language's table where Windows does not say).
    #[default]
    Regional,
    /// `2026-12-09`, `14:05`, `2026-12-09 14:05`.
    Iso,
    /// `09/12/2026`.
    DayMonthYear,
    /// `12/09/2026`.
    MonthDayYear,
    /// `9 December 2026`.
    Long,
    /// `2:05 PM` (a time only).
    TwelveHour,
    /// The user's own pattern.
    Custom,
}

impl MomentChoice {
    /// The pattern this choice writes for `kind` in `lang` (Long and 12-hour are laid out the way
    /// each language writes them); `None` for Regional (the locale writes it), for Custom (the
    /// pattern is the user's) and for a choice that does not apply to `kind`.
    #[must_use]
    pub const fn pattern(self, kind: MomentKind, lang: Lang) -> Option<&'static str> {
        match (kind, self) {
            (MomentKind::Date, Self::Iso) => Some("%Y-%m-%d"),
            (MomentKind::Date, Self::DayMonthYear) => Some("%d/%m/%Y"),
            (MomentKind::Date, Self::MonthDayYear) => Some("%m/%d/%Y"),
            (MomentKind::Date, Self::Long) => Some(long_date(lang)),
            (MomentKind::Time, Self::Iso) => Some("%H:%M"),
            (MomentKind::Time, Self::TwelveHour) => Some(match lang {
                // The word for before and after noon leads.
                Lang::Ja | Lang::Zh => "%p%-I:%M",
                _ => "%-I:%M %p",
            }),
            (MomentKind::DateTime, Self::Iso) => Some("%Y-%m-%d %H:%M"),
            (MomentKind::DateTime, Self::DayMonthYear) => Some("%d/%m/%Y %H:%M"),
            (MomentKind::DateTime, Self::MonthDayYear) => Some("%m/%d/%Y %H:%M"),
            (MomentKind::DateTime, Self::Long) => Some(match lang {
                Lang::En | Lang::Fr => "%-d %B %Y %H:%M",
                Lang::De => "%-d. %B %Y %H:%M",
                Lang::Es | Lang::Pt => "%-d de %B de %Y %H:%M",
                Lang::Ja | Lang::Zh => "%Y年%-m月%-d日 %H:%M",
            }),
            _ => None,
        }
    }
}

/// The "Long" date of `lang`.
const fn long_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En | Lang::Fr => "%-d %B %Y",
        Lang::De => "%-d. %B %Y",
        Lang::Es | Lang::Pt => "%-d de %B de %Y",
        Lang::Ja | Lang::Zh => "%Y年%-m月%-d日",
    }
}

/// The moment Settings writes its previews with: 31 January 2026, 14:05 in `tz`. A day above 12
/// (so Day first and Month first never read alike) and an afternoon.
#[must_use]
pub fn sample(tz: &TimeZone) -> Timestamp {
    jiff::civil::date(2026, 1, 31)
        .at(14, 5, 0, 0)
        .to_zoned(tz.clone())
        .map_or(Timestamp::UNIX_EPOCH, |z| z.timestamp())
}

/// What is stored for one placeholder: the choice, and the pattern kept for Custom (kept while
/// another choice is on, so choosing Custom again finds it).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MomentFormat {
    /// The choice in force.
    pub choice: MomentChoice,
    /// The user's pattern. Only a pattern [`check_format`] accepts is ever stored.
    pub custom: String,
}

impl MomentFormat {
    /// The pattern a bare placeholder of `kind` is written with; `None` means the locale decides.
    #[must_use]
    pub fn pattern(&self, kind: MomentKind, lang: Lang) -> Option<String> {
        match self.choice {
            MomentChoice::Custom => check_format(&self.custom)
                .is_ok()
                .then(|| self.custom.clone()),
            choice => choice.pattern(kind, lang).map(str::to_owned),
        }
    }

    /// The format after the user picked `choice` for `kind`. Custom starts from the pattern of the
    /// choice it replaces (or a plain ISO one) so the box is never empty; a choice that does not
    /// apply to `kind` leaves the format as it was.
    #[must_use]
    pub fn choose(&self, kind: MomentKind, choice: MomentChoice, lang: Lang) -> Self {
        if !kind.choices().contains(&choice) {
            return self.clone();
        }
        let mut next = self.clone();
        next.choice = choice;
        if choice == MomentChoice::Custom && check_format(&next.custom).is_err() {
            next.custom = self
                .pattern(kind, lang)
                .unwrap_or_else(|| kind.starter().to_owned());
        }
        next
    }

    /// The format with `text` as its Custom pattern and Custom chosen.
    ///
    /// # Errors
    ///
    /// What is wrong with `text`; the format is then unchanged (the caller keeps the old one).
    pub fn with_custom(&self, text: &str) -> Result<Self, FormatProblem> {
        check_format(text)?;
        Ok(Self {
            choice: MomentChoice::Custom,
            custom: text.to_owned(),
        })
    }

    /// Repairs a hand-edited value: a choice `kind` does not offer, or a Custom pattern that is
    /// no good, becomes Windows regional; a Custom pattern that is no good is dropped.
    pub fn sanitize(&mut self, kind: MomentKind) {
        if !kind.choices().contains(&self.choice) {
            self.choice = MomentChoice::Regional;
        }
        if check_format(&self.custom).is_err() {
            self.custom.clear();
            if self.choice == MomentChoice::Custom {
                self.choice = MomentChoice::Regional;
            }
        }
    }
}

/// The three formats as the template engine takes them.
#[must_use]
pub fn moment_formats(
    date: &MomentFormat,
    time: &MomentFormat,
    datetime: &MomentFormat,
    lang: Lang,
) -> MomentFormats {
    MomentFormats::new(
        date.pattern(MomentKind::Date, lang).as_deref(),
        time.pattern(MomentKind::Time, lang).as_deref(),
        datetime.pattern(MomentKind::DateTime, lang).as_deref(),
    )
}

/// What a bare placeholder of `kind` writes at `now` in `tz` when `format` is the setting: the
/// preview Settings shows beside each choice. `now` is passed in (the app's clock, a fixed one in
/// tests); Regional shows what `locale` writes.
#[must_use]
pub fn preview(
    kind: MomentKind,
    format: &MomentFormat,
    now: Timestamp,
    tz: &TimeZone,
    locale: Locale,
) -> String {
    let answers = BTreeMap::new();
    let pattern = format.pattern(kind, locale.lang);
    let formats = match kind {
        MomentKind::Date => MomentFormats::new(pattern.as_deref(), None, None),
        MomentKind::Time => MomentFormats::new(None, pattern.as_deref(), None),
        MomentKind::DateTime => MomentFormats::new(None, None, pattern.as_deref()),
    };
    let ctx = RenderContext::new(now, &answers)
        .with_tz(tz.clone())
        .with_locale(locale)
        .with_moment_formats(formats);
    Template::parse(kind.placeholder()).map_or_else(|_| String::new(), |t| t.render(&ctx).text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-09 14:05:09 UTC, a Wednesday: the fixed clock of every test here.
    fn now() -> Timestamp {
        "2026-12-09T14:05:09Z".parse().unwrap()
    }

    fn en_us() -> Locale {
        Locale::for_tag("en-US")
    }

    fn show(kind: MomentKind, format: &MomentFormat) -> String {
        preview(kind, format, now(), &TimeZone::UTC, en_us())
    }

    fn of(choice: MomentChoice) -> MomentFormat {
        MomentFormat {
            choice,
            custom: String::new(),
        }
    }

    #[test]
    fn windows_regional_is_the_default_and_writes_the_locale() {
        let default = MomentFormat::default();
        assert_eq!(default.choice, MomentChoice::Regional);
        assert_eq!(show(MomentKind::Date, &default), "12/09/2026");
        assert_eq!(show(MomentKind::Time, &default), "2:05 PM");
        assert_eq!(show(MomentKind::DateTime, &default), "12/09/2026 2:05 PM");
        let de = preview(
            MomentKind::Date,
            &default,
            now(),
            &TimeZone::UTC,
            Locale::for_tag("de"),
        );
        assert_eq!(de, "09.12.2026");
    }

    #[test]
    fn every_date_choice_previews_as_the_owner_listed() {
        let cases = [
            (MomentChoice::Iso, "2026-12-09"),
            (MomentChoice::DayMonthYear, "09/12/2026"),
            (MomentChoice::MonthDayYear, "12/09/2026"),
            (MomentChoice::Long, "9 December 2026"),
        ];
        for (choice, expect) in cases {
            assert_eq!(show(MomentKind::Date, &of(choice)), expect, "{choice:?}");
        }
    }

    #[test]
    fn long_and_twelve_hour_are_laid_out_the_way_each_language_writes_them() {
        let cases = [
            ("en-US", "31 January 2026", "2:05 PM"),
            ("de", "31. Januar 2026", "2:05 PM"),
            ("es", "31 de enero de 2026", "2:05 PM"),
            ("fr", "31 janvier 2026", "2:05 PM"),
            ("pt-BR", "31 de janeiro de 2026", "2:05 PM"),
            ("ja", "2026年1月31日", "午後2:05"),
            ("zh-Hans", "2026年1月31日", "下午2:05"),
        ];
        for (tag, date, time) in cases {
            let locale = Locale::for_tag(tag);
            let at = sample(&TimeZone::UTC);
            let long = |kind, choice| preview(kind, &of(choice), at, &TimeZone::UTC, locale);
            assert_eq!(long(MomentKind::Date, MomentChoice::Long), date, "{tag}");
            assert_eq!(
                long(MomentKind::DateTime, MomentChoice::Long),
                format!("{date} 14:05"),
                "{tag}"
            );
            assert_eq!(
                long(MomentKind::Time, MomentChoice::TwelveHour),
                time,
                "{tag}"
            );
        }
    }

    #[test]
    fn the_sample_moment_tells_day_first_from_month_first_on_any_day() {
        let at = sample(&TimeZone::UTC);
        let write = |choice| preview(MomentKind::Date, &of(choice), at, &TimeZone::UTC, en_us());
        assert_eq!(write(MomentChoice::DayMonthYear), "31/01/2026");
        assert_eq!(write(MomentChoice::MonthDayYear), "01/31/2026");
    }

    #[test]
    fn every_time_choice_previews() {
        assert_eq!(show(MomentKind::Time, &of(MomentChoice::Iso)), "14:05");
        assert_eq!(
            show(MomentKind::Time, &of(MomentChoice::TwelveHour)),
            "2:05 PM"
        );
    }

    #[test]
    fn every_datetime_choice_previews() {
        let cases = [
            (MomentChoice::Iso, "2026-12-09 14:05"),
            (MomentChoice::DayMonthYear, "09/12/2026 14:05"),
            (MomentChoice::MonthDayYear, "12/09/2026 14:05"),
            (MomentChoice::Long, "9 December 2026 14:05"),
        ];
        for (choice, expect) in cases {
            assert_eq!(
                show(MomentKind::DateTime, &of(choice)),
                expect,
                "{choice:?}"
            );
        }
    }

    #[test]
    fn a_choice_a_kind_does_not_offer_writes_nothing_special() {
        // The Settings list never offers it, and a stored one is repaired, but the engine side
        // still falls back to the locale rather than writing nonsense.
        assert_eq!(
            MomentChoice::TwelveHour.pattern(MomentKind::Date, Lang::En),
            None
        );
        assert_eq!(MomentChoice::Long.pattern(MomentKind::Time, Lang::En), None);
        assert_eq!(
            show(MomentKind::Date, &of(MomentChoice::TwelveHour)),
            "12/09/2026"
        );
    }

    #[test]
    fn a_custom_pattern_uses_the_placeholder_specifiers() {
        let format = MomentFormat::default()
            .with_custom("%A %-d %b, week %V")
            .unwrap();
        assert_eq!(format.choice, MomentChoice::Custom);
        assert_eq!(show(MomentKind::Date, &format), "Wednesday 9 Dec, week 50");
    }

    #[test]
    fn an_invalid_custom_pattern_is_refused_and_the_old_value_is_kept() {
        let old = MomentFormat::default().with_custom("%d.%m.%Y").unwrap();
        for (text, problem) in [
            ("%Q", FormatProblem::UnknownSpecifier('Q')),
            ("%Y-%", FormatProblem::TrailingPercent),
            ("", FormatProblem::Empty),
            ("   ", FormatProblem::Empty),
        ] {
            assert_eq!(old.with_custom(text), Err(problem), "{text:?}");
        }
        assert_eq!(old.custom, "%d.%m.%Y");
        assert_eq!(show(MomentKind::Date, &old), "09.12.2026");
    }

    #[test]
    fn choosing_custom_starts_from_the_choice_it_replaces() {
        let iso = of(MomentChoice::Iso);
        let custom = iso.choose(MomentKind::Date, MomentChoice::Custom, Lang::En);
        assert_eq!(custom.choice, MomentChoice::Custom);
        assert_eq!(custom.custom, "%Y-%m-%d");
        // From Windows regional there is no pattern to copy: a plain ISO one starts the box.
        let from_regional =
            MomentFormat::default().choose(MomentKind::Time, MomentChoice::Custom, Lang::En);
        assert_eq!(from_regional.custom, "%H:%M");
        assert_eq!(show(MomentKind::Time, &from_regional), "14:05");
    }

    #[test]
    fn a_custom_pattern_is_kept_while_another_choice_is_on() {
        let mut format = MomentFormat::default().with_custom("%d.%m.%y").unwrap();
        format = format.choose(MomentKind::Date, MomentChoice::Iso, Lang::En);
        assert_eq!(format.choice, MomentChoice::Iso);
        assert_eq!(format.custom, "%d.%m.%y");
        format = format.choose(MomentKind::Date, MomentChoice::Custom, Lang::En);
        assert_eq!(show(MomentKind::Date, &format), "09.12.26");
    }

    #[test]
    fn a_choice_the_kind_does_not_offer_is_ignored() {
        let iso = of(MomentChoice::Iso);
        assert_eq!(
            iso.choose(MomentKind::Date, MomentChoice::TwelveHour, Lang::En),
            iso
        );
        assert_eq!(
            iso.choose(MomentKind::Time, MomentChoice::Long, Lang::En),
            iso
        );
    }

    #[test]
    fn sanitize_repairs_a_hand_edited_value() {
        let mut bad_choice = of(MomentChoice::TwelveHour);
        bad_choice.sanitize(MomentKind::Date);
        assert_eq!(bad_choice.choice, MomentChoice::Regional);

        let mut bad_custom = MomentFormat {
            choice: MomentChoice::Custom,
            custom: "%Q".to_owned(),
        };
        bad_custom.sanitize(MomentKind::Date);
        assert_eq!(bad_custom, MomentFormat::default());

        let mut kept = MomentFormat {
            choice: MomentChoice::Iso,
            custom: "%Q".to_owned(),
        };
        kept.sanitize(MomentKind::Date);
        assert_eq!((kept.choice, kept.custom.as_str()), (MomentChoice::Iso, ""));

        let mut fine = MomentFormat::default().with_custom("%F").unwrap();
        let before = fine.clone();
        fine.sanitize(MomentKind::Date);
        assert_eq!(fine, before);
    }

    #[test]
    fn the_formats_reach_the_engine_for_each_placeholder() {
        let formats = moment_formats(
            &of(MomentChoice::DayMonthYear),
            &of(MomentChoice::Iso),
            &of(MomentChoice::Long),
            Lang::En,
        );
        let answers = BTreeMap::new();
        let ctx = RenderContext::new(now(), &answers)
            .with_locale(en_us())
            .with_moment_formats(formats);
        let text = Template::parse("{date}|{time}|{datetime}|{date:%Y}|{date+1d}")
            .unwrap()
            .render(&ctx)
            .text;
        assert_eq!(
            text,
            "09/12/2026|14:05|9 December 2026 14:05|2026|10/12/2026"
        );
    }

    #[test]
    fn the_choice_lists_start_with_regional_and_end_with_custom() {
        for kind in MomentKind::ALL {
            let list = kind.choices();
            assert_eq!(list.first(), Some(&MomentChoice::Regional));
            assert_eq!(list.last(), Some(&MomentChoice::Custom));
            for &choice in &list[1..list.len() - 1] {
                assert!(
                    choice.pattern(kind, Lang::En).is_some(),
                    "{kind:?} {choice:?}"
                );
            }
        }
    }

    #[test]
    fn a_stored_value_round_trips_and_a_bad_word_falls_back() {
        let format = MomentFormat::default().with_custom("%F").unwrap();
        let json = serde_json::to_string(&format).unwrap();
        assert_eq!(json, r#"{"choice":"custom","custom":"%F"}"#);
        assert_eq!(serde_json::from_str::<MomentFormat>(&json).unwrap(), format);
        assert_eq!(
            serde_json::from_str::<MomentFormat>(r#"{"choice":"iso"}"#).unwrap(),
            of(MomentChoice::Iso)
        );
        assert!(serde_json::from_str::<MomentFormat>(r#"{"choice":"weird"}"#).is_err());
    }
}
