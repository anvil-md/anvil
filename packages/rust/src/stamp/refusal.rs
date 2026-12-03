//! Why a block refuses an answer.

use std::error::Error;
use std::fmt;

use crate::check::FieldError;
use crate::model::Kind;

/// Why a block refuses an answer: it is one the block could never have produced.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// The block came from a [`Fence::Partial`](crate::Fence::Partial) doc:
    /// a question answered before its last row arrived is one nobody
    /// finished reading. Parse the closed fence again and stamp that.
    Streaming,
    /// The block has no id: a layout container, or a stray `@end`.
    NoId,
    /// A pick on a block that has no rows to pick.
    NoRows {
        /// The block's kind.
        kind: Kind,
    },
    /// Field values for a block that is not an @input.
    NoFields {
        /// The block's kind.
        kind: Kind,
    },
    /// Notches for a block that is not a @scale.
    NoDials {
        /// The block's kind.
        kind: Kind,
    },
    /// One value picked twice.
    PickedTwice,
    /// Rows offered by a function this block's `query=` does not call, or on
    /// a block with no live `query=` at all: the stamp would record a source
    /// the agent never asked for.
    NotQueried {
        /// The function the rows were offered by.
        function: String,
    },
    /// A value that was not among the rows offered.
    NotOffered {
        /// The value.
        value: String,
    },
    /// No row, or several, on a select=one block.
    NotOne,
    /// Fewer rows than `min=` on select=many.
    TooFew {
        /// The block's `min=`, as [`Block::pick_bounds`](crate::Block::pick_bounds)
        /// reads it.
        min: i64,
    },
    /// More rows than `max=` on select=many. A `max=` below zero refuses
    /// every pick, the empty one included.
    TooMany {
        /// The block's `max=` (the row count when unset), as
        /// [`Block::pick_bounds`](crate::Block::pick_bounds) reads it.
        max: i64,
    },
    /// A name that is not one of the block's fields.
    NotAField {
        /// The name.
        name: String,
    },
    /// A value its field refuses; the check that failed is the source.
    Field {
        /// The field's name.
        name: String,
        /// The check that failed.
        source: FieldError,
    },
    /// A name that is not one of the block's dials.
    NotADial {
        /// The name.
        name: String,
    },
    /// A notch off the dial's track.
    Notch {
        /// The dial's name.
        name: String,
        /// The notch given.
        notch: i64,
        /// The track's length.
        steps: u32,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Streaming => {
                f.write_str("the fence is still streaming; nothing can be answered yet")
            }
            Self::NoId => f.write_str("a block with no id cannot stamp"),
            Self::NoRows { kind } => write!(f, "@{} has no rows to pick", kind.as_str()),
            Self::NoFields { kind } => write!(f, "@{} has no fields", kind.as_str()),
            Self::NoDials { kind } => write!(f, "@{} has no dials", kind.as_str()),
            Self::PickedTwice => f.write_str("the same row was picked twice"),
            Self::NotQueried { function } => {
                write!(f, "\"{function}\" is not this block's query=")
            }
            Self::NotOffered { value } => write!(f, "\"{value}\" was not one of the rows offered"),
            Self::NotOne => f.write_str("select=one takes exactly one row"),
            Self::TooFew { min } => write!(f, "at least {min} rows must be picked"),
            Self::TooMany { max } => write!(f, "at most {max} rows can be picked"),
            Self::NotAField { name } => write!(f, "\"{name}\" is not a field of this block"),
            Self::Field { name, .. } => write!(f, "field \"{name}\" refuses its value"),
            Self::NotADial { name } => write!(f, "\"{name}\" is not a dial of this block"),
            Self::Notch { name, notch, steps } => {
                write!(f, "{name}: {notch} is not a notch from 1 to {steps}")
            }
        }
    }
}

impl Error for Refusal {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Field { source, .. } => Some(source),
            _ => None,
        }
    }
}
