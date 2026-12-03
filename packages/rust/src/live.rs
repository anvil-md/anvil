//! Live rows (§4.1.2): a @choice or @gallery whose options come from a host
//! function at answer time, instead of from the agent's text.
//!
//! `query="calendar.free date=2026-11-20 minutes=30"` names a function the
//! host owns. It is a query: it reads, never books or sends, and the model is
//! not in the loop. The written `-` rows are the fallback, and a stamp records
//! every row that was offered, because calling again tomorrow returns
//! tomorrow's rows.

use std::collections::{BTreeMap, HashSet};

use crate::first::{Said, keep_first};
use crate::header::{self, Pair};
use crate::js;
use crate::model::Block;
use crate::row::{OptionRow, pickable_value};

/// No live block takes more arguments than a sentence can explain.
const MAX_LIVE_ARGS: usize = 12;

/// A function's rows past this are drawn and warned about, like written rows.
const LIVE_ROW_WARN: usize = 12;

/// The host function a block's `query=` names, and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LiveSource {
    /// The dotted lowercase name, `calendar.free`.
    pub function: String,
    /// The arguments in the order written, each key once (the first wins),
    /// twelve at most. Values are text: the host's own schema types them.
    pub args: Vec<(String, String)>,
}

/// A JSON value: what a host function returned, handed to [`LiveRows::read`].
///
/// The crate has no dependencies, so it reads its own JSON shape. Converting
/// from a parser's value type is one `match`, here from `serde_json`:
///
/// ```
/// use anvil_md::{Json, LiveRows};
///
/// fn json(v: &serde_json::Value) -> Json {
///     use serde_json::Value;
///     match v {
///         Value::Null => Json::Null,
///         Value::Bool(b) => Json::Bool(*b),
///         Value::Number(n) => Json::Number(n.as_f64().unwrap_or(f64::NAN)),
///         Value::String(s) => Json::String(s.clone()),
///         Value::Array(a) => Json::Array(a.iter().map(json).collect()),
///         Value::Object(o) => Json::Object(o.iter().map(|(k, v)| (k.clone(), json(v))).collect()),
///     }
/// }
///
/// let result: serde_json::Value = serde_json::from_str(r#"[{"value": "1000", "label": "10:00"}]"#)?;
/// assert_eq!(LiveRows::read(&json(&result)).options[0].label, "10:00");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// Any number.
    Number(f64),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Self>),
    /// An object.
    Object(BTreeMap<String, Self>),
}

/// A function's answer, read into rows (§4.1.2).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LiveRows {
    /// The rows to offer, in the order returned.
    pub options: Vec<OptionRow>,
    /// Every row skipped and why, as written rows are warned about.
    pub warnings: Vec<String>,
}

impl LiveRows {
    /// Reads a function's result. It is data from outside the transcript, so
    /// it is read field by field: a row with no `value` is skipped, and so is
    /// one whose value holds a comma (§4.1), a value of the wrong type is
    /// ignored, a whole number is taken as its digits, and
    /// of the rows that answer to one value only the first is kept, because a
    /// stamp names a row by its value.
    ///
    /// ```
    /// use std::collections::BTreeMap;
    ///
    /// use anvil_md::{Json, LiveRows};
    ///
    /// let row = |value: Json, label: &str| {
    ///     Json::Object(BTreeMap::from([
    ///         ("value".to_owned(), value),
    ///         ("label".to_owned(), Json::String(label.to_owned())),
    ///     ]))
    /// };
    /// let rows = LiveRows::read(&Json::Array(vec![
    ///     row(Json::String("1000".to_owned()), "10:00"),
    ///     row(Json::Number(1400.0), "14:00"),
    ///     row(Json::Null, "no value"),
    /// ]));
    /// assert_eq!(rows.options.len(), 2);
    /// assert_eq!(rows.options[1].value, "1400");
    /// assert_eq!(rows.warnings, ["a row with no value was skipped"]);
    /// ```
    #[must_use]
    pub fn read(result: &Json) -> Self {
        let mut warnings = Vec::new();
        let list = match result {
            Json::Array(list) => list.as_slice(),
            _ => {
                warnings.push("the function did not return a list of rows".to_owned());
                &[]
            }
        };
        let mut options = Vec::new();
        for item in list {
            let Json::Object(record) = item else {
                warnings.push("a row that is not an object was skipped".to_owned());
                continue;
            };
            let Some(value) = text_field(record, "value").filter(|v| !v.is_empty()) else {
                warnings.push("a row with no value was skipped".to_owned());
                continue;
            };
            if !pickable_value(&value) {
                warnings.push(format!(
                    "a row valued \"{value}\" was skipped: a comma in a value reads as two picks"
                ));
                continue;
            }
            options.push(option_row(record, value));
        }
        warnings.extend(keep_first(&mut options, |o| &o.value, Said::Row));
        if options.len() > LIVE_ROW_WARN {
            warnings.push(format!(
                "{} live rows is past the point a human scans; all are shown",
                options.len()
            ));
        }
        Self { options, warnings }
    }
}

/// One returned record as a row, its value already read and checked.
fn option_row(record: &BTreeMap<String, Json>, value: String) -> OptionRow {
    let text = |key: &str| text_field(record, key).filter(|v| !v.is_empty());
    let mut row = OptionRow::new(value);
    if let Some(label) = text("label") {
        row.label = label;
    }
    row.hint = text("hint");
    row.img = text("img");
    row.font = text("font");
    row.sample = text("sample");
    row.alt = text("alt");
    if let Some(Json::Array(colors)) = record.get("swatch") {
        row.swatch = colors
            .iter()
            .filter_map(|c| match c {
                Json::String(c) => Some(c.clone()),
                _ => None,
            })
            .collect();
    }
    row.danger = matches!(record.get("danger"), Some(Json::Bool(true)));
    row
}

/// A row field as trimmed text: a string, or a whole number as its digits. A
/// fraction is refused: `0.1` has no spelling every language agrees on, and a
/// value is compared as text.
fn text_field(record: &BTreeMap<String, Json>, key: &str) -> Option<String> {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
    match record.get(key)? {
        Json::String(s) => Some(js::trim(s).to_owned()),
        Json::Number(n) if n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER => Some(js::number(*n)),
        _ => None,
    }
}

/// `^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*$`
fn is_function_name(name: &str) -> bool {
    name.split('.').all(|part| {
        part.starts_with(|c: char| c.is_ascii_lowercase())
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    })
}

/// The query's function name, and its arguments re-joined with single spaces.
fn split_query(raw: &str) -> (&str, String) {
    let mut words = raw.split(js::is_space).filter(|w| !w.is_empty());
    let head = words.next().unwrap_or("");
    (head, words.collect::<Vec<_>>().join(" "))
}

impl Block {
    /// The host function this block's rows come from, if `query=` names one
    /// on a @choice or @gallery (§4.1.2).
    #[must_use]
    pub fn live_source(&self) -> Option<LiveSource> {
        let raw = js::trim(self.attr("query")?);
        if raw.is_empty() || !self.kind.picks() {
            return None;
        }
        let (head, words) = split_query(raw);
        if !is_function_name(head) {
            return None;
        }
        let mut args: Vec<(String, String)> = Vec::new();
        for Pair { key, value, .. } in header::pairs(&words, true) {
            if args.len() >= MAX_LIVE_ARGS || args.iter().any(|(k, _)| k == key) {
                continue;
            }
            args.push((key.to_owned(), value.unwrap_or_default().to_owned()));
        }
        Some(LiveSource {
            function: head.to_owned(),
            args,
        })
    }
}

/// Everything wrong with a `query=`, as warnings (§11: never parsed and dropped).
pub(crate) fn problems(block: &Block) -> Vec<String> {
    let Some(raw) = block.attrs.get("query") else {
        return Vec::new();
    };
    let raw = js::trim(raw.as_str().unwrap_or(""));
    if raw.is_empty() {
        return vec!["query= names no function; the written rows are shown".to_owned()];
    }
    if !block.kind.picks() {
        return vec![format!(
            "query= only fills @choice and @gallery rows; on @{} it is ignored",
            block.kind.as_str()
        )];
    }
    let (head, words) = split_query(raw);
    if !is_function_name(head) {
        return vec![format!(
            "query=\"{head}\" is not a function name like calendar.free; the written rows are shown"
        )];
    }
    let mut out = arg_problems(&words);
    if block.options.is_empty() {
        // Not an error: a host with the function shows its rows. Every other
        // host shows an empty question, so the agent should know it wrote one.
        out.push(format!(
            "query={head} has no written rows to fall back on; a host without it shows no options"
        ));
    }
    out
}

/// What is wrong with the arguments after the function name: text that is
/// not `key=value`, a key given twice, and more keys than a block takes.
fn arg_problems(words: &str) -> Vec<String> {
    let mut out = Vec::new();
    let found = header::pairs(words, true);
    let mut stray = String::new();
    let mut at = 0;
    for pair in &found {
        stray.push_str(&words[at..pair.span.start]);
        at = pair.span.end;
    }
    stray.push_str(&words[at..]);
    let stray = js::trim(&stray);
    if !stray.is_empty() {
        out.push(format!(
            "query= arguments are key=value; \"{stray}\" is ignored"
        ));
    }
    let mut keys = HashSet::new();
    if let Some(twice) = found.iter().find(|p| !keys.insert(p.key)) {
        out.push(format!(
            "query= names {} twice; the first is used",
            twice.key
        ));
    }
    let distinct: HashSet<&str> = found.iter().map(|p| p.key).collect();
    if distinct.len() > MAX_LIVE_ARGS {
        out.push(format!(
            "query= takes at most {MAX_LIVE_ARGS} arguments; the rest are ignored"
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_names_are_dotted_lowercase_words() {
        assert!(is_function_name("calendar.free"));
        assert!(is_function_name("a1_b.c"));
        assert!(!is_function_name("Calendar.free"));
        assert!(!is_function_name("calendar."));
        assert!(!is_function_name(".free"));
        assert!(!is_function_name("1a"));
        assert!(!is_function_name(""));
    }

    #[test]
    fn a_fraction_is_not_a_value() {
        let rows = LiveRows::read(&Json::Array(vec![Json::Object(BTreeMap::from([(
            "value".to_owned(),
            Json::Number(0.5),
        )]))]));
        assert!(rows.options.is_empty());
        assert_eq!(rows.warnings, ["a row with no value was skipped"]);
    }
}
