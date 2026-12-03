//! The document model: what a fence parses into.

use std::fmt;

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

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }
}

/// A block's identity: the `block=` a stamp carries.
///
/// Authored with `id=`, or derived from the block's kind and content, never
/// its position, so it survives a re-render and a reload (§11). A derived id
/// is the reference parser's, hash for hash: another client's stamp names it.
///
/// Two ids are equal when their text is: the text is all a stamp carries, so
/// an authored id that spells a derived one names the same block on the wire.
#[derive(Clone, Debug)]
pub struct BlockId {
    text: String,
    derived: bool,
}

impl PartialEq for BlockId {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for BlockId {}

impl std::hash::Hash for BlockId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl BlockId {
    pub(crate) const fn new(text: String, derived: bool) -> Self {
        Self { text, derived }
    }

    /// The id as a stamp writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// True when the id was derived from the content rather than written.
    #[must_use]
    pub const fn is_derived(&self) -> bool {
        self.derived
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// One header attribute's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attr {
    /// Written bare, `danger`: the attribute is on.
    Bare,
    /// Written `key=value`, `key="quoted value"` or `key='quoted value'`.
    Value(String),
}

impl Attr {
    /// The written value; `None` for a bare attribute.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Bare => None,
            Self::Value(value) => Some(value),
        }
    }
}

/// A block header's attributes, in the order first written. A key written
/// twice keeps its first place and its last value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attrs {
    entries: Vec<(String, Attr)>,
}

impl Attrs {
    pub(crate) const fn from_entries(entries: Vec<(String, Attr)>) -> Self {
        Self { entries }
    }

    /// The attribute written as `key`, if any.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Attr> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Every attribute, in the order first written.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Attr)> + use<'_> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Overwrites one attribute; the parser's own write-backs only.
    pub(crate) fn set(&mut self, key: &str, value: Attr) {
        match self.entries.iter_mut().find(|(k, _)| k == key) {
            Some((_, slot)) => *slot = value,
            None => self.entries.push((key.to_owned(), value)),
        }
    }
}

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
    /// warnings.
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

    /// The notches on a @scale's track, 2 to 11: `steps=` read the way
    /// `parseInt` reads it (`7abc` is 7), and 5 when it is missing or out of
    /// range, which the parse warns about and writes back. The track
    /// [`Block::stamp`] checks a notch against.
    #[must_use]
    pub fn steps(&self) -> u32 {
        self.attr("steps")
            .and_then(valid_steps)
            .unwrap_or(DEFAULT_STEPS)
    }

    /// How many rows a select=many pick must hold, as [`Block::stamp`] counts
    /// them: `min=` and `max=` read the way `parseInt` reads them. `min=` is 1
    /// when unset; `max=` is `None` when unset, meaning every row offered. A
    /// bound past `i64` saturates.
    ///
    /// ```
    /// use anvil_md::{Fence, parse};
    ///
    /// let doc = parse("@choice id=m select=many min=2 max=3rows\n- a\n- b\n- c\n- d", Fence::Complete);
    /// assert_eq!(doc.blocks[0].pick_bounds(), (2, Some(3)));
    /// ```
    #[must_use]
    pub fn pick_bounds(&self) -> (i64, Option<i64>) {
        let read = |key| {
            self.attr(key)
                .and_then(crate::js::parse_int)
                .filter(|n| n.is_finite())
                // `as` saturates, which is the reading wanted past i64.
                .map(|n| n as i64)
        };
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

/// A track with no `steps=`, or one out of range.
pub(crate) const DEFAULT_STEPS: u32 = 5;

/// `steps=` as `parseInt` reads it, when it is 2 to 11: one notch is no
/// choice, and past eleven a human cannot tell two notches apart.
pub(crate) fn valid_steps(raw: &str) -> Option<u32> {
    crate::js::parse_int(raw)
        .filter(|n| (2.0..=11.0).contains(n))
        .map(|n| n as u32)
}
