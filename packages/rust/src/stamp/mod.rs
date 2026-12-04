//! The stamp (§6): what a client sends back when a human answers a block.
//!
//! One serializer and one escaping policy (§6.2), held to the same literals
//! as the TypeScript and Swift ports, so every client writes the same bytes.
//! An answer is untrusted input, perhaps from another renderer, so it is
//! checked against the block: a value nobody was offered, two picks on a
//! select=one, a field that fails its own check (§4.3.1), a notch off the
//! track are refused.

mod answer;
mod child;
mod read;
mod refusal;

use std::collections::BTreeMap;
use std::fmt;

pub use self::read::{StampElement, StampTag, Turn, read_stamps, read_turn};
pub use self::refusal::{Refusal, RefusalCode};
use crate::model::Kind;
use crate::row::OptionRow;

/// What a secret field's value is replaced with, in the record, the receipt
/// and the tag (§7.6).
pub const STAMP_MASK: &str = "••••••";

/// What a human did to a block.
///
/// ```
/// use std::collections::BTreeMap;
///
/// use anvil_md::{Answer, Fence, StampOptions, parse};
///
/// let doc = parse("@scale id=tone steps=5\n% formal | Formal | Playful | 2", Fence::Complete);
/// let answer = Answer::Scale(BTreeMap::from([("formal".to_owned(), 4)]));
/// let stamp = doc.blocks[0].stamp(&answer, &StampOptions::new())?;
/// assert!(stamp.to_xml().contains("<dial name=\"formal\" value=\"4\" norm=\"0.75\" poles=\"Formal|Playful\"/>"));
/// # Ok::<(), anvil_md::Refusal>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Answer {
    /// @choice or @gallery: the picked row values; one on select=one.
    Pick(Vec<String>),
    /// @input: a value per field name. A secret is masked by the stamp, not
    /// the caller, and `Debug` prints the names only. A pre-set switch left
    /// out keeps its default.
    Input(BTreeMap<String, String>),
    /// @scale: a 1-based notch per dial name. A dial left out keeps its default.
    Scale(BTreeMap<String, i64>),
}

// An @input answer may hold a secret, and hosts log answers: its Debug names
// the fields and never prints a value (RS-PUB-8).
impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pick(values) => f.debug_tuple("Pick").field(values).finish(),
            Self::Input(fields) => f
                .debug_tuple("Input")
                .field(&fields.keys().collect::<Vec<_>>())
                .finish(),
            Self::Scale(notches) => f.debug_tuple("Scale").field(notches).finish(),
        }
    }
}

/// The rows a live block showed (§4.1.2), when they were not the written ones.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Offered {
    function: String,
    rows: Vec<OptionRow>,
}

/// How to write a stamp: when, by whom, the courtesy sentence, and the rows
/// a live block offered. Every part is optional.
///
/// ```
/// use anvil_md::{Answer, Fence, Json, LiveRows, StampOptions, parse};
///
/// let doc = parse("@choice id=slot query=\"calendar.free\"\n- morning | Morning", Fence::Complete);
/// let rows = LiveRows::read(&Json::Array(vec![Json::Object(
///     [("value".to_owned(), Json::String("1000".to_owned()))].into(),
/// )]));
/// let options = StampOptions::new()
///     .at("2026-11-12T14:02:00Z")
///     .by("Ana")
///     .offered("calendar.free", rows.options);
/// let stamp = doc.blocks[0].stamp(&Answer::Pick(vec!["1000".to_owned()]), &options)?;
/// assert!(stamp.to_xml().contains("query=\"calendar.free\" at=\"2026-11-12T14:02:00Z\" by=\"Ana\">"));
/// # Ok::<(), anvil_md::Refusal>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StampOptions {
    at: Option<String>,
    by: Option<String>,
    body: Option<String>,
    offered: Option<Offered>,
}

impl StampOptions {
    /// No time, no author, the default sentence, the written rows.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// When the human answered, ISO 8601.
    #[must_use]
    pub fn at(mut self, at: impl Into<String>) -> Self {
        self.at = Some(at.into());
        self
    }

    /// Who answered, where more than one human can act.
    #[must_use]
    pub fn by(mut self, by: impl Into<String>) -> Self {
        self.by = Some(by.into());
        self
    }

    /// The sentence a human would have typed, in place of the default one.
    /// Empty writes no body line.
    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// The rows a live block offered and the function they came from: a pick
    /// is checked against these, and the stamp records every one (§4.1.2).
    /// `function` must be the one the block's `query=` calls, or the stamp
    /// refuses with [`Refusal::NotQueried`].
    #[must_use]
    pub fn offered(mut self, function: impl Into<String>, rows: Vec<OptionRow>) -> Self {
        self.offered = Some(Offered {
            function: function.into(),
            rows,
        });
        self
    }
}

/// Attributes in wire order.
type Pairs = Vec<(&'static str, String)>;

/// One element inside the stamp: an `<offered>`, `<field>` or `<dial>`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Child {
    name: &'static str,
    attrs: Pairs,
    /// Text content; `None` writes a self-closing element.
    text: Option<String>,
}

/// A human's answer to one block, ready for the wire (§6.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    block: String,
    kind: Kind,
    /// The payload in wire order, `at` and `by` last.
    attrs: Pairs,
    children: Vec<Child>,
    /// Empty writes no body line.
    body: String,
}

impl Stamp {
    /// The id of the block answered.
    #[must_use]
    pub fn block(&self) -> &str {
        &self.block
    }

    /// The kind of the block answered. A [`Kind`], where
    /// [`StampTag::kind`] is a `&str`: a stamp written here answers a block
    /// this crate parsed, so its kind is one of the twelve, while a stamp read
    /// back may carry a kind no block here has (§6.2's `upload`, `link`).
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// The wire form, exactly as §6.1 specifies it, with one escaping policy
    /// (§6.2): `&`, `"`, `<` and `>` in every attribute value and text, and
    /// a line feed or a tab in an attribute value as `&#10;` or `&#9;`, which
    /// an XML reader would otherwise fold into a space, and a return as
    /// `&#13;` everywhere, which it would read as a line feed. Every other C0
    /// control character, and DEL, is written U+FFFD everywhere.
    /// [`read_stamps`](crate::read_stamps) undoes the entities; a replaced
    /// control character stays U+FFFD.
    #[must_use]
    pub fn to_xml(&self) -> String {
        let mut out = String::from("<stamp");
        write_attrs(
            &mut out,
            [("block", self.block.as_str()), ("kind", self.kind.as_str())]
                .into_iter()
                .chain(self.attrs.iter().map(|(k, v)| (*k, v.as_str()))),
        );
        out.push('>');
        for child in &self.children {
            out.push_str("\n  <");
            out.push_str(child.name);
            write_attrs(&mut out, child.attrs.iter().map(|(k, v)| (*k, v.as_str())));
            match &child.text {
                None => out.push_str("/>"),
                Some(text) => {
                    out.push('>');
                    escape(&mut out, text, Within::Text);
                    out.push_str("</");
                    out.push_str(child.name);
                    out.push('>');
                }
            }
        }
        if !self.body.is_empty() {
            out.push('\n');
            escape(&mut out, &self.body, Within::Text);
        }
        out.push_str("\n</stamp>");
        out
    }
}

fn write_attrs<'a>(out: &mut String, attrs: impl Iterator<Item = (&'a str, &'a str)>) {
    for (key, value) in attrs {
        out.push(' ');
        out.push_str(key);
        out.push_str("=\"");
        escape(out, value, Within::Attr);
        out.push('"');
    }
}

/// Where escaped text lands: an attribute value also escapes the tab and
/// line feed an XML reader normalizes to a space there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Within {
    Attr,
    Text,
}

/// The one escaping policy (§6.2), per character: a delimiter under a
/// combining mark is still a delimiter to an XML reader. A return is
/// `&#13;` everywhere, as XML reads a raw one as a line feed; a tab and a
/// line feed are escaped in an attribute value only. Every other C0
/// control, and DEL, is written U+FFFD everywhere: no XML document may hold
/// one, and an ESC pasted into a field reaches a terminal as a command.
fn escape(out: &mut String, s: &str, within: Within) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            '\n' if within == Within::Attr => out.push_str("&#10;"),
            '\t' if within == Within::Attr => out.push_str("&#9;"),
            '\n' | '\t' => out.push(c),
            '\0'..='\u{1f}' | '\u{7f}' => out.push(char::REPLACEMENT_CHARACTER),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escaped(s: &str, within: Within) -> String {
        let mut out = String::new();
        escape(&mut out, s, within);
        out
    }

    #[test]
    fn escaping_covers_the_four_characters_and_attribute_breaks() {
        assert_eq!(escaped("a&\"<>'", Within::Text), "a&amp;&quot;&lt;&gt;'");
        assert_eq!(escaped("a\nb\rc\td", Within::Attr), "a&#10;b&#13;c&#9;d");
        // In text a return is escaped too, a tab and a line feed are not.
        assert_eq!(escaped("a\nb\rc\td", Within::Text), "a\nb&#13;c\td");
        // Per character: a combining mark rides on the escape, not inside it.
        assert_eq!(escaped("\"\u{301}", Within::Attr), "&quot;\u{301}");
    }

    /// No XML document may hold a C0 control or DEL, and an ESC pasted into a
    /// field reaches a terminal as a command: each is U+FFFD, everywhere. A
    /// tab, a line break and a return are text, and C1 controls are left.
    #[test]
    fn control_characters_are_replaced_everywhere() {
        for within in [Within::Attr, Within::Text] {
            assert_eq!(
                escaped("a\0b\u{7}c\u{1b}[31md\u{1f}e\u{7f}f\u{85}", within),
                "a\u{fffd}b\u{fffd}c\u{fffd}[31md\u{fffd}e\u{fffd}f\u{85}"
            );
        }
        assert_eq!(escaped("\t\n\r", Within::Text), "\t\n&#13;");
    }
}
