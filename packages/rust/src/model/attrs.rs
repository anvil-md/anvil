//! A block header's attributes.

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
