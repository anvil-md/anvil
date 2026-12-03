//! The shape a value of each field type must have, before min, max and
//! pattern are asked (§4.3.1). Each mirrors the reference's regex.

use crate::js;
use crate::row::FieldType;

/// `^[+-]?(\d+(\.\d*)?|\.\d+)$`
pub(super) fn is_number(s: &str) -> bool {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    match s.split_once('.') {
        None => !s.is_empty() && digits(s),
        Some((int, frac)) => digits(int) && digits(frac) && (!int.is_empty() || !frac.is_empty()),
    }
}

/// `^(\d{4})-(\d{2})-(\d{2})$`, and a day the month has.
pub(super) fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    let shape = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !shape {
        return false;
    }
    let num = |range: std::ops::Range<usize>| {
        s.get(range)
            .and_then(|t| t.parse::<u32>().ok())
            .unwrap_or(0)
    };
    let (year, month, day) = (num(0..4), num(5..7), num(8..10));
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

fn has_space(s: &str) -> bool {
    s.contains(js::is_space)
}

/// Deliberately loose. The only email check that is ever right is sending one,
/// and a stricter rule refuses real addresses a human typed correctly.
fn is_email(s: &str) -> bool {
    if has_space(s) {
        return false;
    }
    let mut halves = s.split('@');
    let (Some(local), Some(domain), None) = (halves.next(), halves.next(), halves.next()) else {
        return false;
    };
    !local.is_empty()
        && domain
            .rfind('.')
            .is_some_and(|dot| dot > 0 && dot + 1 < domain.len())
}

/// `^https?:\/\/(.+)$`, without case.
fn is_url(s: &str) -> bool {
    if has_space(s) {
        return false;
    }
    let lower = |t: &str, n: usize| t.get(..n).map(str::to_ascii_lowercase);
    let rest = match lower(s, 8).as_deref() {
        Some("https://") => &s[8..],
        _ if lower(s, 7).as_deref() == Some("http://") => &s[7..],
        _ => return false,
    };
    !rest.is_empty()
}

/// The shape every value of a type must have, before min/max/pattern are asked.
pub(super) fn format_holds(kind: FieldType, v: &str) -> bool {
    match kind {
        FieldType::Number => is_number(v),
        FieldType::Date => is_date(v),
        FieldType::Email => is_email(v),
        FieldType::Url => is_url(v),
        FieldType::Bool => v == "true" || v == "false",
        _ => true,
    }
}

/// The types with a shape of their own, so a check even with no bounds.
pub(super) const fn has_format(kind: FieldType) -> bool {
    matches!(
        kind,
        FieldType::Number | FieldType::Date | FieldType::Email | FieldType::Url | FieldType::Bool
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_dates_have_the_reference_shape() {
        for yes in ["1", "+1", "-1.", ".5", "1.25", "007"] {
            assert!(is_number(yes), "{yes}");
        }
        for no in ["", ".", "+", "1e3", "1.2.3", " 1", "--1", "٣"] {
            assert!(!is_number(no), "{no}");
        }
        assert!(is_date("2024-02-29"));
        assert!(!is_date("2023-02-29"));
        assert!(!is_date("2024-13-01"));
        assert!(!is_date("2024-1-01"));
        assert!(!is_date("2024-01-00"));
    }

    #[test]
    fn email_and_url_are_loose_on_purpose() {
        assert!(is_email("a+tag@example.co"));
        assert!(!is_email("a@b"));
        assert!(!is_email("a@.b"));
        assert!(!is_email("a@b."));
        assert!(!is_email("a@b@c.d"));
        assert!(is_url("HTTPS://x"));
        assert!(is_url("http://x"));
        assert!(!is_url("https://"));
        assert!(!is_url("ftp://x"));
    }

    #[test]
    fn rust_reads_every_number_the_number_shape_admits() {
        for s in ["5.", ".5", "+5", "-.5", "007"] {
            assert!(s.parse::<f64>().is_ok(), "{s}");
        }
    }
}
