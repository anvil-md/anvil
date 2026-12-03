//! Cells, and the rows that are nothing but cells: options, fields, dials and
//! chips. Every function here is total: a malformed row warns on the block and
//! returns.

use std::collections::HashSet;

use crate::check::{self, Checks, PatternRoom, RawChecks};
use crate::js::{self, whole_number};
use crate::model::{Block, Kind};
use crate::row::{Dial, Field, FieldType, OptionRow};

/// Split on unescaped pipes, then trim each cell. `\|` is a literal pipe and
/// the only escape: every other backslash is the author's (§3.2).
pub(crate) fn cells(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cur.push('|');
            chars.next();
        } else if c == '|' {
            out.push(js::trim(&cur).to_owned());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push(js::trim(&cur).to_owned());
    out
}

/// A trailing `key=value` cell: `^(key|…)\s*=\s*(.*)$`, keys matched without
/// case. Returns the key as listed and the text after `=`. The `.` in the
/// reference's pattern refuses a line break, so a value holding one is not a
/// key cell at all and stays positional.
pub(crate) fn key_cell<'c>(
    cell: &'c str,
    keys: &[&'static str],
) -> Option<(&'static str, &'c str)> {
    let key = *keys.iter().find(|k| {
        cell.get(..k.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(k))
    })?;
    let value = cell
        .get(key.len()..)?
        .trim_start_matches(js::is_space)
        .strip_prefix('=')?
        .trim_start_matches(js::is_space);
    (!value.contains(js::is_line_break)).then_some((key, value))
}

const OPTION_KEYS: [&str; 5] = ["img", "swatch", "font", "sample", "alt"];

/// `- [!]value | Label | hint | img=… | swatch=… | font=… | sample=… | alt=…`
pub(crate) fn option_row(rest: &str, block: &mut Block) {
    let mut parts = cells(rest).into_iter();
    let head = parts.next().unwrap_or_default();
    let (danger, value) = match head.strip_prefix('!') {
        Some(rest) => (true, js::trim(rest)),
        None => (false, head.as_str()),
    };
    if value.is_empty() {
        block.warnings.push("option row with no value".to_owned());
        return;
    }
    let mut row = OptionRow::new(value.to_owned());
    row.danger = danger;
    let mut positional = Vec::new();
    for cell in parts {
        match key_cell(&cell, &OPTION_KEYS) {
            Some((key, value)) => set_face(&mut row, key, js::trim(strip_quotes(value))),
            None => positional.push(cell),
        }
    }
    let mut positional = positional.into_iter();
    if let Some(label) = positional.next().filter(|l| !l.is_empty()) {
        row.label = label;
    }
    row.hint = positional.next().filter(|h| !h.is_empty());
    block.options.push(row);
}

/// The reference strips one quote off each end, independently, before it trims.
fn strip_quotes(v: &str) -> &str {
    let v = v.strip_prefix(['"', '\'']).unwrap_or(v);
    v.strip_suffix(['"', '\'']).unwrap_or(v)
}

fn set_face(row: &mut OptionRow, key: &str, value: &str) {
    let text = (!value.is_empty()).then(|| value.to_owned());
    match key {
        "img" => row.img = text,
        "font" => row.font = text,
        "sample" => row.sample = text,
        "alt" => row.alt = text,
        _ => {
            row.swatch = value
                .split(',')
                .map(js::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_owned)
                .collect();
        }
    }
}

/// `"x"` -> `x`, only when the quotes are a matched pair: a pattern may end in `'`.
fn unquote(v: &str) -> &str {
    let t = js::trim(v);
    for quote in ['"', '\''] {
        if let Some(inner) = t.strip_prefix(quote).and_then(|t| t.strip_suffix(quote)) {
            return inner;
        }
    }
    t
}

/// Whether a row's own warnings are said. A repeated name where the kind
/// draws the row is dropped when the block finishes (§11), so what is wrong
/// with its type, checks or default is never drawn, and saying it would be a
/// warning about a row nobody sees; the drop itself is said by the finish.
fn row_says(draws: bool, seen: &mut HashSet<String>, name: &str) -> bool {
    if seen.contains(name) {
        return !draws;
    }
    seen.insert(name.to_owned());
    true
}

/// `_ name[*] | type | Label | placeholder | min= | max= | pattern= | error=`
///
/// `seen` is the block's field names so far (see [`row_says`]).
pub(crate) fn field_row(
    rest: &str,
    block: &mut Block,
    seen: &mut HashSet<String>,
    room: &mut PatternRoom,
) {
    let mut parts = cells(rest).into_iter();
    let raw_name = parts.next().unwrap_or_default();
    let required = raw_name.ends_with('*');
    let name = js::trim(raw_name.strip_suffix('*').unwrap_or(&raw_name));
    if name.is_empty() {
        block.warnings.push("field row with no name".to_owned());
        return;
    }
    let mut unsaid = Vec::new();
    let says = if row_says(block.kind == Kind::Input, seen, name) {
        &mut block.warnings
    } else {
        &mut unsaid
    };
    // Check cells are unordered, like an option row's img=, and the positional
    // cells are whatever is left, so `| min=3 | Label` still reads.
    let mut positional = Vec::new();
    let mut raw = RawChecks::default();
    for cell in parts {
        match key_cell(&cell, &check::KEYS) {
            Some((key, value)) => raw.set(key, unquote(value)),
            None => positional.push(cell),
        }
    }
    let mut positional = positional.into_iter();
    let raw_type = positional.next().unwrap_or_default();
    let label = positional.next().unwrap_or_default();
    let placeholder = positional.next().filter(|p| !p.is_empty());

    let known = FieldType::from_name(&raw_type.to_lowercase());
    if !raw_type.is_empty() && known.is_none() {
        says.push(format!("unknown field type \"{raw_type}\", using text"));
    }
    let mut field = Field {
        name: name.to_owned(),
        kind: known.unwrap_or(FieldType::Text),
        label: if label.is_empty() {
            title_case(name)
        } else {
            label
        },
        placeholder,
        required,
        checks: Checks::none(),
    };
    check::settle(&mut field, &raw, says, room);
    block.fields.push(field);
}

/// `legal_name` -> `Legal name`. The reference upper-cases one UTF-16 unit, so
/// a name opening with an astral character keeps it as written.
fn title_case(name: &str) -> String {
    let mut spaced = String::with_capacity(name.len());
    let mut in_run = false;
    for c in name.chars() {
        let separator = c == '_' || c == '-';
        if !separator {
            spaced.push(c);
        } else if !in_run {
            spaced.push(' ');
        }
        in_run = separator;
    }
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) if first.len_utf16() == 1 && !js::is_line_break(first) => {
            first.to_uppercase().chain(chars).collect()
        }
        _ => spaced,
    }
}

/// `% name | leftPole | rightPole | default`. No default is the middle
/// notch. A default outside 1..steps would put the knob off its track: it is
/// clamped to the nearer end, and one that is not a whole number is the
/// middle notch, both said (§11).
///
/// `seen` is the block's dial names so far (see [`row_says`]).
pub(crate) fn dial_row(rest: &str, block: &mut Block, steps: u32, seen: &mut HashSet<String>) {
    let mut parts = cells(rest).into_iter();
    let name = parts.next().unwrap_or_default();
    if name.is_empty() {
        block.warnings.push("scale row with no name".to_owned());
        return;
    }
    let left = parts.next().filter(|p| !p.is_empty());
    let right = parts.next().filter(|p| !p.is_empty());
    let default = parts.next().unwrap_or_default();
    let middle = steps.div_ceil(2);
    let n = if default.is_empty() {
        Some(i64::from(middle))
    } else {
        whole_number(&default)
    };
    let value = n.map_or(middle, |n| clamp_notch(n, steps));
    if row_says(block.kind == Kind::Scale, seen, &name) {
        match n {
            None => block.warnings.push(format!(
                "dial \"{name}\" default \"{default}\" is not a whole number, using {value}"
            )),
            Some(n) if n != i64::from(value) => block.warnings.push(format!(
                "dial \"{name}\" default {default} is out of range 1..{steps}, using {value}"
            )),
            Some(_) => {}
        }
    }
    block.dials.push(Dial {
        name,
        left: left.unwrap_or_else(|| "Less".to_owned()),
        right: right.unwrap_or_else(|| "More".to_owned()),
        value,
    });
}

/// A whole notch clamped onto a track of `steps`, the nearer end winning.
fn clamp_notch(n: i64, steps: u32) -> u32 {
    let n = n.clamp(1, i64::from(steps));
    // Clamped into 1..=steps above, so the conversion cannot fail.
    u32::try_from(n).unwrap_or(1)
}

/// `+ 5 pts | high | Sprint 24`: one line, one row of cells.
pub(crate) fn meta_row(rest: &str, block: &mut Block) {
    let row: Vec<String> = cells(rest).into_iter().filter(|c| !c.is_empty()).collect();
    if !row.is_empty() {
        block.meta.push(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_split_on_unescaped_pipes_only() {
        assert_eq!(cells(r"a | b \| c | d\x"), ["a", "b | c", r"d\x"]);
        assert_eq!(cells("a | | c"), ["a", "", "c"]);
        assert_eq!(cells(""), [""]);
        // Per character, never per grapheme: a combining mark on a pipe does
        // not hide it, it starts the next cell.
        assert_eq!(cells("a|\u{301}b | L"), ["a", "\u{301}b", "L"]);
        assert_eq!(cells("a\\|\u{301}b"), ["a|\u{301}b"]);
    }

    #[test]
    fn key_cells_ignore_case_and_refuse_a_line_break() {
        assert_eq!(key_cell("IMG = x", &OPTION_KEYS), Some(("img", "x")));
        assert_eq!(key_cell("img=\ra", &OPTION_KEYS), Some(("img", "a")));
        assert_eq!(key_cell("img=a\rb", &OPTION_KEYS), None);
        assert_eq!(key_cell("imgx=a", &OPTION_KEYS), None);
    }

    #[test]
    fn title_case_spaces_runs_and_capitalizes_one_unit() {
        assert_eq!(title_case("legal__name-x"), "Legal name x");
        assert_eq!(title_case("ßig"), "SSig");
        assert_eq!(title_case("𐐨x"), "𐐨x");
        assert_eq!(title_case("_a"), " a");
        assert_eq!(title_case("a _b"), "A  b");
    }
}
