//! The rows a @chart or a @flow draws.

use std::str::FromStr;

use super::TaskState;
use crate::name::{self, UnknownName};

/// Which way a number has to move to be good news (§4.16.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Better {
    /// Higher is better.
    Up,
    /// Lower is better.
    Down,
}

impl Better {
    pub(crate) const ALL: [Self; 2] = [Self::Up, Self::Down];

    /// The direction's name, as written in `better=`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    /// `better=up|down` as a header writes it: trimmed, any case. Anything
    /// else is nobody saying.
    pub(crate) fn read(raw: &str) -> Option<Self> {
        crate::js::trim(raw).to_lowercase().parse().ok()
    }
}

/// Reads the name [`Better::as_str`] writes, exactly: `"Up"` is not one.
impl FromStr for Better {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        name::read(&Self::ALL, Self::as_str, s, "direction")
    }
}

/// A `- Label | 42 | note` row on a @chart, or one entry of `values=`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Datum {
    /// The first cell; empty for a bare series point.
    pub label: String,
    /// The number the shape is drawn from.
    pub value: f64,
    /// The third cell.
    pub note: String,
    /// The text the value was read from, and what a renderer prints: `4.8k`,
    /// never `4800` (§4.16.1).
    pub raw: String,
    /// `was=`: the value this one is compared with (§4.16.5).
    pub was: Option<Was>,
    /// `better=` on this row, overriding the block's.
    pub better: Option<Better>,
}

/// A datum's `was=`: the number and the text it was read from.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Was {
    /// The earlier value.
    pub value: f64,
    /// The text it was read from.
    pub raw: String,
}

/// The outline a flow node is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Shape {
    /// A box: the default, and what an unknown shape falls back to.
    Box,
    /// Rounded ends.
    Round,
    /// A decision.
    Diamond,
}

impl Shape {
    pub(crate) const ALL: [Self; 3] = [Self::Box, Self::Round, Self::Diamond];

    /// The name as written in `shape=`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::Round => "round",
            Self::Diamond => "diamond",
        }
    }
}

/// Reads the name [`Shape::as_str`] writes, exactly: `"Box"` is not one.
impl FromStr for Shape {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        name::read(&Self::ALL, Self::as_str, s, "flow shape")
    }
}

/// A flow node: declared by a `- [x] id | Label | note` row, or implied by an
/// edge that names it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Node {
    /// What edges name it by: the agent's text, never empty.
    ///
    /// A `String` on purpose, as are [`Edge::from`], [`Edge::to`] and
    /// [`Task::reference`](crate::Task::reference): the text is read-only
    /// here, its one rule (non-empty) is guaranteed by the parse, and the only
    /// way it travels back to the agent is inside an [`Answer`](crate::Answer),
    /// which [`Block::stamp`](crate::Block::stamp) checks against the block.
    pub id: String,
    /// The label; the id when none was given.
    pub label: String,
    /// The second line in the chip.
    pub note: String,
    /// The same box a task row carries, meaning the same thing.
    pub state: TaskState,
    /// Its outline.
    pub shape: Shape,
    /// False for a node only an edge named.
    pub declared: bool,
}

impl Node {
    pub(crate) fn implied(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            label: id.to_owned(),
            note: String::new(),
            state: TaskState::Todo,
            shape: Shape::Box,
            declared: false,
        }
    }
}

/// A `- a -> b | label` row on a @flow. A chain, `a -> b -> c`, is one row and
/// several edges.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Edge {
    /// The node it leaves, by its [`Node::id`]; never empty.
    pub from: String,
    /// The node it reaches, by its [`Node::id`]; never empty.
    pub to: String,
    /// The second cell; a chain shares one label across its segments.
    pub label: String,
    /// Written ` -- `: a relation with no direction.
    pub undirected: bool,
}
