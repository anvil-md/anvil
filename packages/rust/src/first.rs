//! One row per value, one field per name, one dial per name: the first wins.
//!
//! A stamp names a row by its value and a field or a dial by its name, so two
//! that share one are two controls whose answers cannot be told apart: the
//! stamp wrote `values="a,a"`, and the `default=` verdict counted one switch
//! twice. Written rows, a function's rows, the rows a host offered and the
//! `default=` lookups all go through here: one pass, one wording, said once
//! per repeated key however many times it repeats.

use std::collections::{HashMap, HashSet};

/// What a repeated key names, as its warning says it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Said {
    Row,
    Field,
    Dial,
}

/// Drops every item whose key came before, in place, and returns one
/// warning per key that repeated, in the order it first repeated, word for
/// word the reference's.
pub(crate) fn keep_first<T>(
    items: &mut Vec<T>,
    key: impl Fn(&T) -> &str,
    what: Said,
) -> Vec<String> {
    let said = match what {
        Said::Row => "more than one row answers to",
        Said::Field => "more than one field is named",
        Said::Dial => "more than one dial is named",
    };
    let mut first = HashSet::with_capacity(items.len());
    let mut repeated = HashSet::new();
    let mut warnings = Vec::new();
    let keep: Vec<bool> = items
        .iter()
        .map(|item| {
            let k = key(item);
            let kept = first.insert(k);
            if !kept && repeated.insert(k) {
                warnings.push(format!("{said} \"{k}\"; only the first is drawn"));
            }
            kept
        })
        .collect();
    let mut keep = keep.into_iter();
    items.retain(|_| keep.next().unwrap_or(true));
    warnings
}

/// The first item of each key, in order, borrowed: what [`keep_first`]
/// keeps, for items the caller does not own.
pub(crate) fn first_of_each<T>(items: &[T], key: impl Fn(&T) -> &str) -> Vec<&T> {
    let mut seen = HashSet::with_capacity(items.len());
    items.iter().filter(|item| seen.insert(key(item))).collect()
}

/// Rows by name, the first of a name winning as `find` would: one pass, so
/// `default=` naming n entries over n rows is not n² comparisons.
pub(crate) fn first_by<'r, T>(
    rows: &'r [T],
    name: impl Fn(&'r T) -> &'r str,
) -> HashMap<&'r str, &'r T> {
    let mut index = HashMap::with_capacity(rows.len());
    for row in rows {
        index.entry(name(row)).or_insert(row);
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_of_each_key_stays_and_each_repeat_is_named_once() {
        let mut items = vec!["a", "b", "a", "c", "b", "a"];
        let warnings = keep_first(&mut items, |s| s, Said::Row);
        assert_eq!(items, ["a", "b", "c"]);
        assert_eq!(
            warnings,
            [
                "more than one row answers to \"a\"; only the first is drawn",
                "more than one row answers to \"b\"; only the first is drawn",
            ]
        );
    }
}
