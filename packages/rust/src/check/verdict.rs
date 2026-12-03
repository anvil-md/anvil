//! Running a field's checks on one value.

use std::cmp::Ordering;
use std::error::Error;
use std::fmt;

use super::Bound;
use super::format::format_holds;
use crate::js;
use crate::row::{Field, FieldType};

/// Why a value failed a field's checks (§4.3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The field is required and empty, or a required switch is off.
    Required,
    /// The value is not a number, a date, an email or a URL as its type says.
    Format,
    /// Below `min=`: too short, too small or too early.
    Min,
    /// Above `max=`: too long, too large or too late.
    Max,
    /// The value does not match `pattern=`.
    Pattern,
}

impl Reason {
    /// The reason's name, as the corpus spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Format => "format",
            Self::Min => "min",
            Self::Max => "max",
            Self::Pattern => "pattern",
        }
    }

    const fn sentence(self) -> &'static str {
        match self {
            Self::Required => "a value is required",
            Self::Format => "the value is not in the field's format",
            Self::Min => "the value is below the field's minimum",
            Self::Max => "the value is above the field's maximum",
            Self::Pattern => "the value does not match the field's pattern",
        }
    }
}

/// A value a field refuses, from [`Field::check`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FieldError {
    /// Which check failed.
    pub reason: Reason,
    /// The field's `error=`, when the agent wrote one; shown instead of the
    /// host's own words.
    pub message: Option<String>,
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message.as_deref().unwrap_or(self.reason.sentence()))
    }
}

impl Error for FieldError {}

impl Field {
    /// Checks one value: what the control holds as text, `"true"`/`"false"`
    /// for a switch, `YYYY-MM-DD` for a date.
    ///
    /// An empty optional field passes without running anything else: asking a
    /// human to satisfy the pattern of a field they may skip tells them they
    /// may not. A pattern runs in time linear in the value, whatever it says.
    ///
    /// ```
    /// use anvil_md::{Fence, Reason, parse};
    ///
    /// let doc = parse("@input id=i\n_ code* | text | Code | min=3 | max=5", Fence::Complete);
    /// let code = &doc.blocks[0].fields[0];
    /// assert!(code.check("abcd").is_ok());
    /// assert_eq!(code.check("ab").map_err(|e| e.reason), Err(Reason::Min));
    /// assert_eq!(code.check("").map_err(|e| e.reason), Err(Reason::Required));
    /// ```
    ///
    /// # Errors
    ///
    /// A [`FieldError`] naming the first check the value fails, in the order
    /// required, format, min, max, pattern.
    pub fn check(&self, value: &str) -> Result<(), FieldError> {
        match self.failure(value) {
            None => Ok(()),
            Some(reason) => Err(FieldError {
                reason,
                message: self.checks.error.clone(),
            }),
        }
    }

    /// The first check `value` fails, in the order [`Field::check`] names.
    fn failure(&self, value: &str) -> Option<Reason> {
        // A switch always has a value, so required can only mean "must be on":
        // the consent box, the one case a required switch exists for.
        if self.kind == FieldType::Bool {
            if !value.is_empty() && value != "true" && value != "false" {
                return Some(Reason::Format);
            }
            return (self.required && value != "true").then_some(Reason::Required);
        }
        if js::trim(value).is_empty() {
            return self.required.then_some(Reason::Required);
        }
        if !format_holds(self.kind, value) {
            return Some(Reason::Format);
        }
        let place = |bound: &Option<Bound>| bound.as_ref().and_then(|b| b.place(value));
        if place(&self.checks.min) == Some(Ordering::Less) {
            return Some(Reason::Min);
        }
        if place(&self.checks.max) == Some(Ordering::Greater) {
            return Some(Reason::Max);
        }
        (!self.checks.pattern_holds(value)).then_some(Reason::Pattern)
    }
}
