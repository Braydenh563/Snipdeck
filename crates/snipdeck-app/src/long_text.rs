//! The text tools over a long text (SPEC 5.4). The editor shows one part of at most 16 KB; find, replace and the
//! whole-text changes work on all of them. Pure: the window binding passes the parts in and shows what comes back.

use std::ops::Range;

use snipdeck_core::text_tools::{self, FindOpts, Transform};

// Bytes handed to the text tools or copied to join the parts, counted in tests so that a step's work is
// asserted in bytes (exact, the same on every machine), not timed.
#[cfg(test)]
thread_local! {
    static WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Notes `bytes` of work (a no-op outside tests).
#[inline]
fn work(bytes: usize) {
    #[cfg(test)]
    WORK.with(|w| w.set(w.get() + bytes));
    #[cfg(not(test))]
    let _ = bytes;
}

fn count_matches(text: &str, needle: &str, opts: impl Into<FindOpts>) -> usize {
    work(text.len());
    text_tools::count_matches(text, needle, opts)
}

fn find_all(text: &str, needle: &str, opts: impl Into<FindOpts>) -> Vec<std::ops::Range<usize>> {
    work(text.len());
    text_tools::find_all(text, needle, opts)
}

/// The parts of a text, with part `shown` standing in as `text` (the field's content, newer than the part).
#[derive(Clone, Copy)]
pub struct View<'a> {
    /// The parts as stored.
    pub parts: &'a [String],
    /// The part the field shows.
    pub shown: usize,
    /// What the field holds now.
    pub text: &'a str,
}

impl<'a> View<'a> {
    /// The parts as they are, the one at `shown` being the field's text.
    pub fn of(parts: &'a [String], shown: usize) -> Self {
        Self {
            parts,
            shown,
            text: parts.get(shown).map_or("", String::as_str),
        }
    }

    fn part(&self, i: usize) -> &str {
        if i == self.shown {
            self.text
        } else {
            self.parts.get(i).map_or("", String::as_str)
        }
    }

    fn count(&self) -> usize {
        self.parts.len().max(1)
    }

    /// The whole text.
    pub fn join(&self) -> String {
        let whole: String = (0..self.count()).map(|i| self.part(i)).collect();
        work(whole.len());
        whole
    }

    /// Where the shown part starts in the whole text.
    fn base(&self) -> usize {
        (0..self.shown).map(|i| self.part(i).len()).sum()
    }
}

/// The number of the first line of part `shown`: 1 for the first part, then one more than the line breaks before it,
/// so the numbers go on across parts.
pub fn first_line(parts: &[String], shown: usize) -> usize {
    work(parts.iter().take(shown).map(String::len).sum());
    1 + parts
        .iter()
        .take(shown)
        .map(|p| p.bytes().filter(|&b| b == b'\n').count())
        .sum::<usize>()
}

/// Match counts of the parts as they were stored, so typing in one part counts again that part only.
#[derive(Default)]
pub struct CountCache {
    key: Option<(String, FindOpts, i32)>,
    parts: Vec<String>,
    per_part: Vec<usize>,
    across: Vec<usize>,
}

/// How many matches of `needle` start in the end of `a` and finish in the start of `b`.
fn across_count(a: &str, b: &str, needle: &str, opts: FindOpts) -> usize {
    // A lower-cased letter can be longer than the letter: four times the needle is room enough.
    let room = needle.len() * 4;
    let mut from = a.len().saturating_sub(room);
    while !a.is_char_boundary(from) {
        from += 1;
    }
    let mut to = room.min(b.len());
    while !b.is_char_boundary(to) {
        to -= 1;
    }
    let tail = &a[from..];
    let window = format!("{tail}{}", &b[..to]);
    find_all(&window, needle, opts)
        .iter()
        .filter(|m| m.start < tail.len() && m.end > tail.len())
        .count()
}

impl CountCache {
    /// How many times `needle` is in the whole text, whose part `shown` is `text` as typed. `rev` changes whenever
    /// the other parts do; `load` gives them then (not on every key press).
    pub fn count(
        &mut self,
        load: impl FnOnce() -> Vec<String>,
        shown: usize,
        text: &str,
        needle: &str,
        opts: impl Into<FindOpts>,
        rev: i32,
    ) -> usize {
        let opts = opts.into();
        if needle.is_empty() {
            return 0;
        }
        let key = (needle.to_owned(), opts, rev);
        if self.key.as_ref() != Some(&key) {
            self.parts = load();
            // A pattern is counted over the whole text below (a match can run over a part break by any length):
            // per-part counts would be a scan of the whole text nobody reads.
            (self.per_part, self.across) = if opts.regex {
                (Vec::new(), Vec::new())
            } else {
                (
                    self.parts
                        .iter()
                        .map(|p| count_matches(p, needle, opts))
                        .collect(),
                    self.parts
                        .windows(2)
                        .map(|w| across_count(&w[0], &w[1], needle, opts))
                        .collect(),
                )
            };
            self.key = Some(key);
        }
        if self.parts.len() <= 1 {
            return count_matches(text, needle, opts);
        }
        if opts.regex {
            // A pattern can match over a part break by any length: count the whole text, parts as typed.
            let v = View {
                parts: &self.parts,
                shown,
                text,
            };
            return count_matches(&v.join(), needle, opts);
        }
        let v = View {
            parts: &self.parts,
            shown,
            text,
        };
        let mut total = 0;
        for (i, kept) in self.per_part.iter().enumerate().take(v.parts.len()) {
            total += if i == shown {
                count_matches(text, needle, opts)
            } else {
                *kept
            };
        }
        for (b, kept) in self.across.iter().enumerate() {
            total += if b == shown || b + 1 == shown {
                across_count(v.part(b), v.part(b + 1), needle, opts)
            } else {
                *kept
            };
        }
        total
    }
}

/// The match after (`forward`) or before the selection `sel` of the shown part, wrapping round the whole text: the
/// part it starts in and where it lies in that part (cut at the part's end when it runs on into the next).
pub fn step(
    v: &View<'_>,
    needle: &str,
    opts: impl Into<FindOpts>,
    sel: Range<usize>,
    forward: bool,
) -> Option<(usize, Range<usize>)> {
    let whole = v.join();
    let found = find_all(&whole, needle, opts);
    let base = v.base();
    let (from, to) = (base + sel.start, base + sel.end);
    let hit = if forward {
        found.iter().find(|m| m.start >= to).or(found.first())
    } else {
        found.iter().rev().find(|m| m.end <= from).or(found.last())
    }?;
    let mut start = 0;
    for i in 0..v.count() {
        let end = start + v.part(i).len();
        if hit.start < end || i + 1 == v.count() {
            return Some((i, hit.start - start..hit.end.min(end) - start));
        }
        start = end;
    }
    None
}

/// Which match of the whole text (1 first) starts at `from` in the shown part; 0 when none does.
#[must_use]
pub fn position(v: &View<'_>, needle: &str, opts: impl Into<FindOpts>, from: usize) -> usize {
    let at = v.base() + from;
    find_all(&v.join(), needle, opts)
        .iter()
        .position(|m| m.start == at)
        .map_or(0, |i| i + 1)
}

/// The whole text after Replace on the match at the selection start or after it (wrapping), and where the
/// replacement ends as the part it is in and the offset there (so the caller can select the next match).
pub fn replace_one(
    v: &View<'_>,
    needle: &str,
    with: &str,
    opts: impl Into<FindOpts>,
    from: usize,
) -> Option<(Vec<String>, usize)> {
    let whole = v.join();
    let (changed, end) = text_tools::replace_one(&whole, needle, with, opts, v.base() + from)?;
    Some((crate::item_editor::split_parts(&changed), end))
}

/// The part and the offset in it of byte `at` of the whole text (the end of the last part when it is past it).
#[must_use]
pub fn locate(parts: &[String], at: usize) -> (usize, usize) {
    let mut start = 0;
    for (i, p) in parts.iter().enumerate() {
        if at < start + p.len() || i + 1 == parts.len() {
            return (i, (at - start).min(p.len()));
        }
        start += p.len();
    }
    (0, 0)
}

/// The parts after `change` of the whole text, cut again at line ends; `None` when it changed nothing.
fn recut(v: &View<'_>, change: impl FnOnce(&str) -> String) -> Option<Vec<String>> {
    let whole = v.join();
    // The tool reads the whole text once more.
    work(whole.len());
    let changed = change(&whole);
    (changed != whole).then(|| crate::item_editor::split_parts(&changed))
}

/// The whole text after a tool.
pub fn transform(v: &View<'_>, tool: Transform) -> Option<Vec<String>> {
    recut(v, |t| tool.apply(t))
}

/// The whole text after Replace all.
pub fn replace_all(
    v: &View<'_>,
    needle: &str,
    with: &str,
    opts: impl Into<FindOpts>,
) -> Option<Vec<String>> {
    let opts = opts.into();
    recut(v, |t| text_tools::replace_all(t, needle, with, opts).0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn parts(of: &[&str]) -> Vec<String> {
        of.iter().map(|s| (*s).to_owned()).collect()
    }

    fn view(p: &[String], shown: usize) -> View<'_> {
        View {
            parts: p,
            shown,
            text: &p[shown],
        }
    }

    #[test]
    fn lines_go_on_across_parts() {
        let p = parts(&["a\nb\n", "c\nd\ne\n", "f"]);
        assert_eq!(first_line(&p, 0), 1);
        assert_eq!(first_line(&p, 1), 3);
        assert_eq!(first_line(&p, 2), 6);
    }

    #[test]
    fn the_count_is_for_the_whole_text_including_a_match_over_a_part_break() {
        let p = parts(&["Cat cat\nd", "og CAT\n\n", "\ncat"]);
        let mut c = CountCache::default();
        assert_eq!(c.count(|| p.clone(), 0, &p[0], "cat", false, 1), 4);
        assert_eq!(
            c.count(|| p.clone(), 1, &p[1], "cat", true, 1),
            2,
            "cat in parts 1 and 3"
        );
        assert_eq!(
            c.count(|| p.clone(), 1, &p[1], "\n\n", true, 2),
            1,
            "three line breaks hold one pair"
        );
        assert_eq!(
            c.count(|| p.clone(), 1, &p[1], "\n\n\n", true, 3),
            1,
            "one over the break"
        );
        assert_eq!(c.count(|| p.clone(), 1, &p[1], "d\nog", true, 3), 0);
        assert_eq!(c.count(|| p.clone(), 1, &p[1], "d\n", true, 4), 0);
        assert_eq!(c.count(|| p.clone(), 1, &p[1], "", true, 4), 0);
        // the shown part counts as typed, not as stored
        assert_eq!(
            c.count(|| p.clone(), 1, "cat cat cat", "cat", true, 5),
            1 + 3 + 1
        );
    }

    #[test]
    fn the_count_of_the_parts_is_the_count_of_the_whole() {
        let whole = "ab\nab ab\nAB\nxab\nab".repeat(1500);
        let p = crate::item_editor::split_parts(&format!("{whole}\n{whole}"));
        assert!(p.len() > 2);
        let mut c = CountCache::default();
        for case in [true, false] {
            for needle in ["ab", "b\na", "\n", "ab ab"] {
                let all = text_tools::count_matches(&p.concat(), needle, case);
                for shown in 0..p.len() {
                    assert_eq!(
                        c.count(|| p.clone(), shown, &p[shown], needle, case, 0),
                        all,
                        "{needle:?}"
                    );
                    c.key = None;
                }
            }
        }
    }

    #[test]
    fn a_pattern_is_counted_over_the_whole_text_and_replaced_with_its_groups() {
        let p = parts(&["a1 b2\nc", "3 d4\n"]);
        let re = FindOpts {
            regex: true,
            ..FindOpts::default()
        };
        let mut c = CountCache::default();
        assert_eq!(c.count(|| p.clone(), 0, &p[0], r"[a-z]\d", re, 1), 4);
        assert_eq!(
            c.count(|| p.clone(), 0, &p[0], r"[a-z]\n?\d", re, 2),
            4,
            "a match over the part break counts once"
        );
        let word = FindOpts {
            whole_word: true,
            ..FindOpts::default()
        };
        assert_eq!(c.count(|| p.clone(), 1, &p[1], "d4", word, 3), 1);
        let v = view(&p, 0);
        let changed = replace_all(&v, r"([a-z])(\d)", "$2$1", re).expect("changed");
        assert_eq!(changed.concat(), "1a 2b\n3c 4d\n");
    }

    #[test]
    fn next_and_previous_move_over_parts_and_wrap() {
        let p = parts(&["x cat\n", "cat y\n", "z", "cat"]);
        let at = |shown: usize, sel: Range<usize>, fwd: bool| {
            step(&view(&p, shown), "cat", true, sel, fwd)
        };
        assert_eq!(at(0, 0..0, true), Some((0, 2..5)));
        assert_eq!(at(0, 2..5, true), Some((1, 0..3)), "the next part");
        assert_eq!(at(1, 0..3, true), Some((3, 0..3)));
        assert_eq!(at(3, 0..3, true), Some((0, 2..5)), "wraps to the first");
        assert_eq!(at(3, 0..3, false), Some((1, 0..3)));
        assert_eq!(at(1, 0..3, false), Some((0, 2..5)));
        assert_eq!(at(0, 2..5, false), Some((3, 0..3)), "wraps to the last");
        assert_eq!(step(&view(&p, 0), "dog", true, 0..0, true), None);
    }

    #[test]
    fn a_match_over_a_part_break_selects_its_start() {
        let p = parts(&["ab\n", "\ncd"]);
        assert_eq!(
            step(&view(&p, 0), "\n\n", true, 0..0, true),
            Some((0, 2..3))
        );
    }

    #[test]
    fn a_tool_changes_the_whole_text_and_cuts_it_again_or_changes_nothing() {
        let p = parts(&["b\na\n", "c\nb\n"]);
        let v = view(&p, 1);
        assert_eq!(
            transform(&v, Transform::Sort),
            Some(parts(&["a\nb\nb\nc\n"]))
        );
        assert_eq!(
            transform(&v, Transform::Dedupe),
            Some(parts(&["b\na\nc\n"]))
        );
        assert_eq!(transform(&v, Transform::Lower), None);
        assert_eq!(
            replace_all(&v, "b", "bb", true),
            Some(parts(&["bb\na\nc\nbb\n"]))
        );
        assert_eq!(replace_all(&v, "zz", "q", true), None);
        // the shown part is the typed one
        let typed = View {
            parts: &p,
            shown: 0,
            text: "z\n",
        };
        assert_eq!(
            transform(&typed, Transform::Upper),
            Some(parts(&["Z\nC\nB\n"]))
        );
    }

    /// A text of about `bytes` in parts, built the way a long item is split.
    #[allow(
        clippy::format_push_string,
        reason = "a test fixture: one short line per format"
    )]
    fn corpus(bytes: usize) -> Vec<String> {
        let mut whole = String::new();
        let mut seed = 0u32;
        while whole.len() < bytes {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            whole.push_str(&format!(
                "Line {} of the Quick brown fox {}\n",
                seed % 977,
                seed % 13
            ));
        }
        crate::item_editor::split_parts(&whole)
    }

    /// The best of `RUNS` runs of `work` on a fresh state from `setup`, after one run that is not timed: it
    /// pays for the first touch of the pages and the cold caches, and a slow run on a busy shared machine does
    /// not count. Only the work is timed.
    fn best_of<S>(
        p: &[String],
        setup: impl Fn(&[String]) -> S,
        work: impl Fn(&mut S, &View<'_>),
    ) -> Duration {
        (0..=RUNS)
            .map(|_| {
                let mut state = setup(p);
                let v = view(p, p.len() / 2);
                let t = Instant::now();
                work(&mut state, &v);
                t.elapsed()
            })
            .skip(1)
            .min()
            .unwrap_or_default()
    }

    /// Timed runs per step, after the warm-up run.
    const RUNS: usize = 5;

    /// Bytes in the small corpus: big enough that a step on it takes a measurable time, so that a slow run on
    /// a loaded machine is not a large multiple of it.
    const SMALL_BYTES: usize = 1_000_000;

    /// The text grows `SIZE_RATIO` times from the small corpus to the big one. A linear step takes about that
    /// many times longer; a quadratic one takes its square. The bound sits between the two, with `SLACK` for
    /// steps too quick to time.
    const SIZE_RATIO: u32 = 8;

    /// Added to the linear bound. A step that takes a fraction of a millisecond on the small text sits in the
    /// cache there and not on the big one, so its time grows by far more than the text (UPPER: 0.26 ms and
    /// 19 ms on a CI runner, 72 times for 8 times the text), and no ratio tells that from a quadratic step.
    /// A quadratic one would take seconds on the big text, far over this.
    const SLACK: Duration = Duration::from_millis(40);

    fn grows_linearly(small: Duration, big: Duration) -> bool {
        big <= small * (SIZE_RATIO * 5 / 2) + SLACK
    }

    #[test]
    fn the_growth_bound_passes_linear_steps_and_fails_quadratic_ones() {
        let ms = Duration::from_millis;
        // linear: 8x the text, 8x the time, and a little worse from cache misses
        assert!(grows_linearly(ms(10), ms(80)));
        assert!(grows_linearly(ms(10), ms(120)));
        // quadratic: 8x the text, 64x the time
        assert!(!grows_linearly(ms(10), ms(640)));
        assert!(!grows_linearly(ms(5), ms(320)));
        assert!(!grows_linearly(ms(1), ms(2000)));
        // a quick step that falls out of the cache grows by more than the text and still passes
        assert!(grows_linearly(Duration::from_micros(264), ms(19)));
        // a step too quick to time never fails
        assert!(grows_linearly(Duration::from_micros(100), ms(4)));
    }

    /// Bytes of work `f` did, as `work` counts them.
    fn work_of(f: impl FnOnce()) -> usize {
        WORK.with(|w| w.set(0));
        f();
        WORK.with(std::cell::Cell::get)
    }

    /// Every whole-text step reads the text a fixed number of times, and typing in one part reads that part
    /// only (audit 5 perf 7): counted in bytes handed to the tools, so it is exact and the same on every
    /// machine, where a timing ratio failed on a busy runner. A step that went quadratic, or that scanned all
    /// the parts again on every key, fails it. The corpus is big enough for many parts.
    #[test]
    fn whole_text_steps_read_the_text_a_fixed_number_of_times() {
        const BYTES: usize = 400_000;
        for size in [BYTES, BYTES * 8] {
            let p = corpus(size);
            assert!(p.len() > 20, "{} parts", p.len());
            let len: usize = p.iter().map(String::len).sum();
            let mid = p.len() / 2;
            let v = view(&p, mid);
            let re = FindOpts {
                regex: true,
                ..FindOpts::default()
            };
            let mut c = CountCache::default();
            let cold =
                work_of(|| assert!(c.count(|| p.clone(), mid, &p[mid], "fox", false, 0) > 100));
            assert!(cold <= len + len / 4, "count, cold: {cold} of {len}");
            // The same needle and text again: only the shown part is counted.
            let typing =
                work_of(|| assert!(c.count(|| p.clone(), mid, &p[mid], "fox", false, 0) > 100));
            assert!(typing <= p[mid].len() + 200, "count, typing: {typing}");
            let mut c = CountCache::default();
            let cold_re =
                work_of(|| assert!(c.count(|| p.clone(), mid, &p[mid], r"fo.", re, 0) > 100));
            // One copy to join and one scan; no per-part scans besides.
            assert!(
                cold_re <= 2 * len + 200,
                "count, pattern: {cold_re} of {len}"
            );
            let steps = [
                (
                    "next match",
                    work_of(|| assert!(step(&v, "fox 7", false, 0..0, true).is_some())),
                    2,
                ),
                (
                    "replace all",
                    work_of(|| assert!(replace_all(&v, "fox", "dog", false).is_some())),
                    4,
                ),
                (
                    "upper",
                    work_of(|| {
                        let _ = transform(&v, Transform::Upper);
                    }),
                    4,
                ),
                (
                    "sort",
                    work_of(|| {
                        let _ = transform(&v, Transform::Sort);
                    }),
                    4,
                ),
                (
                    "first line",
                    work_of(|| assert!(first_line(&p, p.len() - 1) > 1000)),
                    1,
                ),
            ];
            for (name, done, times) in steps {
                assert!(done <= times * len + 200, "{name}: {done} bytes for {len}");
            }
        }
    }

    /// Every whole-text step takes time in proportion to the text: it is timed on a text of about 1 MB and on
    /// one eight times as big, in the same process, and the big run may take no more than a few times the
    /// linear share. That holds on a slow or a busy machine and on a release build, and a step that goes
    /// quadratic fails it. The timings print with `--nocapture`.
    #[test]
    #[ignore = "wall-clock timings: run by hand with --ignored --nocapture; the work counter test is the gate"]
    #[allow(
        clippy::print_stdout,
        reason = "a timing test: prints its measurements"
    )]
    fn whole_text_steps_take_time_in_proportion_to_the_text() {
        let small = corpus(SMALL_BYTES);
        let big = corpus(SMALL_BYTES * SIZE_RATIO as usize);
        let mut slow = Vec::new();
        let mut step_of = |name: &str, time: &dyn Fn(&[String]) -> Duration| {
            let (s, b) = (time(&small), time(&big));
            println!(
                "long text {name}: {s:?} on {} parts, {b:?} on {} parts",
                small.len(),
                big.len()
            );
            if !grows_linearly(s, b) {
                slow.push(format!("{name}: {s:?} then {b:?}"));
            }
        };
        let count = |c: &mut CountCache, p: &[String]| {
            c.count(|| p.to_vec(), p.len() / 2, &p[p.len() / 2], "fox", false, 0)
        };
        step_of("count, cold", &|p| {
            best_of(
                p,
                |_| CountCache::default(),
                |c, v| assert!(count(c, v.parts) > 1000),
            )
        });
        step_of("count, typing in one part", &|p| {
            best_of(
                p,
                |p| {
                    let mut c = CountCache::default();
                    assert!(count(&mut c, p) > 1000);
                    c
                },
                |c, v| assert!(count(c, v.parts) > 1000),
            )
        });
        step_of("next match", &|p| {
            best_of(
                p,
                |_| (),
                |(), v| {
                    assert!(step(v, "fox 7", false, 0..0, true).is_some());
                },
            )
        });
        step_of("replace all", &|p| {
            best_of(
                p,
                |_| (),
                |(), v| {
                    assert!(replace_all(v, "fox", "dog", false).is_some());
                },
            )
        });
        for (name, tool) in [
            ("UPPER", Transform::Upper),
            ("lower", Transform::Lower),
            ("Title", Transform::Title),
            ("trim", Transform::Trim),
            ("dedupe", Transform::Dedupe),
            ("sort", Transform::Sort),
        ] {
            step_of(name, &|p| {
                best_of(
                    p,
                    |_| (),
                    |(), v| {
                        let _ = transform(v, tool);
                    },
                )
            });
        }
        step_of("first line", &|p| {
            best_of(
                p,
                |_| (),
                |(), _| {
                    assert!(first_line(p, p.len() - 1) > 1000);
                },
            )
        });
        assert!(
            slow.is_empty(),
            "steps that grew faster than the text: {slow:?}"
        );
    }
}
