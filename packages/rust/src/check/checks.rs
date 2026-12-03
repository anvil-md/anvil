//! What a field may require of its value, as the parse settled it.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;

use super::counts_length;
use super::format::{is_date, is_number};
use crate::pattern::Pattern;
use crate::row::FieldType;

/// No transcript field is longer than this; a bigger bound is a typo.
const MAX_LENGTH_BOUND: u32 = 100_000;

/// A field's checks, every one already proven satisfiable: an impossible
/// check would lock the block forever, so the parser drops it with a warning
/// instead (§4.3.1). [`Field::check`](crate::Field::check) runs them.
#[derive(Clone)]
#[non_exhaustive]
pub struct Checks {
    /// The lower bound: a length in characters, a number or a date, by type.
    pub min: Option<Bound>,
    /// The upper bound, read the same way.
    pub max: Option<Bound>,
    /// A pattern in the §4.3.1 dialect, matched against the whole value.
    pub pattern: Option<String>,
    /// What the human is told when a check fails, instead of the host's words.
    pub error: Option<String>,
    /// `pattern` as the parse compiled it, while the parse's budget lasted.
    compiled: Option<Compiled>,
}

/// A compiled pattern and the text it came from: a host that rewrites
/// [`Checks::pattern`] gets its own pattern checked, never the parse's.
#[derive(Clone)]
struct Compiled {
    source: String,
    pattern: Pattern,
}

impl Checks {
    /// No checks: what a field row with no check cells settles to.
    pub(crate) const fn none() -> Self {
        Self {
            min: None,
            max: None,
            pattern: None,
            error: None,
            compiled: None,
        }
    }

    /// Keeps `pattern`, already compiled from `source`, for every check after.
    pub(super) fn keep_compiled(&mut self, source: String, pattern: Pattern) {
        self.compiled = Some(Compiled { source, pattern });
    }

    /// Whether `value` matches `pattern=`; true when there is none. A
    /// pattern that does not compile checks nothing.
    pub(super) fn pattern_holds(&self, value: &str) -> bool {
        let Some(source) = &self.pattern else {
            return true;
        };
        match &self.compiled {
            Some(kept) if kept.source == *source => kept.pattern.matches(value),
            _ => Pattern::compile(source)
                .ok()
                .is_none_or(|p| p.matches(value)),
        }
    }
}

// The compiled pattern follows from `pattern`, so it is no part of what the
// checks are (RS-PUB-9).
impl PartialEq for Checks {
    fn eq(&self, other: &Self) -> bool {
        (&self.min, &self.max, &self.pattern, &self.error)
            == (&other.min, &other.max, &other.pattern, &other.error)
    }
}

impl Eq for Checks {}

impl fmt::Debug for Checks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Checks")
            .field("min", &self.min)
            .field("max", &self.max)
            .field("pattern", &self.pattern)
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

/// A field's `min=` or `max=`, read for the field's type: the value, and the
/// text it was read from.
///
/// ```
/// use anvil_md::{Bound, Fence, parse};
///
/// let doc = parse("@input id=i\n_ code | text | Code | min=03\n_ n | number | N | max=2.50", Fence::Complete);
/// let fields = &doc.blocks[0].fields;
/// assert!(matches!(fields[0].checks.min, Some(Bound::Length { chars: 3, .. })));
/// assert_eq!(fields[1].checks.max.as_ref().map(Bound::raw), Some("2.50"));
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Bound {
    /// On a text, longtext, path, secret, email or url field: a length in
    /// characters, up to 100 000.
    #[non_exhaustive]
    Length {
        /// The count.
        chars: u32,
        /// The text it was read from: `03` is a length of 3.
        raw: String,
    },
    /// On a number field: a decimal number.
    #[non_exhaustive]
    Number {
        /// The number.
        value: f64,
        /// The text it was read from.
        raw: String,
    },
    /// On a date field: a real day, written `YYYY-MM-DD`. Dates of that
    /// shape order as their text.
    #[non_exhaustive]
    Date {
        /// The date.
        raw: String,
    },
}

impl Bound {
    /// The text the bound was read from, as the row wrote it.
    #[must_use]
    pub fn raw(&self) -> &str {
        match self {
            Self::Length { raw, .. } | Self::Number { raw, .. } | Self::Date { raw } => raw,
        }
    }

    /// A bound, read for this type, or the reason it cannot be one.
    pub(super) fn read(kind: FieldType, raw: &str) -> Result<Self, String> {
        if counts_length(kind) {
            let digits = !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit());
            // Too many digits for a u32 is past the bound too.
            return match raw.parse::<u32>() {
                Ok(chars) if digits && chars <= MAX_LENGTH_BOUND => Ok(Self::Length {
                    chars,
                    raw: raw.to_owned(),
                }),
                _ => Err(format!(
                    "is a length on a {} field, so it must be a whole number up to {MAX_LENGTH_BOUND}",
                    kind.as_str()
                )),
            };
        }
        match kind {
            FieldType::Number => match raw.parse::<f64>() {
                Ok(value) if is_number(raw) => Ok(Self::Number {
                    value,
                    raw: raw.to_owned(),
                }),
                _ => Err("is not a number".to_owned()),
            },
            FieldType::Date if is_date(raw) => Ok(Self::Date {
                raw: raw.to_owned(),
            }),
            FieldType::Date => Err("is not a YYYY-MM-DD date".to_owned()),
            _ => Err(format!("means nothing on a {} field", kind.as_str())),
        }
    }

    /// Where `value`, already in its field's format, falls against the
    /// bound: its length, its number or its date. An infinite number against
    /// itself is `Equal` here and `NaN` in the reference's subtraction; both
    /// pass. `None` for a value that is no number, which passes too.
    pub(super) fn place(&self, value: &str) -> Option<Ordering> {
        match self {
            Self::Length { chars, .. } => Some(value.chars().count().cmp(&(*chars as usize))),
            Self::Number { value: bound, .. } => value.parse::<f64>().ok()?.partial_cmp(bound),
            Self::Date { raw } => Some(value.cmp(raw.as_str())),
        }
    }

    /// True when no value could lie at or above `self` and at or below `max`.
    pub(super) fn is_above(&self, max: &Self) -> bool {
        let order = match (self, max) {
            (Self::Length { chars: a, .. }, Self::Length { chars: b, .. }) => Some(a.cmp(b)),
            (Self::Number { value: a, .. }, Self::Number { value: b, .. }) => a.partial_cmp(b),
            (Self::Date { raw: a }, Self::Date { raw: b }) => Some(a.cmp(b)),
            _ => None,
        };
        order == Some(Ordering::Greater)
    }

    /// The bound as the reference writes it in a warning: a length as its
    /// count, anything else as written.
    pub(super) fn text(&self) -> Cow<'_, str> {
        match self {
            Self::Length { chars, .. } => Cow::Owned(chars.to_string()),
            _ => Cow::Borrowed(self.raw()),
        }
    }
}

// A bound's number is compared by its bits, so equality stays reflexive
// even for a NaN a host wrote in; the parser never reads one.
impl PartialEq for Bound {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Length { chars: a, raw: r }, Self::Length { chars: b, raw: s }) => {
                a == b && r == s
            }
            (Self::Number { value: a, raw: r }, Self::Number { value: b, raw: s }) => {
                a.to_bits() == b.to_bits() && r == s
            }
            (Self::Date { raw: r }, Self::Date { raw: s }) => r == s,
            _ => false,
        }
    }
}

impl Eq for Bound {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{PATTERN_BUDGET, Reason};
    use crate::{Fence, Field, parse};

    fn fields(source: &str) -> Vec<Field> {
        parse(source, Fence::Complete).blocks.remove(0).fields
    }

    #[test]
    fn bounds_are_read_for_the_field_type() {
        let f = fields(
            "@input id=i\n_ code | text | C | min=03\n_ n | number | N | max=2.50\n_ d | date | D | min=2026-01-15",
        );
        assert_eq!(
            f[0].checks.min,
            Some(Bound::Length {
                chars: 3,
                raw: "03".to_owned()
            })
        );
        assert_eq!(f[0].check("ab").map_err(|e| e.reason), Err(Reason::Min));
        assert!(matches!(f[1].checks.max, Some(Bound::Number { value, .. }) if value == 2.5));
        assert_eq!(f[1].check("3").map_err(|e| e.reason), Err(Reason::Max));
        assert!(f[1].check("2.5").is_ok());
        assert_eq!(f[2].checks.min.as_ref().map(Bound::raw), Some("2026-01-15"));
        assert_eq!(
            f[2].check("2026-01-14").map_err(|e| e.reason),
            Err(Reason::Min)
        );
    }

    #[test]
    fn a_range_no_value_fits_is_dropped_whole() {
        let doc = parse(
            "@input id=i\n_ c | text | C | min=007 | max=5",
            Fence::Complete,
        );
        let block = &doc.blocks[0];
        assert_eq!(
            (&block.fields[0].checks.min, &block.fields[0].checks.max),
            (&None, &None)
        );
        assert_eq!(block.warnings.len(), 1);
    }

    #[test]
    fn a_host_that_rewrites_the_pattern_gets_its_own_pattern_checked() {
        let mut field = fields("@input id=i\n_ code | text | C | pattern=\\d+").remove(0);
        assert!(field.checks.compiled.is_some());
        field.checks.pattern = Some("[a-z]+".to_owned());
        assert!(field.check("abc").is_ok());
        assert_eq!(
            field.check("123").map_err(|e| e.reason),
            Err(Reason::Pattern)
        );
        // One that does not compile checks nothing, as at parse time.
        field.checks.pattern = Some("(".to_owned());
        assert!(field.check("123").is_ok());
    }

    #[test]
    fn the_parse_keeps_compiled_patterns_only_while_its_budget_lasts() {
        // Two hundred names: a repeated name is one field (§11).
        let rows: String = (0..200)
            .map(|i| format!("_ f{i} | text | F | pattern=(?:(?:a{{50}}){{50}})\n"))
            .collect();
        let source = format!("@input id=i\n{rows}");
        let f = fields(&source);
        let kept: Vec<usize> = f
            .iter()
            .filter_map(|f| f.checks.compiled.as_ref().map(|c| c.pattern.weight()))
            .collect();
        assert!(!kept.is_empty() && kept.len() < f.len(), "{}", kept.len());
        assert!(kept.iter().sum::<usize>() <= PATTERN_BUDGET);
        // Past the budget the pattern still checks, compiled on demand, and
        // the checks are the same checks.
        let last = &f[199];
        assert!(last.checks.compiled.is_none());
        assert!(last.check(&"a".repeat(2500)).is_ok());
        assert_eq!(last.check("b").map_err(|e| e.reason), Err(Reason::Pattern));
        assert_eq!(f[0].checks, last.checks);
    }

    #[test]
    fn a_bound_equals_itself_even_holding_a_nan() {
        let mut bound = Bound::Number {
            value: 1.0,
            raw: "1".to_owned(),
        };
        if let Bound::Number { value, .. } = &mut bound {
            *value = f64::NAN;
        }
        assert_eq!(bound, bound.clone());
    }
}
