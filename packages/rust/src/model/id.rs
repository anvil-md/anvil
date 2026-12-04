//! A block's identity.

use std::fmt;

/// A block's identity: the `block=` a stamp carries.
///
/// Authored with `id=`, or derived from the block's kind and content, never
/// its position, so it survives a re-render and a reload (§11). A derived id
/// is the reference parser's, hash for hash: another client's stamp names it.
/// An `id=` that is empty once trimmed, or holds a C0 control or DEL, is no
/// id and the block derives one, so a stamp's `block=` reads back as the id
/// the block was given.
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
