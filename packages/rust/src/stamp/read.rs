//! A `<stamp>` read back from a turn (§6.1), with exactly the escaping
//! policy [`Stamp::to_xml`](super::Stamp::to_xml) writes (§6.2).

use std::collections::HashSet;

/// Every `<stamp>` tag in `text`, in the order written (§6.1: one tag per
/// block answered, in touch order). Attributes are the truth; the body is
/// the courtesy.
///
/// A tag is read only when it is the shape the stamp writes: double-quoted
/// attributes, a non-empty `block=` and `kind=` among them, each named once; child
/// elements, each self-closing or closed by its own name; then the body; then
/// `</stamp>`. Anything else is not a stamp and is skipped, so a label that
/// tried to close the tag and forge a second `by=` makes the tag unreadable
/// instead of letting one of the two win. `&amp;` `&quot;` `&lt;` `&gt;`
/// `&#10;` `&#13;` `&#9;` are unescaped, by character; any other `&` is kept
/// as written. Never panics, and linear in `text`.
///
/// ```
/// use anvil_md::{Answer, Fence, Kind, StampOptions, parse, read_stamps};
///
/// let doc = parse("@choice id=env\n- prod | Production \"eu\"", Fence::Complete);
/// let stamp = doc.blocks[0].stamp(&Answer::Pick(vec!["prod".to_owned()]), &StampOptions::new().by("Ana"))?;
/// let turn = format!("Here you go.\n{}", stamp.to_xml());
///
/// let tags = read_stamps(&turn);
/// assert_eq!(tags.len(), 1);
/// assert_eq!(tags[0].block(), "env");
/// assert_eq!(tags[0].kind().parse::<Kind>(), Ok(Kind::Choice));
/// assert_eq!(tags[0].attr("label"), Some("Production \"eu\""));
/// assert_eq!(tags[0].attr("by"), Some("Ana"));
/// assert_eq!(tags[0].body(), "I picked Production \"eu\".");
/// # Ok::<(), anvil_md::Refusal>(())
/// ```
#[must_use]
pub fn read_stamps(text: &str) -> Vec<StampTag> {
    const OPEN: &str = "<stamp";
    let mut tags = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find(OPEN) {
        let at = from + found;
        let mut reader = Reader {
            text,
            at: at + OPEN.len(),
        };
        match reader.stamp() {
            Some(tag) => {
                tags.push(tag);
                from = reader.at;
            }
            None => from = at + OPEN.len(),
        }
    }
    tags
}

/// One `<stamp>` tag as written, unescaped. See [`read_stamps`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StampTag {
    /// Every attribute in the order written; `block` and `kind` among them.
    attrs: Vec<(String, String)>,
    children: Vec<StampElement>,
    body: String,
}

impl StampTag {
    /// `block=`: the id of the block answered.
    #[must_use]
    pub fn block(&self) -> &str {
        self.attr("block").unwrap_or_default()
    }

    /// `kind=`, as written: a `&str`, where [`Stamp::kind`](crate::Stamp::kind)
    /// is a [`Kind`](crate::Kind), because a stamp read back may carry a kind
    /// no block here has (§6.2 lists `upload`, `link`, `order`, `connect`).
    /// One this crate parses reads back with `kind().parse::<Kind>()`.
    #[must_use]
    pub fn kind(&self) -> &str {
        self.attr("kind").unwrap_or_default()
    }

    /// An attribute's value, unescaped.
    #[must_use]
    pub fn attr(&self, key: &str) -> Option<&str> {
        find(&self.attrs, key)
    }

    /// Every attribute, unescaped, in the order written.
    pub fn attrs(&self) -> impl Iterator<Item = (&str, &str)> + use<'_> {
        pairs(&self.attrs)
    }

    /// The elements inside the tag, in order: `<offered>`, `<field>`, `<dial>`.
    #[must_use]
    pub fn children(&self) -> &[StampElement] {
        &self.children
    }

    /// The sentence after the children, unescaped and trimmed; empty when
    /// there is none.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }
}

/// An element inside a `<stamp>`: an `<offered/>` row, a `<field>`, a
/// `<dial/>`, or another kind's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StampElement {
    name: String,
    attrs: Vec<(String, String)>,
    text: Option<String>,
}

impl StampElement {
    /// The element's name: `offered`, `field`, `dial`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// An attribute's value, unescaped.
    #[must_use]
    pub fn attr(&self, key: &str) -> Option<&str> {
        find(&self.attrs, key)
    }

    /// Every attribute, unescaped, in the order written.
    pub fn attrs(&self) -> impl Iterator<Item = (&str, &str)> + use<'_> {
        pairs(&self.attrs)
    }

    /// The text between its tags, unescaped and as written; `None` for a
    /// self-closing element.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }
}

fn find<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn pairs(attrs: &[(String, String)]) -> impl Iterator<Item = (&str, &str)> {
    attrs.iter().map(|(k, v)| (k.as_str(), v.as_str()))
}

/// XML's white space: what separates attributes and pads the body.
const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// A cursor over the text. Every delimiter it looks for is ASCII, which in
/// UTF-8 never occurs inside another character, so a scan by byte is a scan
/// by character: a combining mark after `"` does not hide the quote.
struct Reader<'t> {
    text: &'t str,
    at: usize,
}

/// Attributes and whether the tag closed itself (`/>`).
type Opened = (Vec<(String, String)>, bool);

impl<'t> Reader<'t> {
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
    fn stamp(&mut self) -> Option<StampTag> {
        let (attrs, closed) = self.attrs()?;
        let named = |key| find(&attrs, key).is_some_and(|v| !v.is_empty());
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
                return Some((attrs, false));
            }
            if self.eat("/>") {
                return Some((attrs, true));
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
