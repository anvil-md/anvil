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

mod checks;
mod format;
mod verdict;

pub use self::checks::{Bound, Checks};
use self::format::has_format;
pub use self::verdict::{FieldError, Reason};
use crate::pattern::Pattern;
use crate::row::{Field, FieldType};

/// The cells a field row may carry after its positional ones.
pub(crate) const KEYS: [&str; 4] = ["min", "max", "pattern", "error"];

/// What one parse may spend keeping compiled patterns, in [`Pattern::weight`]
/// units (a state or a range, some tens of bytes each). A pattern of a few
/// dozen characters can expand to thousands of states; kept for every field
/// of a long fence, that is gigabytes. Past the budget a pattern is compiled
/// again each time it is checked, as the reference does past its cache.
const PATTERN_BUDGET: usize = 1 << 18;

/// What is left of one parse's [`PATTERN_BUDGET`].
#[derive(Debug)]
pub(crate) struct PatternRoom(usize);

impl Default for PatternRoom {
    fn default() -> Self {
        Self(PATTERN_BUDGET)
    }
}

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

/// Keep the checks a row carried that can work; name every one dropped. A
/// pattern that compiles is kept compiled while `room` lasts.
pub(crate) fn settle(
    field: &mut Field,
    raw: &RawChecks,
    warnings: &mut Vec<String>,
    room: &mut PatternRoom,
) {
    let at = format!("field \"{}\"", field.name);
    let mut checks = bounds(field.kind, raw, &at, warnings);
    if let Some(source) = &raw.pattern {
        match compile(field.kind, source) {
            Ok(pattern) => {
                checks.pattern = Some(source.clone());
                if let Some(left) = room.0.checked_sub(pattern.weight()) {
                    room.0 = left;
                    checks.keep_compiled(source.clone(), pattern);
                }
            }
            Err(why) => warnings.push(format!("{at}: {why}")),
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
        match Bound::read(kind, value) {
            Ok(read) => *slot = Some(read),
            Err(why) => warnings.push(format!("{at}: {key}=\"{value}\" {why}; not checked")),
        }
    }
    if let (Some(min), Some(max)) = (&checks.min, &checks.max)
        && min.is_above(max)
    {
        warnings.push(format!(
            "{at}: min=\"{}\" is above max=\"{}\"; no value could pass, so neither is checked",
            min.text(),
            max.text()
        ));
        checks.min = None;
        checks.max = None;
    }
    checks
}

/// `pattern=` compiled for this field, or why it cannot be checked on it.
fn compile(kind: FieldType, pattern: &str) -> Result<Pattern, String> {
    if !counts_length(kind) {
        let advice = if kind == FieldType::Bool {
            ""
        } else {
            "; use min= and max="
        };
        return Err(format!(
            "pattern= does not apply to a {} field{advice}",
            kind.as_str()
        ));
    }
    Pattern::compile(pattern).map_err(|why| format!("pattern refused, {why}; not checked"))
}
