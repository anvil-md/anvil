//! A block header's attributes.

use std::collections::HashMap;
use std::fmt;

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
///
/// Looked up by key in constant time: a renderer reads `better=` once per
/// datum and `select=` once per row, and a header can be as long as an agent
/// makes it.
#[derive(Clone)]
pub struct Attrs {
    entries: Vec<(String, Attr)>,
    /// Each key's place in `entries`; derived from them, so neither compared
    /// nor printed (RS-PUB-9).
    index: HashMap<String, usize>,
}

impl Attrs {
    pub(crate) fn new() -> Self {
        Self {
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }

    /// The attribute written as `key`, if any.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Attr> {
        self.index.get(key).map(|&i| &self.entries[i].1)
    }

    /// Every attribute, in the order first written.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Attr)> + use<'_> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Writes one attribute: a key already written keeps its place and takes
    /// the new value, as a header written twice does.
    pub(crate) fn set(&mut self, key: &str, value: Attr) {
        match self.index.get(key) {
            Some(&i) => self.entries[i].1 = value,
            None => {
                self.index.insert(key.to_owned(), self.entries.len());
                self.entries.push((key.to_owned(), value));
            }
        }
    }
}

impl PartialEq for Attrs {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Eq for Attrs {}

impl fmt::Debug for Attrs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}
