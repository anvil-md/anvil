//! Why a block refuses an answer.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::check::FieldError;
use crate::model::Kind;
use crate::name::{self, UnknownName};

/// Why a block refuses an answer: it is one the block could never have produced.
///
/// Match on [`Refusal::code`], never on the wording: the code is SPEC §6.5's,
/// the same in every port, and the sentence is for people and may change.
///
/// ```
/// use anvil_md::{Answer, Block, Fence, Refusal, RefusalCode, StampOptions, parse};
///
/// fn reply(block: &Block, answer: &Answer) -> Result<String, Refusal> {
///     Ok(block.stamp(answer, &StampOptions::new())?.to_xml())
/// }
///
/// let doc = parse("@choice id=env\n- prod\n- stage", Fence::Complete);
/// let both = Answer::Pick(vec!["prod".to_owned(), "stage".to_owned()]);
/// let refused = reply(&doc.blocks[0], &both).map_err(|refusal| refusal.code());
/// assert_eq!(refused, Err(RefusalCode::WrongCount));
/// assert_eq!(RefusalCode::WrongCount.as_str(), "wrongCount");
/// ```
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
    /// A value that was not among the rows offered. A value holding a `,`
    /// never is, even in a host's offered rows (§4.1): a stamp's `values=`
    /// is a comma list, and it would read back as two picks.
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

impl Refusal {
    /// The stable code for this refusal (SPEC §6.5), what a host matches on.
    #[must_use]
    pub const fn code(&self) -> RefusalCode {
        match self {
            Self::Streaming => RefusalCode::Streaming,
            Self::NoId => RefusalCode::NoId,
            Self::NoRows { .. } | Self::NoFields { .. } | Self::NoDials { .. } => {
                RefusalCode::WrongKind
            }
            Self::NotQueried { .. } => RefusalCode::NotQueried,
            Self::PickedTwice => RefusalCode::PickedTwice,
            Self::NotOffered { .. } => RefusalCode::NotOffered,
            Self::NotOne => RefusalCode::WrongCount,
            Self::TooFew { .. } | Self::TooMany { .. } => RefusalCode::OutOfRange,
            Self::NotAField { .. } => RefusalCode::NotAField,
            Self::Field { .. } => RefusalCode::FailsCheck,
            Self::NotADial { .. } => RefusalCode::NotADial,
            Self::Notch { .. } => RefusalCode::NotANotch,
        }
    }
}

/// Why an answer was refused, as SPEC §6.5's stable code. Every port refuses
/// with the same codes, checked in the order listed here, and the corpus
/// matches on the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RefusalCode {
    /// `streaming`: the block came from a fence still streaming.
    Streaming,
    /// `noId`: the block has no id.
    NoId,
    /// `badShape`: an answer whose JSON is not an answer at all. A port that
    /// reads answers from JSON refuses with it. [`Answer`](crate::Answer)
    /// and [`StampOptions`](crate::StampOptions) are typed, so this crate
    /// never refuses with it; it is listed so a code another port sends
    /// still parses.
    BadShape,
    /// `wrongKind`: the answer is not this kind of block's answer.
    WrongKind,
    /// `notQueried`: rows offered by a function the block's `query=` does not call.
    NotQueried,
    /// `pickedTwice`: one value picked twice.
    PickedTwice,
    /// `notOffered`: a value that was not a row offered; one holding a `,` never is.
    NotOffered,
    /// `wrongCount`: no row, or several, on a select=one block.
    WrongCount,
    /// `outOfRange`: a select=many pick outside `min=`/`max=`.
    OutOfRange,
    /// `notAField`: a name that is not one of the block's fields.
    NotAField,
    /// `failsCheck`: a value its field refuses.
    FailsCheck,
    /// `notADial`: a name that is not one of the block's dials.
    NotADial,
    /// `notANotch`: a notch off the dial's track.
    NotANotch,
}

impl RefusalCode {
    pub(crate) const ALL: [Self; 13] = [
        Self::Streaming,
        Self::NoId,
        Self::BadShape,
        Self::WrongKind,
        Self::NotQueried,
        Self::PickedTwice,
        Self::NotOffered,
        Self::WrongCount,
        Self::OutOfRange,
        Self::NotAField,
        Self::FailsCheck,
        Self::NotADial,
        Self::NotANotch,
    ];

    /// The code as SPEC §6.5 and every port write it: `wrongCount`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Streaming => "streaming",
            Self::NoId => "noId",
            Self::BadShape => "badShape",
            Self::WrongKind => "wrongKind",
            Self::NotQueried => "notQueried",
            Self::PickedTwice => "pickedTwice",
            Self::NotOffered => "notOffered",
            Self::WrongCount => "wrongCount",
            Self::OutOfRange => "outOfRange",
            Self::NotAField => "notAField",
            Self::FailsCheck => "failsCheck",
            Self::NotADial => "notADial",
            Self::NotANotch => "notANotch",
        }
    }
}

/// Reads a code as [`RefusalCode::as_str`] writes it, the way another
/// port reports one: `"wrongCount"`.
///
/// ```
/// use anvil_md::RefusalCode;
///
/// assert_eq!("wrongCount".parse::<RefusalCode>(), Ok(RefusalCode::WrongCount));
/// assert!("WrongCount".parse::<RefusalCode>().is_err());
/// ```
impl FromStr for RefusalCode {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        name::read(&Self::ALL, Self::as_str, s, "refusal code")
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
