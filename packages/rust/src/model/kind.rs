//! What a block is.

use std::str::FromStr;

use crate::name::{self, UnknownName};

/// What a block is. The set is closed on purpose (SPEC §2); a header naming
/// anything else parses as a warned [`Kind::Note`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// `@choice`: one-of-N or many-of-N text rows.
    Choice,
    /// `@gallery`: the same rows, drawn as images, swatches, typefaces or cards.
    Gallery,
    /// `@input`: typed fields.
    Input,
    /// `@scale`: sliders between two named poles.
    Scale,
    /// `@note`: prose. Also what an unknown kind or a stray `@end` becomes.
    Note,
    /// `@card`: one work item with counted progress; a question once `ask=` is set.
    Card,
    /// `@board`: task rows in lanes.
    Board,
    /// `@message`: a message an agent proposes to send.
    Message,
    /// `@chart`: one series of numbers.
    Chart,
    /// `@flow`: steps and arrows.
    Flow,
    /// `@grid`: a layout container, up to N columns.
    Grid,
    /// `@stack`: a layout container, one column.
    Stack,
}

impl Kind {
    pub(crate) const ALL: [Self; 12] = [
        Self::Choice,
        Self::Gallery,
        Self::Input,
        Self::Scale,
        Self::Note,
        Self::Card,
        Self::Board,
        Self::Message,
        Self::Chart,
        Self::Flow,
        Self::Grid,
        Self::Stack,
    ];

    /// The name as written after `@`, and as a stamp's `kind=` carries it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Choice => "choice",
            Self::Gallery => "gallery",
            Self::Input => "input",
            Self::Scale => "scale",
            Self::Note => "note",
            Self::Card => "card",
            Self::Board => "board",
            Self::Message => "message",
            Self::Chart => "chart",
            Self::Flow => "flow",
            Self::Grid => "grid",
            Self::Stack => "stack",
        }
    }

    /// A layout container: holds blocks, has no id, can never be answered (§4.14).
    #[must_use]
    pub const fn is_container(self) -> bool {
        matches!(self, Self::Grid | Self::Stack)
    }

    /// The kinds whose rows a human picks: the only ones a pick stamps, a
    /// `query=` fills (§4.1.2) and `default=` pre-checks (§4.1.3).
    pub(crate) const fn picks(self) -> bool {
        matches!(self, Self::Choice | Self::Gallery)
    }
}

/// Reads a kind's name as [`Kind::as_str`] writes it, the `kind=` a stamp
/// carries: lowercase, no `@`.
///
/// ```
/// use anvil_md::Kind;
///
/// assert_eq!("scale".parse::<Kind>(), Ok(Kind::Scale));
/// assert!("@scale".parse::<Kind>().is_err());
/// assert!("Scale".parse::<Kind>().is_err());
/// ```
impl FromStr for Kind {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        name::read(&Self::ALL, Self::as_str, s, "block kind")
    }
}
