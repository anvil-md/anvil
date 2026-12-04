//! The rows under a block header, one type per row shape (SPEC §3.1). The
//! rows a human answers live here; the rows a block draws, in `figure`.

mod figure;

use std::str::FromStr;

pub use self::figure::{Better, Datum, Edge, Node, Shape, Was};
use crate::check::Checks;
use crate::name::{self, UnknownName};

/// A `-` row on a @choice or @gallery: one thing a human can pick.
///
/// Whether a stamp can name a row by this value (§4.1). A stamp lists picks
/// with commas (`values="a,b"`), so a value holding one reads back as two
/// rows: such a row is never drawn, never taken from a function, and never
/// picked.
pub(crate) fn pickable_value(value: &str) -> bool {
    !value.contains(',')
}

/// `- [!]value | Label | hint | img=… | swatch=… | font=… | sample=… | alt=…`.
/// The trailing `key=value` cells are unordered (§3.2). An empty one reads
/// as absent.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OptionRow {
    /// What a stamp's `value=` carries.
    pub value: String,
    /// What the human reads; the value when the row gave no label.
    pub label: String,
    /// The third cell, shown beside the label.
    pub hint: Option<String>,
    /// `- !value`: this one row is destructive.
    pub danger: bool,
    /// `img=`, as written. A renderer allowlists it (§8.3) before drawing it.
    pub img: Option<String>,
    /// `swatch=`, the colors in order, as written. Allowlisted when drawn (§8.3).
    pub swatch: Vec<String>,
    /// `font=`, as written. Allowlisted when drawn (§8.3).
    pub font: Option<String>,
    /// `sample=`: the text a typeface card shows.
    pub sample: Option<String>,
    /// `alt=`: the row's accessible name, when its face says nothing to a
    /// screen reader (§9.13).
    pub alt: Option<String>,
}

impl OptionRow {
    /// A row with only a value, labeled with it, as `- value` parses; set
    /// the other fields on the result. How a host builds the rows it hands
    /// [`StampOptions::offered`](crate::StampOptions::offered) when it did not
    /// read them with [`LiveRows`](crate::LiveRows).
    ///
    /// ```
    /// use anvil_md::OptionRow;
    ///
    /// let mut row = OptionRow::new("prod");
    /// row.label = "Production".to_owned();
    /// assert_eq!((row.value.as_str(), row.accessible_name()), ("prod", "Production"));
    /// ```
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        let value = value.into();
        Self {
            label: value.clone(),
            value,
            hint: None,
            danger: false,
            img: None,
            swatch: Vec::new(),
            font: None,
            sample: None,
            alt: None,
        }
    }

    /// The row's accessible name: its `alt=`, else its label (§9.13).
    #[must_use]
    pub fn accessible_name(&self) -> &str {
        match self.alt.as_deref().map(crate::js::trim) {
            Some(alt) if !alt.is_empty() => alt,
            _ => &self.label,
        }
    }
}

/// What a field holds, and so how its value is checked (§4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FieldType {
    /// One line of text. Also what an unknown type falls back to, with a warning.
    Text,
    /// Several lines of text.
    LongText,
    /// A decimal number.
    Number,
    /// A switch: `"true"` or `"false"`.
    Bool,
    /// Text the stamp masks (§7.6).
    Secret,
    /// A file system path.
    Path,
    /// An `http(s)` address.
    Url,
    /// A `YYYY-MM-DD` date.
    Date,
    /// An address with one `@` and a dotted domain.
    Email,
}

impl FieldType {
    pub(crate) const ALL: [Self; 9] = [
        Self::Text,
        Self::LongText,
        Self::Number,
        Self::Bool,
        Self::Secret,
        Self::Path,
        Self::Url,
        Self::Date,
        Self::Email,
    ];

    /// The name as written in a field row.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::LongText => "longtext",
            Self::Number => "number",
            Self::Bool => "bool",
            Self::Secret => "secret",
            Self::Path => "path",
            Self::Url => "url",
            Self::Date => "date",
            Self::Email => "email",
        }
    }
}

/// Reads the name [`FieldType::as_str`] writes, exactly: `"Text"` is not
/// one. A field row reads its type in any case.
impl FromStr for FieldType {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        name::read(&Self::ALL, Self::as_str, s, "field type")
    }
}

/// A `_` row on an @input: `_ name[*] | type | Label | placeholder | min= | max= | pattern= | error=`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Field {
    /// The name a stamp's `<field name=…>` carries.
    pub name: String,
    /// The type, after the fallback to [`FieldType::Text`].
    pub kind: FieldType,
    /// The label; the name, title-cased, when the row gave none.
    pub label: String,
    /// The fourth cell.
    pub placeholder: Option<String>,
    /// `name*`: the field must be filled, or a required switch must be on.
    pub required: bool,
    /// The checks that survived the parse (§4.3.1).
    pub checks: Checks,
}

/// A `%` row on a @scale: `% name | leftPole | rightPole | default`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Dial {
    /// The name a stamp's `<dial name=…>` carries.
    pub name: String,
    /// The left pole; "Less" when the row gave none.
    pub left: String,
    /// The right pole; "More" when the row gave none.
    pub right: String,
    /// The starting notch, 1-based and clamped into the block's `steps=`.
    pub value: u32,
}

/// The state a task's checkbox says it is in (§4.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TaskState {
    /// `[ ]`: not started.
    Todo,
    /// `[~]`, or `[/]` and `[-]`: in flight.
    Flight,
    /// `[x]`: done.
    Done,
    /// `[!]`: blocked.
    Blocked,
}

impl TaskState {
    pub(crate) const ALL: [Self; 4] = [Self::Todo, Self::Flight, Self::Done, Self::Blocked];

    /// The state's name, as the reference spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Flight => "flight",
            Self::Done => "done",
            Self::Blocked => "blocked",
        }
    }

    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Todo => 0,
            Self::Flight => 1,
            Self::Done => 2,
            Self::Blocked => 3,
        }
    }

    /// The state a box character spells. Markdown's task list, plus the two
    /// in-flight spellings editors that extend it use.
    pub(crate) fn from_box(c: &str) -> Option<Self> {
        match c {
            " " | "" => Some(Self::Todo),
            "x" | "X" => Some(Self::Done),
            "~" | "/" | "-" => Some(Self::Flight),
            "!" => Some(Self::Blocked),
            _ => None,
        }
    }
}

/// Reads the name [`TaskState::as_str`] writes (`"flight"`), never a box
/// character (`"~"`).
impl FromStr for TaskState {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        name::read(&Self::ALL, Self::as_str, s, "task state")
    }
}

/// A `- [x] ref | Label | meta` row on a @card or @board: an option that
/// already has an answer, so the same cells with a box in front.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Task {
    /// What the box says.
    pub state: TaskState,
    /// The first cell, the spec's `ref`: the stable handle a card's stamp
    /// carries. Never empty; a `String` for the reason [`Node::id`] is.
    pub reference: String,
    /// The label; the reference when the row gave none.
    pub label: String,
    /// The third cell, without the rollup count when it ended in one.
    pub meta: String,
    /// The `>` lines under this row.
    pub detail: String,
    /// The child's own `n/m`, when the meta cell ended in one after a `·` or `,`.
    pub rollup: Option<Rollup>,
}

/// A child's own count, `n/m`, read off a task's meta cell (§4.12.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Rollup {
    /// How many of the child's parts are done.
    pub done: u32,
    /// How many parts it has. Never below `done`: a row claiming more is refused.
    pub total: u32,
}
