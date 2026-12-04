//! The cursor [`read_stamps`](super::read_stamps) reads a tag with, and the
//! inverse of the stamp's escaping.

use std::collections::HashSet;

use super::{Attributes, StampElement, StampTag};

/// XML's white space: what separates attributes and pads the body.
const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// A cursor over the text. Every delimiter it looks for is ASCII, which in
/// UTF-8 never occurs inside another character, so a scan by byte is a scan
/// by character: a combining mark after `"` does not hide the quote.
pub(super) struct Reader<'t> {
    text: &'t str,
    at: usize,
}

/// Attributes and whether the tag closed itself (`/>`).
type Opened = (Attributes, bool);

impl<'t> Reader<'t> {
    pub(super) const fn new(text: &'t str, at: usize) -> Self {
        Self { text, at }
    }

    /// Where the cursor stands: past the tag once [`Reader::stamp`] read one.
    pub(super) const fn at(&self) -> usize {
        self.at
    }

    fn rest(&self) -> &'t str {
        &self.text[self.at..]
    }

    fn eat(&mut self, s: &str) -> bool {
        let found = self.rest().starts_with(s);
        if found {
            self.at += s.len();
        }
        found
    }

    fn space(&mut self) -> bool {
        let rest = self.rest();
        let skipped = rest.len() - rest.trim_start_matches(is_space).len();
        self.at += skipped;
        skipped > 0
    }

    fn name(&mut self) -> Option<&'t str> {
        let rest = self.rest();
        let end = rest
            .find(|c: char| is_space(c) || "=></\"'&".contains(c))
            .unwrap_or(rest.len());
        self.at += end;
        (end > 0).then(|| &rest[..end])
    }

    /// A stamp after its `<stamp`: attributes, children, body, `</stamp>`.
    /// A `block=` or `kind=` that is empty once trimmed names nothing, as an
    /// id that is empty once trimmed is no id (SPEC 11), so it refuses the tag.
    pub(super) fn stamp(&mut self) -> Option<StampTag> {
        let (attrs, closed) = self.attrs()?;
        let named = |key| {
            attrs
                .get(key)
                .is_some_and(|v| !crate::js::trim(v).is_empty())
        };
        if closed || !named("block") || !named("kind") {
            return None;
        }
        let mut children = Vec::new();
        loop {
            self.space();
            if self.rest().starts_with("</") || !self.eat("<") {
                break;
            }
            children.push(self.element()?);
        }
        // The body runs to the next `<`, which must close the stamp: the
        // stamp escapes every `<` it writes in a body.
        let end = self.rest().find('<')?;
        let body = unescape(self.rest()[..end].trim_matches(is_space));
        self.at += end;
        self.close("stamp")?;
        Some(StampTag {
            attrs,
            children,
            body,
        })
    }

    /// A child after its `<`. A nested `stamp` is refused: a second reader
    /// would take it for a tag of its own.
    fn element(&mut self) -> Option<StampElement> {
        let name = self.name().filter(|name| *name != "stamp")?;
        let (attrs, closed) = self.attrs()?;
        let text = if closed {
            None
        } else {
            let end = self.rest().find('<')?;
            let text = unescape(&self.rest()[..end]);
            self.at += end;
            self.close(name)?;
            Some(text)
        };
        Some(StampElement {
            name: name.to_owned(),
            attrs,
            text,
        })
    }

    /// `</name>`, white space allowed before the `>`.
    fn close(&mut self, name: &str) -> Option<()> {
        if !(self.eat("</") && self.eat(name)) {
            return None;
        }
        self.space();
        self.eat(">").then_some(())
    }

    /// `key="value"` pairs, each after white space, to `>` or `/>`. A key
    /// written twice refuses the tag: the second is how a forged attribute
    /// reads, and neither copy can be trusted.
    fn attrs(&mut self) -> Option<Opened> {
        let mut attrs = Vec::new();
        let mut keys = HashSet::new();
        loop {
            let spaced = self.space();
            if self.eat(">") {
                return Some((Attributes(attrs), false));
            }
            if self.eat("/>") {
                return Some((Attributes(attrs), true));
            }
            if !spaced {
                return None;
            }
            let key = self.name()?;
            self.space();
            if !self.eat("=") {
                return None;
            }
            self.space();
            if !self.eat("\"") {
                return None;
            }
            let end = self.rest().find('"')?;
            let raw = &self.rest()[..end];
            // XML refuses `<` in an attribute value, and the stamp escapes it.
            if raw.contains('<') || !keys.insert(key) {
                return None;
            }
            self.at += end + 1;
            attrs.push((key.to_owned(), unescape(raw)));
        }
    }
}

/// The inverse of the stamp's escaping, entity by entity; an `&` that opens
/// none of them is kept as written.
fn unescape(s: &str) -> String {
    const ENTITIES: [(&str, char); 7] = [
        ("&amp;", '&'),
        ("&quot;", '"'),
        ("&lt;", '<'),
        ("&gt;", '>'),
        ("&#10;", '\n'),
        ("&#13;", '\r'),
        ("&#9;", '\t'),
    ];
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match ENTITIES.iter().find(|(entity, _)| rest.starts_with(entity)) {
            Some((entity, c)) => {
                out.push(*c);
                rest = &rest[entity.len()..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_is_the_inverse_and_keeps_an_unknown_entity() {
        assert_eq!(
            unescape("a&amp;b&quot;&lt;&gt;&#10;&#13;&#9;"),
            "a&b\"<>\n\r\t"
        );
        assert_eq!(unescape("&amp;lt;"), "&lt;");
        assert_eq!(unescape("&apos; &#x41; & &"), "&apos; &#x41; & &");
        assert_eq!(unescape("é&quot;\u{301}"), "é\"\u{301}");
    }
}
