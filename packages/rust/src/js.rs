//! The JavaScript semantics the reference parser leans on, written out once.
//!
//! `@anvil-md/parser` is the reference implementation (SPEC §14), and a
//! derived id is the `block=` another client's stamp carries (§11): a Rust
//! host and a TypeScript host must reach the same id, warning and verdict on
//! the same text. Where JavaScript and Rust disagree on what a space is, what
//! `.` matches, how `parseInt` reads or how a number prints, this file holds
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

/// `Number.parseInt(s, 10)`: leading space, a sign, then the longest run of
/// ASCII digits. `None` where JavaScript says `NaN`; a run too long for a
/// double is infinite, as it is there.
pub(crate) fn parse_int(s: &str) -> Option<f64> {
    let s = s.trim_start_matches(is_space);
    let (negative, unsigned) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let end = unsigned
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(unsigned.len());
    let magnitude: f64 = unsigned.get(..end)?.parse().ok()?;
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
    fn parse_int_reads_the_leading_integer() {
        assert_eq!(parse_int("  12abc"), Some(12.0));
        assert_eq!(parse_int("+7"), Some(7.0));
        assert_eq!(parse_int("-0").map(f64::is_sign_negative), Some(true));
        assert_eq!(parse_int("1e3"), Some(1.0));
        assert_eq!(parse_int("0x10"), Some(0.0));
        assert_eq!(parse_int("abc"), None);
        assert_eq!(parse_int("-"), None);
        assert_eq!(parse_int(""), None);
        assert_eq!(parse_int(&"9".repeat(400)), Some(f64::INFINITY));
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
