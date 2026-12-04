//! The document model: what a fence parses into.

mod attrs;
mod id;
mod kind;

pub use self::attrs::{Attr, Attrs};
pub use self::id::BlockId;
pub use self::kind::Kind;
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
    pub(crate) fn blank(kind: Kind) -> Self {
        Self {
            kind,
            id: None,
            prompt: String::new(),
            subtext: String::new(),
            attrs: Attrs::new(),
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

    /// The header attribute `key`'s written value, if it has one: `None` when
    /// the header does not mention `key` or writes it bare (`danger`). What
    /// [`Block::attrs`] holds, read the way a renderer reads `label=` or `unit=`.
    ///
    /// ```
    /// use anvil_md::{Fence, parse};
    ///
    /// let doc = parse("@note id=n tone=warn danger\n> careful", Fence::Complete);
    /// assert_eq!(doc.blocks[0].attr("tone"), Some("warn"));
    /// assert_eq!(doc.blocks[0].attr("danger"), None);
    /// assert_eq!(doc.blocks[0].attr("unit"), None);
    /// ```
    #[must_use]
    pub fn attr(&self, key: &str) -> Option<&str> {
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
            .map_or(DEFAULT_STEPS, |n| clamp_whole(n, MIN_STEPS, MAX_STEPS))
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

/// A whole number clamped into `low..=high`, the nearer end winning (§11):
/// a `steps=` into 2..=11, a dial's default onto its track.
pub(crate) fn clamp_whole(n: i64, low: u32, high: u32) -> u32 {
    let n = n.max(i64::from(low)).min(i64::from(high));
    // Between two u32s after the clamp, so the conversion cannot fail.
    u32::try_from(n).unwrap_or(low)
}
