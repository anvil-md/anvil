//! Field checks on an @input (§4.3.1): what a value must look like before the
//! block may stamp.
//!
//! One function, two callers. The host runs [`Field::check`] on every
//! keystroke to decide whether the submit button is live, and the server that
//! receives the stamp runs it again, because a stamp is untrusted input (§8.1).
//!
//! Every check is decided at parse time to be satisfiable, or it is dropped
//! with a warning. A `min=5 max=2` that survived would lock the block forever:
//! no value passes, and the human cannot answer a question the agent waits on.

mod format;
mod verdict;

use std::cmp::Ordering;

use self::format::{has_format, is_date, is_number};
pub use self::verdict::{FieldError, Reason};
use crate::pattern::Pattern;
use crate::row::{Checks, Field, FieldType};

/// The cells a field row may carry after its positional ones.
pub(crate) const KEYS: [&str; 4] = ["min", "max", "pattern", "error"];

/// No transcript field is longer than this; a bigger bound is a typo.
const MAX_LENGTH_BOUND: u64 = 100_000;

/// The types whose `min=`/`max=` count characters, and the only ones a
/// `pattern=` may constrain: a number or a date has a range instead.
const fn counts_length(kind: FieldType) -> bool {
    matches!(
        kind,
        FieldType::Text
            | FieldType::LongText
            | FieldType::Path
            | FieldType::Secret
            | FieldType::Email
            | FieldType::Url
    )
}

/// The check cells as written, before [`settle`] proves them.
#[derive(Debug, Default)]
pub(crate) struct RawChecks {
    min: Option<String>,
    max: Option<String>,
    pattern: Option<String>,
    error: Option<String>,
}

impl RawChecks {
    /// A later cell for the same key replaces the earlier one.
    pub(crate) fn set(&mut self, key: &str, value: &str) {
        let slot = match key {
            "min" => &mut self.min,
            "max" => &mut self.max,
            "pattern" => &mut self.pattern,
            _ => &mut self.error,
        };
        *slot = Some(value.to_owned());
    }
}

/// Keep the checks a row carried that can work; name every one dropped.
pub(crate) fn settle(field: &mut Field, raw: &RawChecks, warnings: &mut Vec<String>) {
    let at = format!("field \"{}\"", field.name);
    let mut checks = bounds(field.kind, raw, &at, warnings);
    if let Some(pattern) = &raw.pattern {
        match pattern_problem(field.kind, pattern) {
            None => checks.pattern = Some(pattern.clone()),
            Some(why) => warnings.push(format!("{at}: {why}")),
        }
    }
    if let Some(error) = &raw.error {
        let has_check = field.required
            || checks.min.is_some()
            || checks.max.is_some()
            || checks.pattern.is_some()
            || has_format(field.kind);
        // Parsed and then never shown is the silent drop §11 forbids.
        if has_check && !error.is_empty() {
            checks.error = Some(error.clone());
        } else {
            warnings.push(format!(
                "{at}: error= has no check to explain; it is never shown"
            ));
        }
    }
    field.checks = checks;
}

/// `min=` and `max=`, each read for the type, and dropped together when no
/// value could lie between them.
fn bounds(kind: FieldType, raw: &RawChecks, at: &str, warnings: &mut Vec<String>) -> Checks {
    let mut checks = Checks::default();
    for (key, value, slot) in [
        ("min", &raw.min, &mut checks.min),
        ("max", &raw.max, &mut checks.max),
    ] {
        let Some(value) = value else { continue };
        match bound(kind, value) {
            Ok(read) => *slot = Some(read),
            Err(why) => warnings.push(format!("{at}: {key}=\"{value}\" {why}; not checked")),
        }
    }
    if let (Some(min), Some(max)) = (&checks.min, &checks.max)
        && compare(kind, min, max) == Some(Ordering::Greater)
    {
        warnings.push(format!(
            "{at}: min=\"{min}\" is above max=\"{max}\"; no value could pass, so neither is checked"
        ));
        checks.min = None;
        checks.max = None;
    }
    checks
}

/// Why `pattern=` cannot be checked on this field, or `None` when it can.
fn pattern_problem(kind: FieldType, pattern: &str) -> Option<String> {
    if !counts_length(kind) {
        let advice = if kind == FieldType::Bool {
            ""
        } else {
            "; use min= and max="
        };
        return Some(format!(
            "pattern= does not apply to a {} field{advice}",
            kind.as_str()
        ));
    }
    Pattern::compile(pattern)
        .err()
        .map(|why| format!("pattern refused, {why}; not checked"))
}

/// A bound, read for this type, or the reason it cannot be one.
fn bound(kind: FieldType, raw: &str) -> Result<String, String> {
    if counts_length(kind) {
        let digits = !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit());
        // Too many digits for a u64 is past the bound too.
        return match raw.parse::<u64>() {
            Ok(n) if digits && n <= MAX_LENGTH_BOUND => Ok(n.to_string()),
            _ => Err(format!(
                "is a length on a {} field, so it must be a whole number up to {MAX_LENGTH_BOUND}",
                kind.as_str()
            )),
        };
    }
    match kind {
        FieldType::Number if is_number(raw) => Ok(raw.to_owned()),
        FieldType::Number => Err("is not a number".to_owned()),
        FieldType::Date if is_date(raw) => Ok(raw.to_owned()),
        FieldType::Date => Err("is not a YYYY-MM-DD date".to_owned()),
        _ => Err(format!("means nothing on a {} field", kind.as_str())),
    }
}

/// Orders two values of one type: numbers by value, dates as text (they are
/// fixed width), lengths as the counts they are. `None` where JavaScript's
/// subtraction would be `NaN`, which passes every check.
fn compare(kind: FieldType, a: &str, b: &str) -> Option<Ordering> {
    if kind == FieldType::Date {
        return Some(a.cmp(b));
    }
    let read = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
    read(a).partial_cmp(&read(b))
}
