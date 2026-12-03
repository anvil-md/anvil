//! A block header, `@kind key=value …` (§3.2), and the `key=value` scan that
//! `query=` arguments share with it.

use std::collections::HashMap;
use std::ops::Range;

use crate::js;
use crate::model::{Attr, Attrs};

/// `^@(\w+)\s*(.*)$`: the kind as written and the attribute text. `None` when
/// no word follows the `@`, or a line break survives in the attribute text,
/// where `.` stops and the whole pattern fails.
pub(crate) fn header(line: &str) -> Option<(&str, &str)> {
    let after = line.strip_prefix('@')?;
    let end = after
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(after.len());
    if end == 0 {
        return None;
    }
    let (kind, rest) = after.split_at(end);
    let rest = rest.trim_start_matches(js::is_space);
    (!rest.contains(js::is_line_break)).then_some((kind, rest))
}

/// `[A-Za-z_][\w-]*` at the start of `s`.
pub(crate) fn key_at(s: &str) -> Option<&str> {
    if !s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        return None;
    }
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .unwrap_or(s.len());
    Some(&s[..end])
}

/// `"([^"]*)"|'([^']*)'|(\S+)` at the start of `s`: the value and the bytes it
/// spans. An unclosed quote is not a quote: the word it starts is the value.
fn value_at(s: &str) -> Option<(&str, usize)> {
    for quote in ['"', '\''] {
        if let Some(inner) = s.strip_prefix(quote)
            && let Some(end) = inner.find(quote)
        {
            return Some((&inner[..end], end + 2));
        }
    }
    let end = s.find(js::is_space).unwrap_or(s.len());
    (end > 0).then(|| (&s[..end], end))
}

/// One `key` or `key=value` found by [`pairs`].
pub(crate) struct Pair<'s> {
    pub(crate) span: Range<usize>,
    pub(crate) key: &'s str,
    pub(crate) value: Option<&'s str>,
}

/// Every pair in `s`, as `matchAll` finds them: where no pair starts, the scan
/// moves one character on, so a key can start in the middle of a word
/// (`9ab=1` is `ab`). With `value_required` (`query=` arguments), a key with no
/// value is no match at all, and neither is any key starting inside it: each
/// runs to the same end and meets the same missing value, so the scan jumps
/// past it. A step at a time was quadratic in the key's length.
pub(crate) fn pairs(s: &str, value_required: bool) -> Vec<Pair<'_>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(c) = s[at..].chars().next() {
        let Some(key) = key_at(&s[at..]) else {
            at += c.len_utf8();
            continue;
        };
        let (value, len) = match s[at + key.len()..].strip_prefix('=').and_then(value_at) {
            Some((value, len)) => (Some(value), key.len() + 1 + len),
            None if value_required => {
                at += key.len();
                continue;
            }
            None => (None, key.len()),
        };
        found.push(Pair {
            span: at..at + len,
            key,
            value,
        });
        at += len;
    }
    found
}

/// `key=value`, `key="quoted value"`, `key='quoted'`, or a bare `key` meaning
/// on. A key written twice keeps its first place and its last value.
pub(crate) fn attrs(s: &str) -> Attrs {
    let mut entries: Vec<(String, Attr)> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for Pair { key, value, .. } in pairs(s, false) {
        let value = value.map_or(Attr::Bare, |v| Attr::Value(v.to_owned()));
        match index.get(key) {
            Some(&i) => entries[i].1 = value,
            None => {
                index.insert(key, entries.len());
                entries.push((key.to_owned(), value));
            }
        }
    }
    Attrs::from_entries(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> Vec<(String, Option<String>)> {
        attrs(s)
            .iter()
            .map(|(k, v)| (k.to_owned(), v.as_str().map(str::to_owned)))
            .collect()
    }

    fn pair(k: &str, v: Option<&str>) -> (String, Option<String>) {
        (k.to_owned(), v.map(str::to_owned))
    }

    #[test]
    fn a_header_is_a_word_after_the_at_and_no_line_break_after_it() {
        assert_eq!(header("@choice id=a"), Some(("choice", "id=a")));
        assert_eq!(header("@Choice"), Some(("Choice", "")));
        assert_eq!(header("@ choice"), None);
        assert_eq!(header("@note\u{2028}x"), Some(("note", "x")));
        assert_eq!(header("@note a\rb"), None);
    }

    #[test]
    fn attributes_scan_the_way_match_all_does() {
        assert_eq!(
            read("a=1 b c=\"x y\" d='q'"),
            [
                pair("a", Some("1")),
                pair("b", None),
                pair("c", Some("x y")),
                pair("d", Some("q"))
            ]
        );
        assert_eq!(
            read("9ab=1 a.b=c"),
            [pair("ab", Some("1")), pair("a", None), pair("b", Some("c"))]
        );
        assert_eq!(
            read("k=\"open v"),
            [pair("k", Some("\"open")), pair("v", None)]
        );
        assert_eq!(read("k= v"), [pair("k", None), pair("v", None)]);
        assert_eq!(read("a=1 b a=2"), [pair("a", Some("2")), pair("b", None)]);
        assert_eq!(read("x=\"\""), [pair("x", Some(""))]);
    }

    #[test]
    fn a_key_with_no_required_value_matches_nowhere_inside_it() {
        let keys = |s| -> Vec<&str> { pairs(s, true).iter().map(|p| p.key).collect() };
        assert_eq!(keys("ab= c=1 dd"), ["c"]);
        assert_eq!(keys("abc-d=1"), ["abc-d"]);
        assert_eq!(keys("ab=\"x\"cd e"), ["ab"]);
        assert_eq!(keys("9ab k= v=1"), ["v"]);
    }
}
