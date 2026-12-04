//! `read`: a turn's text read back into stamp tags (§6.2). Each entry's
//! `tags` is every tag `read_turn` must take out of its `text`, in order; a
//! refused tag is simply absent. Its `prose`, where stated, is what is left
//! of the turn. Strings compare code point by code point. `read_stamps` must
//! read the same tags as `read_turn`.

use anvil_md::{StampElement, StampTag, read_stamps, read_turn};
use serde_json::{Value, json};

/// The keys a `read` entry carries.
const ENTRY_KEYS: [&str; 3] = ["text", "tags", "prose"];

pub(crate) fn check_read(want: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    let Some(entries) = want.as_array() else {
        return vec!["read is not a list".to_owned()];
    };
    for (i, entry) in entries.iter().enumerate() {
        let Some(entry) = entry.as_object() else {
            problems.push(format!("read[{i}] is not an object"));
            continue;
        };
        for key in entry.keys().filter(|k| !ENTRY_KEYS.contains(&k.as_str())) {
            problems.push(format!("read[{i}]: unknown key {key}"));
        }
        let text = entry
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let turn = read_turn(text);
        let got: Value = turn.stamps().iter().map(tag).collect();
        if Some(&got) != entry.get("tags") {
            problems.push(format!(
                "read[{i}]: got {got}, want {}",
                entry.get("tags").unwrap_or(&Value::Null)
            ));
        }
        if read_stamps(text) != turn.stamps() {
            problems.push(format!("read[{i}]: read_stamps reads other tags"));
        }
        if let Some(want) = entry.get("prose")
            && want.as_str() != Some(turn.prose())
        {
            problems.push(format!("read[{i}]: prose {:?}, want {want}", turn.prose()));
        }
    }
    problems
}

/// A tag as the corpus writes one: every attribute but `block` and `kind`.
fn tag(tag: &StampTag) -> Value {
    let attrs = tag.attrs().filter(|(k, _)| !matches!(*k, "block" | "kind"));
    json!({
        "block": tag.block(),
        "kind": tag.kind(),
        "attrs": pairs(attrs),
        "children": tag.children().iter().map(element).collect::<Vec<_>>(),
        "body": tag.body(),
    })
}

fn element(element: &StampElement) -> Value {
    json!({
        "name": element.name(),
        "attrs": pairs(element.attrs()),
        "text": element.text(),
    })
}

fn pairs<'a>(attrs: impl Iterator<Item = (&'a str, &'a str)>) -> Value {
    attrs.map(|(k, v)| json!([k, v])).collect()
}
