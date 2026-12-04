//! What a block is to assistive technology (§9.13): its accessible name, its
//! description, whether arriving announces it, and whether it is hidden.
//!
//! Inferred first, authored second. Almost every block already says what it
//! is in visible text, the `?` prompt its name and the `:` subtext its
//! description; `alt=`, `desc=`, `live=` and `decorative` exist for the cases
//! where that is not enough, and an authored value always wins.

use std::str::FromStr;

use crate::js;
use crate::model::{Block, Kind};
use crate::name::{self, UnknownName};

/// Whether a block announces itself when it arrives (ARIA `aria-live`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Live {
    /// Arrives quietly.
    Off,
    /// Announced when the reader is idle.
    Polite,
    /// Announced at once.
    Assertive,
}

impl Live {
    pub(crate) const ALL: [Self; 3] = [Self::Off, Self::Polite, Self::Assertive];

    /// The mode's name, as written in `live=` and in ARIA.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Polite => "polite",
            Self::Assertive => "assertive",
        }
    }

    /// `live=` as a header writes it: any case.
    fn read(raw: &str) -> Option<Self> {
        raw.to_lowercase().parse().ok()
    }
}

/// Reads the name [`Live::as_str`] writes, exactly: `"Polite"` is not one.
impl FromStr for Live {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        name::read(&Self::ALL, Self::as_str, s, "live mode")
    }
}

/// What a block is to a screen reader.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct A11y {
    /// The accessible name: `alt=`, else the prompt. May be empty on a bare note.
    pub label: String,
    /// `desc=`, else the subtext.
    pub description: String,
    /// `live=`, else `assertive` for a danger note and `off` for the rest.
    pub live: Live,
    /// True only for `decorative` on a block that asks nothing.
    pub hidden: bool,
}

/// A block waiting for a human. Hiding one from a screen reader turns it into
/// a question only sighted people can answer, while the agent waits on everybody.
fn asks(block: &Block) -> bool {
    match block.kind {
        Kind::Choice | Kind::Gallery | Kind::Input | Kind::Scale => true,
        Kind::Card | Kind::Message => block.attr("ask").is_some_and(|a| !a.is_empty()),
        _ => false,
    }
}

/// The one inferred announcement: a danger note, the block an agent uses for
/// "production is down". A transcript that shouts every block gets muted.
fn inferred_live(block: &Block) -> Live {
    if block.kind == Kind::Note && block.attr("tone") == Some("danger") {
        Live::Assertive
    } else {
        Live::Off
    }
}

fn decorative(block: &Block) -> bool {
    block
        .attrs
        .get("decorative")
        .is_some_and(|d| d.as_str() != Some("false"))
}

impl Block {
    /// What this block is to assistive technology (§9.13).
    #[must_use]
    pub fn a11y(&self) -> A11y {
        let authored = |key| self.attr(key).map(js::trim).filter(|t| !t.is_empty());
        A11y {
            label: authored("alt").unwrap_or(&self.prompt).to_owned(),
            description: authored("desc").unwrap_or(&self.subtext).to_owned(),
            live: self
                .attr("live")
                .and_then(Live::read)
                .unwrap_or_else(|| inferred_live(self)),
            hidden: decorative(self) && !asks(self) && !self.kind.is_container(),
        }
    }
}

/// Every way the four attributes can be written wrong, as warnings: each is a
/// value the parser read and would otherwise drop without a word (§11).
pub(crate) fn problems(block: &Block) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["alt", "desc"] {
        if let Some(value) = block.attrs.get(key)
            && value.as_str().is_none_or(|v| js::trim(v).is_empty())
        {
            out.push(format!("{key}= needs words; it is ignored"));
        }
    }
    if let Some(live) = block.attrs.get("live")
        && live.as_str().and_then(Live::read).is_none()
    {
        out.push(format!(
            "live=\"{}\" is not one of off, polite, assertive; the block is announced as {}",
            live.as_str().unwrap_or("true"),
            inferred_live(block).as_str()
        ));
    }
    if decorative(block) {
        if block.kind.is_container() {
            out.push(format!(
                "decorative on a @{} would hide every block inside it; it is ignored",
                block.kind.as_str()
            ));
        } else if asks(block) {
            out.push(
                "decorative is ignored: a question cannot be hidden from a screen reader while the agent waits for its answer"
                    .to_owned(),
            );
        }
    }
    out
}
