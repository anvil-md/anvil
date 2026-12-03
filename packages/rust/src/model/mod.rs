//! The document model: what a fence parses into.

mod attrs;
mod id;

use std::error::Error;
use std::fmt;
use std::str::FromStr;

pub use self::attrs::{Attr, Attrs};
pub use self::id::BlockId;
use crate::js::whole_number;
use crate::row::{Datum, Dial, Edge, Field, Node, OptionRow, Task};

/// Whether the fence a document came from had closed when it was parsed (§5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fence {
    /// The closing delimiter arrived: the blocks may be answered.
    Complete,
    /// Still streaming: draw every block, let nobody answer one yet. A block
    /// that turns clickable before its last row arrived is how someone answers
    /// a question they have not finished reading.
    Partial,
}

/// A parsed fence.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Doc {
    /// The top-level blocks. A container's contents live in its `children`.
    pub blocks: Vec<Block>,
    /// Whether the fence was complete when it was parsed.
    pub fence: Fence,
}

impl Doc {
    /// Every block, depth first: each container before the blocks it holds,
    /// in the order written.
    ///
    /// ```
    /// use anvil_md::{Fence, Kind, parse};
    ///
    /// let doc = parse("@grid\n@choice id=a\n- x\n@end\n@note\n> after", Fence::Complete);
    /// let kinds: Vec<Kind> = doc.walk().map(|b| b.kind).collect();
    /// assert_eq!(kinds, [Kind::Grid, Kind::Choice, Kind::Note]);
    /// ```
    pub fn walk(&self) -> impl Iterator<Item = &Block> + use<'_> {
        let mut stack: Vec<&Block> = self.blocks.iter().rev().collect();
        std::iter::from_fn(move || {
            let block = stack.pop()?;
            stack.extend(block.children.iter().rev());
            Some(block)
        })
    }

    /// The block a stamp's `block=` names, inside a container or not; the
    /// first in [`Doc::walk`] order when two share an id.
    ///
    /// ```
    /// use anvil_md::{Fence, parse};
    ///
    /// let doc = parse("@stack\n@choice id=env\n- prod\n@end", Fence::Complete);
    /// assert_eq!(doc.block("env").map(|b| b.options.len()), Some(1));
    /// assert!(doc.block("nope").is_none());
    /// ```
    #[must_use]
    pub fn block(&self, id: &str) -> Option<&Block> {
        self.walk()
            .find(|b| b.id.as_ref().is_some_and(|own| own.as_str() == id))
    }
}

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
    const ALL: [Self; 12] = [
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

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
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
    type Err = UnknownKind;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::from_name(name).ok_or_else(|| UnknownKind {
            name: name.to_owned(),
        })
    }
}

/// A name that is none of the twelve kinds, from [`Kind`]'s `FromStr`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnknownKind {
    /// The name as given.
    pub name: String,
}

impl fmt::Display for UnknownKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\" is not a block kind", self.name)
    }
}

impl Error for UnknownKind {}

/// One block: a header line and the rows under it.
///
/// Every row list exists on every block; the ones a kind does not draw stay
/// empty, and a row written where it means nothing earns a warning instead of
/// vanishing (§11).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Block {
    /// What the block is.
    pub kind: Kind,
    /// Its identity; `None` on a layout container, which never stamps.
    pub id: Option<BlockId>,
    /// `?` lines: the question, a card's title, a container's label.
    pub prompt: String,
    /// `:` lines: the smaller text under the prompt.
    pub subtext: String,
    /// The header's attributes.
    pub attrs: Attrs,
    /// `-` rows on @choice and @gallery.
    pub options: Vec<OptionRow>,
    /// `_` rows on @input.
    pub fields: Vec<Field>,
    /// `%` rows on @scale.
    pub dials: Vec<Dial>,
    /// `- [ ]` rows on @card and @board.
    pub tasks: Vec<Task>,
    /// `- Label | 42` rows on @chart, or its `values=` series.
    pub data: Vec<Datum>,
    /// `- [x] id | Label` rows on @flow. Nodes an edge only names are added by
    /// [`Block::flow`], not here.
    pub nodes: Vec<Node>,
    /// `- a -> b | label` rows on @flow. A block keeps at most 1600, and past
    /// the first forty segments of a chain only as many as 1 MiB of copied
    /// labels allows; the edges it does not keep still count in the caps'
    /// warnings, and the nodes they name in [`FlowLayout::dropped`](crate::FlowLayout::dropped).
    pub edges: Vec<Edge>,
    /// `+` rows, one entry per line, split into cells: a card's chip strip, or
    /// one attachment per line on a @message.
    pub meta: Vec<Vec<String>>,
    /// The blocks inside a @grid or @stack. Always empty on any other kind.
    pub children: Vec<Self>,
    /// `>` lines: a note's markdown body.
    pub prose: String,
    /// What the parser did not like, in words a renderer shows beside the
    /// block. Never empty by accident: a malformed row is warned about, never
    /// dropped in silence (§11).
    pub warnings: Vec<String>,
    /// Parsed from a [`Fence::Partial`] doc: drawn, never answered.
    streaming: bool,
    /// On a @flow, the nodes only edges it did not keep name: still dropped,
    /// so still counted in [`FlowLayout::dropped`](crate::FlowLayout::dropped).
    pub(crate) unkept_nodes: usize,
}

impl Block {
    pub(crate) const fn blank(kind: Kind) -> Self {
        Self {
            kind,
            id: None,
            prompt: String::new(),
            subtext: String::new(),
            attrs: Attrs::from_entries(Vec::new()),
            options: Vec::new(),
            fields: Vec::new(),
            dials: Vec::new(),
            tasks: Vec::new(),
            data: Vec::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            meta: Vec::new(),
            children: Vec::new(),
            prose: String::new(),
            warnings: Vec::new(),
            streaming: false,
            unkept_nodes: 0,
        }
    }

    /// Marks this block and every block it holds as parsed mid-stream, so
    /// [`Block::stamp`] refuses them. Containers nest two deep at most.
    pub(crate) fn mark_streaming(&mut self) {
        self.streaming = true;
        self.children.iter_mut().for_each(Self::mark_streaming);
    }

    pub(crate) const fn is_streaming(&self) -> bool {
        self.streaming
    }

    /// The attribute's written value, if it has one: the reference's `attrString`.
    pub(crate) fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).and_then(Attr::as_str)
    }

    /// Whether the header mentions `key` at all, bare or with a value.
    pub(crate) fn has_attr(&self, key: &str) -> bool {
        self.attrs.get(key).is_some()
    }

    /// `select=many`: checkboxes and a submit button rather than one click.
    /// Exactly `many`, as [`Block::stamp`] reads it: `select=Many` is a
    /// single select.
    #[must_use]
    pub fn is_multi(&self) -> bool {
        self.attr("select") == Some("many")
    }

    /// The notches on a @scale's track, 2 to 11: `steps=` as a whole number,
    /// clamped into that range, and 5 when it is missing or not a whole number.
    /// The parse resolves it once, warns, and writes the result back, so this
    /// reads the number the parse used; the track [`Block::stamp`] checks a
    /// notch against, and the one a renderer places the knob on.
    ///
    /// ```
    /// use anvil_md::{Fence, parse};
    ///
    /// let doc = parse("@scale id=s steps=20\n% tone | Formal | Playful", Fence::Complete);
    /// assert_eq!(doc.blocks[0].steps(), 11);
    /// assert_eq!(doc.blocks[0].attrs.get("steps").and_then(|a| a.as_str()), Some("11"));
    /// ```
    #[must_use]
    pub fn steps(&self) -> u32 {
        self.attr("steps")
            .and_then(whole_number)
            .map_or(DEFAULT_STEPS, clamp_steps)
    }

    /// How many rows a select=many pick must hold, as [`Block::stamp`] counts
    /// them: `min=` and `max=` as whole numbers (§11). `min=` is 1 when unset
    /// or not a whole number; `max=` is `None` then, meaning every row
    /// offered. A bound past `i64` saturates.
    ///
    /// ```
    /// use anvil_md::{Fence, parse};
    ///
    /// let doc = parse("@choice id=m select=many min=2 max=3\n- a\n- b\n- c\n- d", Fence::Complete);
    /// assert_eq!(doc.blocks[0].pick_bounds(), (2, Some(3)));
    ///
    /// // `2.5` and `3rows` are not whole numbers: no bound was written.
    /// let doc = parse("@choice id=m select=many min=2.5 max=3rows\n- a\n- b", Fence::Complete);
    /// assert_eq!(doc.blocks[0].pick_bounds(), (1, None));
    /// ```
    #[must_use]
    pub fn pick_bounds(&self) -> (i64, Option<i64>) {
        let read = |key| self.attr(key).and_then(whole_number);
        (read("min").unwrap_or(1), read("max"))
    }

    /// [`Block::pick_bounds`] with an unset `max=` read as `rows`.
    pub(crate) fn pick_range(&self, rows: usize) -> (i64, i64) {
        let (min, max) = self.pick_bounds();
        (min, max.unwrap_or_else(|| count(rows)))
    }
}

/// A row count as the bounds compare it.
pub(crate) fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// A track with no `steps=`, or one that is not a whole number.
pub(crate) const DEFAULT_STEPS: u32 = 5;

// The fewest and most notches a track has: one notch is no choice, and past
// eleven a human cannot tell two notches apart.
pub(crate) const MIN_STEPS: u32 = 2;
pub(crate) const MAX_STEPS: u32 = 11;

/// A whole `steps=` clamped into 2..=11, the nearer end winning (§11).
pub(crate) fn clamp_steps(n: i64) -> u32 {
    let n = n.clamp(i64::from(MIN_STEPS), i64::from(MAX_STEPS));
    // Clamped into 2..=11 above, so the conversion cannot fail.
    u32::try_from(n).unwrap_or(DEFAULT_STEPS)
}
