//! The JavaScript semantics the reference parser leans on, written out once.
//!
//! `@anvil-md/parser` is the reference implementation (SPEC §14), and a
//! derived id is the `block=` another client's stamp carries (§11): a Rust
//! host and a TypeScript host must reach the same id, warning and verdict on
//! the same text. Where JavaScript and Rust disagree on what a space is, what
//! `.` matches, what a whole number is or how a number prints, this file holds
//! JavaScript's answer, and nothing else in the crate re-decides it.

/// ECMAScript `WhiteSpace` and `LineTerminator`: what `\s` matches and
/// `trim()` removes. `char::is_whitespace` disagrees on two code points: it
/// takes U+0085 and leaves U+FEFF, and either one moves a derived id.
pub(crate) const fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

/// What `.` refuses in a regex without the `s` flag. Source lines are split on
/// `\n`, but `\r`, U+2028 and U+2029 survive inside one, and a `(.*)$` that
/// meets one does not match at all.
pub(crate) const fn is_line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `String.prototype.trim`.
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// The reference's `wholeNumber`: `/^[+-]?\d+$/`, an optional sign and ASCII
/// digits and nothing else, so `2.5`, `4px` and ` 3` are not numbers (§11).
/// `parseInt` read `2.5` as 2 and `4px` as 4, numbers nobody wrote. A run past
/// `i64` saturates, which only ever moves a bound further out of reach.
pub(crate) fn whole_number(raw: &str) -> Option<i64> {
    let (negative, digits) = match raw.as_bytes().first() {
        Some(b'-') => (true, &raw[1..]),
        Some(b'+') => (false, &raw[1..]),
        _ => (false, raw),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let magnitude = digits.bytes().fold(0_i64, |n, b| {
        n.saturating_mul(10).saturating_add(i64::from(b - b'0'))
    });
    Some(if negative { -magnitude } else { magnitude })
}

/// `String(n)`: ECMAScript `Number::toString`. The same shortest round-trip
/// digits Rust prints, but in exponent form from `1e21` up and below `1e-6`,
/// where Rust writes every zero.
pub(crate) fn number(n: f64) -> String {
    if n == 0.0 {
        // `String(-0)` is "0".
        return "0".to_owned();
    }
    if !n.is_finite() {
        let word = if n.is_nan() {
            "NaN"
        } else if n > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        };
        return word.to_owned();
    }
    let sci = format!("{:e}", n.abs());
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((&sci, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if n < 0.0 { "-" } else { "" };
    format!(
        "{sign}{}",
        place_point(&digits, exponent.parse::<i64>().unwrap_or(0) + 1)
    )
}

/// ECMAScript's layout of `digits × 10^(point − len)`, Number::toString steps 6-10.
fn place_point(digits: &str, point: i64) -> String {
    let len = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    let zeros = |n: i64| "0".repeat(usize::try_from(n).unwrap_or(0));
    if len <= point && point <= 21 {
        format!("{digits}{}", zeros(point - len))
    } else if 0 < point && point <= 21 {
        let (int, frac) = digits.split_at(usize::try_from(point).unwrap_or(0));
        format!("{int}.{frac}")
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", zeros(-point))
    } else {
        let exponent = point - 1;
        let sign = if exponent < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at(digits.len().min(1));
        let rest = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        format!("{first}{rest}e{sign}{}", exponent.abs())
    }
}

/// `Math.min`: `NaN` wins, and `-0` is below `0`.
pub(crate) fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b || (a == b && a.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// `Math.max`: `NaN` wins, and `0` is above `-0`.
pub(crate) fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b || (a == b && b.is_sign_negative()) {
        a
    } else {
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_the_way_javascript_prints_them() {
        let cases = [
            (0.0, "0"),
            (-0.0, "0"),
            (5.0, "5"),
            (99.21, "99.21"),
            (-3.5, "-3.5"),
            (4800.0, "4800"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (1.5e300, "1.5e+300"),
            (0.000_001, "0.000001"),
            (1e-7, "1e-7"),
            (1.25e-7, "1.25e-7"),
            (0.1 + 0.2, "0.30000000000000004"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
            (f64::NAN, "NaN"),
        ];
        for (n, want) in cases {
            assert_eq!(number(n), want, "String({n:e})");
        }
    }

    #[test]
    fn a_whole_number_is_a_sign_and_digits_and_nothing_else() {
        assert_eq!(whole_number("12"), Some(12));
        assert_eq!(whole_number("+7"), Some(7));
        assert_eq!(whole_number("-3"), Some(-3));
        assert_eq!(whole_number("007"), Some(7));
        for not_one in [
            "12abc", "2.5", " 3", "3 ", "1e3", "0x10", "-", "+", "", "--1", "٣",
        ] {
            assert_eq!(whole_number(not_one), None, "{not_one:?}");
        }
        assert_eq!(whole_number(&"9".repeat(400)), Some(i64::MAX));
        assert_eq!(
            whole_number(&format!("-{}", "9".repeat(400))),
            Some(-i64::MAX)
        );
    }

    #[test]
    fn space_is_ecmascript_space_not_unicode_white_space() {
        assert!(is_space('\u{feff}'));
        assert!(!is_space('\u{85}'));
        assert_eq!(trim("\u{feff} a \u{3000}"), "a");
    }

    #[test]
    fn min_and_max_follow_math_min_and_max() {
        assert!(min(0.0, -0.0).is_sign_negative());
        assert!(!max(-0.0, 0.0).is_sign_negative());
        assert!(max(0.0, f64::NAN).is_nan());
        assert_eq!(min(3.0, 2.0), 2.0);
    }
}
