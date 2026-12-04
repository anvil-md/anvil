//! @chart: data rows, the numbers in them, and the range they are drawn
//! against (§4.16). The rule underneath all of it: the range contains every
//! value it draws, and a bar is never shorter than the number printed on it.
//!
//! This file reads the rows and checks them at parse time; `scale` computes
//! what a renderer draws from them.

mod scale;

pub use self::scale::{Delta, Direction, Domain, Tone};
use crate::cells::{cells, key_cell};
use crate::js;
use crate::model::Block;
use crate::row::{Better, Datum, Was};

/// `4.8k` -> 4800. `1,204` -> 1204. `-3.5%` -> -3.5. `lots` -> `None`.
///
/// Deliberately narrow: `24/12` is a date and `3/7` a ratio, and either one
/// quietly becoming a magnitude is the failure the task rollup already fought.
/// `^([+-]?)(\d{1,3}(?:,\d{3})+|\d+)(\.\d+)?\s*([kmb])?\s*%?$`, without case.
pub(crate) fn chart_number(text: &str) -> Option<f64> {
    let t = js::trim(text);
    let (negative, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let (digits, rest) = grouped(t).or_else(|| plain(t))?;
    let (fraction, rest) = match rest.strip_prefix('.') {
        Some(after) => {
            let end = after
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(after.len());
            if end == 0 {
                return None;
            }
            after.split_at(end)
        }
        None => ("", rest),
    };
    let rest = rest.trim_start_matches(js::is_space);
    let (scale, rest) = match rest.chars().next().map(|c| c.to_ascii_lowercase()) {
        Some('k') => (1e3, &rest[1..]),
        Some('m') => (1e6, &rest[1..]),
        Some('b') => (1e9, &rest[1..]),
        _ => (1.0, rest),
    };
    let rest = rest.trim_start_matches(js::is_space);
    if !rest.strip_prefix('%').unwrap_or(rest).is_empty() {
        return None;
    }
    let n: f64 = format!("{digits}.{fraction}0").parse().ok()?;
    if !n.is_finite() {
        return None;
    }
    let sign = if negative { -1.0 } else { 1.0 };
    Some(sign * n * scale)
}

/// `\d{1,3}(?:,\d{3})+`: the digits without their commas, and what follows.
fn grouped(t: &str) -> Option<(String, &str)> {
    let lead = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    if !(1..=3).contains(&lead) {
        return None;
    }
    let mut digits = t[..lead].to_owned();
    let mut rest = &t[lead..];
    while let Some(group) = rest.strip_prefix(',').and_then(|g| g.get(..3)) {
        if !group.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        digits.push_str(group);
        rest = &rest[4..];
    }
    (digits.len() > lead).then_some((digits, rest))
}

/// `\d+`
fn plain(t: &str) -> Option<(String, &str)> {
    let end = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    (end > 0).then(|| (t[..end].to_owned(), &t[end..]))
}

const DATUM_KEYS: [&str; 2] = ["was", "better"];

/// `- Label | 42 | note | was=… | better=…`, or a bare `- 42`.
///
/// A row whose value cell is not a number is refused and named, never drawn
/// at zero: zero is a claim, and a bar of nothing under "Mon" says Monday was
/// nought rather than unreadable.
pub(crate) fn datum_row(rest: &str, block: &mut Block) {
    let parts = cells(rest);
    if let [only] = parts.as_slice() {
        match chart_number(only) {
            Some(value) => {
                block
                    .data
                    .push(datum(String::new(), value, String::new(), only.clone()))
            }
            None => block.warnings.push(format!(
                "\"{only}\" has no value cell; write \"- {only} | 42\""
            )),
        }
        return;
    }
    let mut parts = parts.into_iter();
    let label = parts.next().unwrap_or_default();
    let mut row = datum(label, 0.0, String::new(), String::new());
    let mut positional = Vec::new();
    for cell in parts {
        match key_cell(&cell, &DATUM_KEYS) {
            Some((key, value)) => keyed_cell(key, js::trim(value), &mut row, &mut block.warnings),
            None => positional.push(cell),
        }
    }
    let mut positional = positional.into_iter();
    row.raw = positional.next().unwrap_or_default();
    row.note = positional.next().unwrap_or_default();
    let Some(value) = chart_number(&row.raw) else {
        block.warnings.push(format!(
            "\"{}\" has no number in its value cell (\"{}\"); row not drawn",
            row.label, row.raw
        ));
        return;
    };
    row.value = value;
    block.data.push(row);
}

/// A row's `was=` or `better=` cell. A value that cannot mean anything is
/// named in a warning and the row draws without it.
fn keyed_cell(key: &str, value: &str, row: &mut Datum, warnings: &mut Vec<String>) {
    let label = &row.label;
    if key == "was" {
        match chart_number(value) {
            Some(n) => {
                row.was = Some(Was {
                    value: n,
                    raw: value.to_owned(),
                });
            }
            None => warnings.push(format!(
                "\"{label}\" was=\"{value}\" is not a number; no change drawn"
            )),
        }
    } else {
        match Better::read(value) {
            Some(better) => row.better = Some(better),
            None => warnings.push(format!(
                "\"{label}\" better=\"{value}\" is not up or down; the change is drawn without a verdict"
            )),
        }
    }
}

fn datum(label: String, value: f64, note: String, raw: String) -> Datum {
    Datum {
        label,
        value,
        note,
        raw,
        was: None,
        better: None,
    }
}

/// `render=stat`: one number, no scale. Unknown modes draw as `bar`.
fn is_stat(block: &Block) -> bool {
    block
        .attr("render")
        .is_some_and(|r| r.to_lowercase() == "stat")
}

/// An attribute that must be a number to mean anything.
fn number_attr(block: &Block, key: &str) -> Option<f64> {
    block.attr(key).and_then(chart_number)
}

/// The parse-time checks on a @chart (§4.16).
pub(crate) fn finish(block: &mut Block) {
    if let Some(values) = block.attr("values").map(str::to_owned) {
        series(block, &values);
    }
    let stat = is_stat(block);
    if !stat {
        let clipped = clip(block);
        block.warnings.extend(clipped);
    }
    // Parsed and then not drawn is the silent drop §11 forbids, both ways: a
    // stat has no range for min/max/goal to move, and every other mode has
    // nowhere to print a change.
    if stat {
        let inert: Vec<String> = ["min", "max", "goal"]
            .into_iter()
            .filter(|k| block.has_attr(k))
            .map(|k| format!("{k}="))
            .collect();
        if !inert.is_empty() {
            block.warnings.push(format!(
                "{} draw nothing on render=stat; a number has no scale",
                inert.join(", ")
            ));
        }
    } else if block.data.iter().any(|d| d.was.is_some()) || block.has_attr("better") {
        block
            .warnings
            .push("was= and better= are only drawn by render=stat".to_owned());
    }
    if let Some(better) = block.attrs.get("better")
        && better.as_str().and_then(Better::read).is_none()
    {
        let written = better.as_str().unwrap_or("true");
        block.warnings.push(format!(
            "better=\"{written}\" is not up or down; changes are drawn without a verdict"
        ));
    }
}

/// `values=3,5,4,9`: the one-line sparkline. Rows are the real grammar and win
/// outright: an agent that wrote both meant the rows.
fn series(block: &mut Block, values: &str) {
    if !block.data.is_empty() {
        block
            .warnings
            .push("values= is ignored when the block has - rows; the rows are the data".to_owned());
        return;
    }
    for raw in values.split(',') {
        let cell = js::trim(raw);
        if cell.is_empty() {
            continue;
        }
        match chart_number(cell) {
            Some(n) => block
                .data
                .push(datum(String::new(), n, String::new(), cell.to_owned())),
            None => block
                .warnings
                .push(format!("values= entry \"{cell}\" is not a number; skipped")),
        }
    }
}

/// Smallest and largest, by fold. `(0, 0)` with no values.
fn extent(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let mut any = false;
    let (mut lowest, mut highest) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in values {
        any = true;
        if v < lowest {
            lowest = v;
        }
        if v > highest {
            highest = v;
        }
    }
    if any { (lowest, highest) } else { (0.0, 0.0) }
}

/// Every authored bound that would clip a row, max first, as the warnings
/// that say so. The data wins, as the rows win over a card's `status=`; a
/// min= overruled beside a wrong max= is said too, never dropped in silence.
fn clip(block: &Block) -> Vec<String> {
    let mut said = Vec::new();
    if block.data.is_empty() {
        return said;
    }
    let (lowest, highest) = extent(block.data.iter().map(|d| d.value));
    if let Some(raw) = block.attr("max")
        && chart_number(raw).is_some_and(|max| max < highest)
    {
        let h = js::number(highest);
        said.push(format!(
            "max=\"{raw}\" is below the largest value ({h}); using {h} so nothing is clipped"
        ));
    }
    if let Some(raw) = block.attr("min")
        && chart_number(raw).is_some_and(|min| min > lowest)
    {
        let l = js::number(lowest);
        said.push(format!(
            "min=\"{raw}\" is above the smallest value ({l}); using {l} so nothing is clipped"
        ));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_thousands_magnitudes_percent_sign_and_nothing_else() {
        assert_eq!(chart_number("1,204"), Some(1204.0));
        assert_eq!(chart_number("12,345,678"), Some(12_345_678.0));
        assert_eq!(chart_number("4.8k"), Some(4800.0));
        assert_eq!(chart_number("2M"), Some(2_000_000.0));
        assert_eq!(chart_number("-3.5%"), Some(-3.5));
        assert_eq!(chart_number("+7 k %"), Some(7000.0));
        assert_eq!(chart_number(" 42 "), Some(42.0));
        for refused in [
            "24/12", "3/7", "lots", "", "1,2345", "1234,567", "1.", ".5", "1e3", "1,234,56", "kb",
        ] {
            assert_eq!(chart_number(refused), None, "{refused}");
        }
        assert_eq!(
            chart_number(&format!("{}b", "9".repeat(300))),
            Some(f64::INFINITY)
        );
    }

    /// The corpus's `chart-both-bounds-overruled-are-both-said`.
    #[test]
    fn both_overruled_bounds_are_said_max_first() {
        let doc = crate::parse(
            "@chart id=c min=50 max=1\n? C\n- a | 10\n- b | 20",
            crate::Fence::Complete,
        );
        assert_eq!(
            doc.blocks[0].warnings,
            [
                "max=\"1\" is below the largest value (20); using 20 so nothing is clipped",
                "min=\"50\" is above the smallest value (10); using 10 so nothing is clipped",
            ]
        );
    }
}
