//! `{calc:Qty*Price|2}`: the small arithmetic of a template, and the number fields it reads.
//!
//! An expression has numbers, names of `{number:Name}` prompts (`Qty`, or `"Unit price"` in
//! quotes), `+ - * /`, unary minus and parentheses. Evaluation cannot fail the render: a
//! division by zero shows [`DIV_ZERO`], and a number that cannot be read shows [`BAD_SUM`].

use std::fmt::Write as _;

use super::Locale;

/// What a division by zero (or an overflow) renders as.
pub const DIV_ZERO: &str = "#DIV/0!";

/// What a sum renders as when one of its numbers cannot be read.
pub const BAD_SUM: &str = "#NUM!";

/// The deepest nesting of parentheses and unary signs.
const MAX_DEPTH: usize = 24;

/// The longest expression, in characters.
pub const MAX_EXPR_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

/// A parsed expression. Names start as [`Expr::Name`] and become [`Expr::Var`] (an index
/// into the template's prompts) once the whole template is known.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Expr {
    Num(f64),
    Name(String),
    Var(usize),
    Neg(Box<Expr>),
    Bin(Box<Expr>, Op, Box<Expr>),
}

impl Expr {
    /// The prompt indexes of the resolved variables, in order of appearance.
    pub(super) fn vars(&self, out: &mut Vec<usize>) {
        match self {
            Self::Var(i) => out.push(*i),
            Self::Neg(inner) => inner.vars(out),
            Self::Bin(a, _, b) => {
                a.vars(out);
                b.vars(out);
            }
            Self::Num(_) | Self::Name(_) => {}
        }
    }

    /// Replaces every name with the index `resolve` gives it; the first name it cannot give
    /// one for is returned.
    pub(super) fn resolve(
        &mut self,
        resolve: &dyn Fn(&str) -> Option<usize>,
    ) -> Result<(), String> {
        match self {
            Self::Name(name) => {
                let index = resolve(name).ok_or_else(|| name.clone())?;
                *self = Self::Var(index);
                Ok(())
            }
            Self::Neg(inner) => inner.resolve(resolve),
            Self::Bin(a, _, b) => {
                a.resolve(resolve)?;
                b.resolve(resolve)
            }
            Self::Num(_) | Self::Var(_) => Ok(()),
        }
    }

    /// The value, with `var` giving the number of each prompt; `None` for a division by zero
    /// or a result that is not finite.
    pub(super) fn eval(&self, var: &dyn Fn(usize) -> f64) -> Option<f64> {
        let value = match self {
            Self::Num(n) => *n,
            Self::Name(_) => 0.0,
            Self::Var(i) => var(*i),
            Self::Neg(inner) => -inner.eval(var)?,
            Self::Bin(a, op, b) => {
                let (a, b) = (a.eval(var)?, b.eval(var)?);
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div if b == 0.0 => return None,
                    Op::Div => a / b,
                }
            }
        };
        value.is_finite().then_some(value)
    }
}

struct Reader<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

/// Parses an expression, or `None` if it is not one.
pub(super) fn parse(src: &str) -> Option<Expr> {
    if src.chars().count() > MAX_EXPR_CHARS {
        return None;
    }
    let mut reader = Reader {
        chars: src.chars().peekable(),
    };
    let expr = reader.sum(0)?;
    reader.skip_space();
    reader.chars.peek().is_none().then_some(expr)
}

/// `src` with every name whose [`super::prompt_key`] is `old` written as `new`. `None` when it has
/// none, or when `new` has a mark no sum can hold.
pub(super) fn rename(src: &str, old: &str, new: &str) -> Option<String> {
    let bare = new.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && new.chars().all(|c| c.is_alphanumeric() || c == '_');
    if new.contains(['"', '|', '{', '}', '\\']) {
        return None;
    }
    let mut out = String::with_capacity(src.len() + new.len());
    let mut found = false;
    let mut rest = src;
    while let Some(first) = rest.chars().next() {
        let quoted = first == '"';
        let len = if quoted {
            rest[1..].find('"').map_or(rest.len(), |end| end + 2)
        } else if first.is_alphabetic() || first == '_' {
            rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len())
        } else {
            first.len_utf8()
        };
        let (token, after) = rest.split_at(len);
        if super::prompt_key(token.trim_matches('"')) == old {
            found = true;
            if bare {
                out.push_str(new);
            } else {
                out.extend(["\"", new, "\""]);
            }
        } else {
            out.push_str(token);
        }
        rest = after;
    }
    found.then_some(out)
}

impl Reader<'_> {
    fn skip_space(&mut self) {
        while self.chars.peek().is_some_and(|c| c.is_whitespace()) {
            self.chars.next();
        }
    }

    fn sum(&mut self, depth: usize) -> Option<Expr> {
        let mut left = self.product(depth)?;
        loop {
            self.skip_space();
            let op = match self.chars.peek() {
                Some('+') => Op::Add,
                Some('-') => Op::Sub,
                _ => return Some(left),
            };
            self.chars.next();
            let right = self.product(depth)?;
            left = Expr::Bin(Box::new(left), op, Box::new(right));
        }
    }

    fn product(&mut self, depth: usize) -> Option<Expr> {
        let mut left = self.unary(depth)?;
        loop {
            self.skip_space();
            let op = match self.chars.peek() {
                Some('*' | '×') => Op::Mul,
                Some('/' | '÷') => Op::Div,
                _ => return Some(left),
            };
            self.chars.next();
            let right = self.unary(depth)?;
            left = Expr::Bin(Box::new(left), op, Box::new(right));
        }
    }

    fn unary(&mut self, depth: usize) -> Option<Expr> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.skip_space();
        match self.chars.peek().copied()? {
            '-' => {
                self.chars.next();
                Some(Expr::Neg(Box::new(self.unary(depth + 1)?)))
            }
            '+' => {
                self.chars.next();
                self.unary(depth + 1)
            }
            '(' => {
                self.chars.next();
                let inner = self.sum(depth + 1)?;
                self.skip_space();
                (self.chars.next()? == ')').then_some(inner)
            }
            '"' => {
                self.chars.next();
                let mut name = String::new();
                loop {
                    match self.chars.next()? {
                        '"' => break,
                        c => name.push(c),
                    }
                }
                let name = name.trim().to_owned();
                (!name.is_empty()).then_some(Expr::Name(name))
            }
            c if c.is_ascii_digit() || c == '.' => {
                let mut text = String::new();
                while let Some(&c) = self.chars.peek() {
                    if c.is_ascii_digit() || c == '.' {
                        text.push(c);
                        self.chars.next();
                    } else {
                        break;
                    }
                }
                text.parse().ok().map(Expr::Num)
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut name = String::new();
                while let Some(&c) = self.chars.peek() {
                    if c.is_alphanumeric() || c == '_' {
                        name.push(c);
                        self.chars.next();
                    } else {
                        break;
                    }
                }
                Some(Expr::Name(name))
            }
            _ => None,
        }
    }
}

/// A number a person typed, read by their number format.
#[derive(Debug, Clone, PartialEq)]
pub struct TypedNumber {
    /// Its value.
    pub value: f64,
    /// The typed digits with the format's marks: what `{number}` pastes.
    pub shown: String,
}

/// Why a typed text is not a number to calculate with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberError {
    /// Not a number at all.
    NotANumber,
    /// Digits whose marks can be read more than one way, or not for sure.
    Unclear,
}

/// The longest text read as a number.
const MAX_NUMBER_CHARS: usize = 32;

/// A mark that only ever groups digits (a space of some width, or a Swiss apostrophe).
pub(super) const fn is_group_only(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{a0}' | '\u{2009}' | '\u{202f}' | '\'' | '\u{2019}'
    )
}

/// The number `text` says to a user whose number format is `locale`'s (SPEC 5.4a): an optional
/// sign, digits, at most one decimal mark and thousands separators in whole groups.
///
/// # Errors
///
/// [`NumberError::NotANumber`] for anything else, including an empty text, and
/// [`NumberError::Unclear`] where guessing could be wrong: groups of the wrong size, one
/// `.` or `,` before exactly three digits that is neither mark of the user's format, or the
/// user's thousands separator where it looks like a mistyped group (`1000,000`).
pub fn read_number(text: &str, locale: &Locale) -> Result<TypedNumber, NumberError> {
    let text = text.trim();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let is_mark = |c: char| matches!(c, '.' | ',');
    if text.chars().count() > MAX_NUMBER_CHARS
        || !digits.chars().any(|c| c.is_ascii_digit())
        || !digits
            .chars()
            .all(|c| c.is_ascii_digit() || is_mark(c) || is_group_only(c))
    {
        return Err(NumberError::NotANumber);
    }
    let (whole, fraction) = match decimal_at(digits, locale)? {
        Some(at) => (&digits[..at], Some(&digits[at + 1..])),
        None => (digits, None),
    };
    if fraction.is_some_and(|f| !f.chars().all(|c| c.is_ascii_digit())) {
        return Err(NumberError::Unclear);
    }
    check_groups(whole, locale.indian_groups)?;
    let sign = &text[..text.len() - digits.len()];
    let mut plain = sign.to_owned();
    plain.extend(whole.chars().filter(char::is_ascii_digit));
    let mut shown = sign.to_owned();
    shown.extend(
        whole
            .chars()
            .map(|c| if is_mark(c) { locale.group } else { c }),
    );
    if let Some(fraction) = fraction {
        plain.push('.');
        plain.push_str(fraction);
        shown.push(locale.decimal);
        shown.push_str(fraction);
    }
    let value = plain.parse().map_err(|_| NumberError::NotANumber)?;
    Ok(TypedNumber { value, shown })
}

/// Where the decimal mark of `digits` is, if it has one; every other mark groups digits.
fn decimal_at(digits: &str, locale: &Locale) -> Result<Option<usize>, NumberError> {
    let marks: Vec<(usize, char)> = digits
        .char_indices()
        .filter(|(_, c)| matches!(c, '.' | ','))
        .collect();
    let Some(&(at, last)) = marks.last() else {
        return Ok(None);
    };
    let repeated = marks.iter().filter(|(_, c)| *c == last).count() > 1;
    if marks.iter().any(|(_, c)| *c != last) {
        // Two kinds: the last is the decimal mark, so it comes once.
        return if repeated {
            Err(NumberError::Unclear)
        } else {
            Ok(Some(at))
        };
    }
    if repeated {
        return Ok(None);
    }
    let (whole, fraction) = (&digits[..at], &digits[at + 1..]);
    let could_group = (1..=3).contains(&whole.len())
        && whole.chars().all(|c| c.is_ascii_digit())
        && !whole.starts_with('0')
        && fraction.len() == 3;
    if last == locale.decimal {
        Ok(Some(at))
    } else if could_group {
        if last == locale.group {
            Ok(None)
        } else {
            Err(NumberError::Unclear)
        }
    } else if last != locale.group
        || fraction.len() <= 2
        || whole.is_empty()
        || whole.starts_with('0')
    {
        Ok(Some(at))
    } else {
        // Most likely a group typed wrong (`1000,000`).
        Err(NumberError::Unclear)
    }
}

/// Whether the digits before the decimal mark are unbroken or in whole groups with one kind of
/// separator: 1 to 3 digits then threes, or (`indian`) pairs before the last three.
fn check_groups(whole: &str, indian: bool) -> Result<(), NumberError> {
    let separators: Vec<char> = whole.chars().filter(|c| !c.is_ascii_digit()).collect();
    let Some(&first_separator) = separators.first() else {
        return Ok(());
    };
    let same_kind = |c: char| match first_separator {
        '.' | ',' => c == first_separator,
        '\'' | '\u{2019}' => matches!(c, '\'' | '\u{2019}'),
        _ => is_group_only(c) && !matches!(c, '\'' | '\u{2019}'),
    };
    let groups: Vec<&str> = whole.split(|c: char| !c.is_ascii_digit()).collect();
    let leading = groups.first().copied().unwrap_or_default();
    let rest = groups.get(1..).unwrap_or_default();
    let threes = rest.iter().all(|g| g.len() == 3);
    let lakhs = indian
        && leading.len() <= 2
        && rest
            .split_last()
            .is_some_and(|(last, pairs)| last.len() == 3 && pairs.iter().all(|g| g.len() == 2));
    let fine = separators.iter().all(|&c| same_kind(c))
        && (1..=3).contains(&leading.len())
        && !leading.starts_with('0')
        && (threes || lakhs);
    if fine {
        Ok(())
    } else {
        Err(NumberError::Unclear)
    }
}

/// `value` with `decimals` places (at most 10), or, with none given, up to 6 places with the
/// trailing zeros removed; `decimal` is the mark to write.
#[must_use]
pub fn format_number(value: f64, decimals: Option<usize>, decimal: char) -> String {
    let places = decimals.map_or(6, |d| d.min(10));
    let mut text = String::new();
    // Writing to a `String` cannot fail.
    let _ = write!(text, "{value:.places$}");
    if decimals.is_none() && text.contains('.') {
        text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
    }
    if text == "-0" || text.starts_with("-0.") && text.chars().all(|c| matches!(c, '-' | '0' | '.'))
    {
        text.remove(0);
    }
    if decimal != '.' {
        text = text.replace('.', &decimal.to_string());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> Option<f64> {
        parse(src)?.eval(&|_| 0.0)
    }

    #[test]
    fn arithmetic_follows_the_usual_precedence() {
        assert_eq!(run("1+2*3"), Some(7.0));
        assert_eq!(run("(1+2)*3"), Some(9.0));
        assert_eq!(run("-2*-3"), Some(6.0));
        assert_eq!(run("10/4"), Some(2.5));
        assert_eq!(run("2 * 3 - 1"), Some(5.0));
    }

    #[test]
    fn a_division_by_zero_or_bad_syntax_is_not_a_number() {
        assert_eq!(run("1/0"), None);
        assert!(parse("1+").is_none());
        assert!(parse("(1").is_none());
        assert!(parse("1 2").is_none());
        assert!(parse("").is_none());
        assert!(parse(&"(".repeat(200)).is_none());
    }

    fn read(text: &str) -> Result<f64, NumberError> {
        read_number(text, &Locale::for_tag("en")).map(|n| n.value)
    }

    #[test]
    fn typed_numbers_take_either_decimal_mark() {
        assert_eq!(read(" 3,5 "), Ok(3.5));
        assert_eq!(read("-2.25"), Ok(-2.25));
        assert_eq!(read("12"), Ok(12.0));
        assert_eq!(read("+.5"), Ok(0.5));
        assert_eq!(read("5."), Ok(5.0));
        // Not the shape of a group, so the mark can only be decimal.
        assert_eq!(read("0,500"), Ok(0.5));
        for bad in ["", "abc", "--1", "1e5", ".", "- "] {
            assert_eq!(read(bad), Err(NumberError::NotANumber), "{bad:?}");
        }
        for unclear in [
            "1.2.3",
            "1,0000.5",
            "1,000,0",
            "1 000'000",
            "1,000 000",
            "- 5",
            "0,000,000",
        ] {
            assert_eq!(read(unclear), Err(NumberError::Unclear), "{unclear:?}");
        }
    }

    /// The thousands separator is read as a decimal mark only where it cannot be a mistyped
    /// group, which would make the value about 1,000 times too small.
    #[test]
    fn a_mistyped_thousands_group_is_refused_not_read_as_a_decimal() {
        for unclear in ["1000,000", "1234,567", "1 000,000", "1,0000", "12,3456"] {
            assert_eq!(read(unclear), Err(NumberError::Unclear), "{unclear:?}");
        }
        assert_eq!(
            read_number("1 000.000", &Locale::for_tag("de")),
            Err(NumberError::Unclear)
        );
        for (text, value) in [
            ("1,5", 1.5),
            ("1234,56", 1234.56),
            ("0,5000", 0.5),
            (",567", 0.567),
        ] {
            assert_eq!(read(text), Ok(value), "{text:?}");
        }
    }

    #[test]
    fn numbers_are_written_with_the_asked_places_and_mark() {
        assert_eq!(format_number(2.5, Some(2), '.'), "2.50");
        assert_eq!(format_number(2.5, None, ','), "2,5");
        assert_eq!(format_number(3.0, None, '.'), "3");
        assert_eq!(format_number(-0.0, Some(0), '.'), "0");
        assert_eq!(format_number(1.0 / 3.0, Some(3), '.'), "0.333");
    }
}
