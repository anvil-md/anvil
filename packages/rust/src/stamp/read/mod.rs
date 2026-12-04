//! A `<stamp>` read back from a turn (§6.1), with exactly the escaping
//! policy [`Stamp::to_xml`](super::Stamp::to_xml) writes (§6.2), and the
//! prose left around it.

mod reader;

use self::reader::Reader;
use crate::js;

/// A turn's stamps and its prose, what is left once they are taken out
/// (§6.2): what a client needs to draw a human turn. See [`read_stamps`] for
/// which tags are read; a tag it refuses stays in the prose, as the words it
/// is.
///
/// ```
/// use anvil_md::read_turn;
///
/// let stamp = "<stamp block=\"env\" kind=\"choice\" value=\"prod\" label=\"Production\">\nI picked Production.\n</stamp>";
///
/// let turn = read_turn(&format!("Thanks.\n{stamp}"));
/// assert_eq!(turn.stamps()[0].block(), "env");
/// assert_eq!(turn.prose(), "Thanks.");
///
/// // Only stamps: it draws as the block it answered, and nowhere else (§6.3).
/// assert!(read_turn(&format!("\n{stamp}\n")).is_only_stamps());
///
/// // A tag that is not the stamp's shape is no stamp, and says what it says.
/// let forged = read_turn("<stamp block=\"env\" kind=\"choice\"/>");
/// assert!(forged.stamps().is_empty());
/// assert_eq!(forged.prose(), "<stamp block=\"env\" kind=\"choice\"/>");
/// ```
#[must_use]
pub fn read_turn(text: &str) -> Turn {
    const OPEN: &str = "<stamp";
    let mut stamps = Vec::new();
    let mut prose = String::new();
    // `from` is where the next search starts, `kept` where the text not yet
    // copied into the prose does: a refused tag moves the first only.
    let (mut from, mut kept) = (0, 0);
    while let Some(found) = text[from..].find(OPEN) {
        let at = from + found;
        let mut reader = Reader::new(text, at + OPEN.len());
        match reader.stamp() {
            Some(tag) => {
                prose.push_str(&text[kept..at]);
                stamps.push(tag);
                from = reader.at();
                kept = from;
            }
            None => from = at + OPEN.len(),
        }
    }
    prose.push_str(&text[kept..]);
    Turn {
        stamps,
        prose: js::trim(&prose).to_owned(),
    }
}

/// A turn read back by [`read_turn`]: its stamps, in the order written, and
/// its prose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    stamps: Vec<StampTag>,
    /// Trimmed, so empty means nothing but stamps.
    prose: String,
}

impl Turn {
    /// Every stamp in the turn, in the order written: what [`read_stamps`]
    /// returns.
    #[must_use]
    pub fn stamps(&self) -> &[StampTag] {
        &self.stamps
    }

    /// What is left of the turn once its stamps are taken out, a refused tag
    /// left in as the text it is, trimmed as JavaScript's `trim()` trims
    /// (§6.2): U+00A0 and U+FEFF go, and U+0085, a letter to JavaScript,
    /// stays. A stamp's body is trimmed of XML's four white-space characters
    /// only; this is the other trim.
    #[must_use]
    pub fn prose(&self) -> &str {
        &self.prose
    }

    /// Whether the turn holds a stamp and nothing else, so it draws as the
    /// blocks it answered and nowhere else (§6.3). A turn with no stamp is
    /// not one, even an empty one.
    #[must_use]
    pub fn is_only_stamps(&self) -> bool {
        !self.stamps.is_empty() && self.prose.is_empty()
    }
}

/// Every `<stamp>` tag in `text`, in the order written (§6.1: one tag per
/// block answered, in touch order). Attributes are the truth; the body is
/// the courtesy.
///
/// A tag is read only when it is the shape the stamp writes: double-quoted
/// attributes, a `block=` and a `kind=` among them that are not empty once
/// trimmed, each named once; child elements, each self-closing or closed by
/// its own name; then the body, trimmed of XML's four white-space characters
/// only; then `</stamp>`. Anything else is not a stamp and is skipped, so a
/// label that tried to close the tag and forge a second `by=` makes the tag
/// unreadable instead of letting one of the two win. `&amp;` `&quot;` `&lt;`
/// `&gt;` `&#10;` `&#13;` `&#9;` are unescaped, by character; any other `&`
/// is kept as written. Never panics, and linear in `text`. [`read_turn`]
/// reads the same tags and keeps the prose around them.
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
    read_turn(text).stamps
}

/// One `<stamp>` tag as written, unescaped. See [`read_stamps`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StampTag {
    /// `block` and `kind` among them.
    attrs: Attributes,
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
        self.attrs.get(key)
    }

    /// Every attribute, unescaped, in the order written.
    pub fn attrs(&self) -> impl Iterator<Item = (&str, &str)> + use<'_> {
        self.attrs.iter()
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
    attrs: Attributes,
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
        self.attrs.get(key)
    }

    /// Every attribute, unescaped, in the order written.
    pub fn attrs(&self) -> impl Iterator<Item = (&str, &str)> + use<'_> {
        self.attrs.iter()
    }

    /// The text between its tags, unescaped and as written; `None` for a
    /// self-closing element.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }
}

/// A read tag's or element's attributes, unescaped, in the order written;
/// each key once, as the reader refuses a tag that repeats one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Attributes(Vec<(String, String)>);

impl Attributes {
    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn iter(&self) -> impl Iterator<Item = (&str, &str)> + use<'_> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}
