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
mod refusal;

use std::collections::BTreeMap;
use std::fmt;

pub use self::refusal::Refusal;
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

    /// The kind of the block answered.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// The wire form, exactly as §6.1 specifies it: `&`, `"`, `<` and `>`
    /// escaped in every attribute value and text.
    #[must_use]
    pub fn to_xml(&self) -> String {
        let mut out = format!(
            "<stamp block=\"{}\" kind=\"{}\"",
            escape(&self.block),
            self.kind.as_str()
        );
        write_attrs(&mut out, &self.attrs);
        out.push('>');
        for child in &self.children {
            out.push_str("\n  <");
            out.push_str(child.name);
            write_attrs(&mut out, &child.attrs);
            match &child.text {
                None => out.push_str("/>"),
                Some(text) => {
                    out.push('>');
                    out.push_str(&escape(text));
                    out.push_str("</");
                    out.push_str(child.name);
                    out.push('>');
                }
            }
        }
        if !self.body.is_empty() {
            out.push('\n');
            out.push_str(&escape(&self.body));
        }
        out.push_str("\n</stamp>");
        out
    }
}

fn write_attrs(out: &mut String, attrs: &[(&str, String)]) {
    for (key, value) in attrs {
        out.push(' ');
        out.push_str(key);
        out.push_str("=\"");
        out.push_str(&escape(value));
        out.push('"');
    }
}

/// The one escaping policy: text and attribute values both go through it.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_covers_the_four_characters() {
        assert_eq!(escape("a&\"<>'"), "a&amp;&quot;&lt;&gt;'");
    }
}
