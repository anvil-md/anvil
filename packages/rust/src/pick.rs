//! `recommend=` (§4.1.1) and `default=` (§4.1.3): an agent's opinion about a
//! question, held where it cannot answer the question for the human.

use std::collections::{HashMap, HashSet};

use crate::js;
use crate::model::{Block, Kind, count};
use crate::row::{FieldType, TaskState};

/// What is wrong with `recommend=`, or `None` when it names a row the human
/// can pick. A name that points at nothing is dropped whole, never matched to
/// the nearest row: that would put the agent's weight behind a row it never
/// named. On a card it must be an OPEN row, because only `[ ]` rows are picked.
pub(crate) fn recommend_problem(block: &Block) -> Option<String> {
    let raw = block.attrs.get("recommend")?;
    if !matches!(block.kind, Kind::Choice | Kind::Gallery | Kind::Card) {
        return Some(format!(
            "recommend= has nothing to mark on @{}; only @choice, @gallery and an asking @card have rows to pick",
            block.kind.as_str()
        ));
    }
    let want = raw.as_str().map_or("", js::trim);
    if want.is_empty() {
        return Some("recommend= names no option; nothing is marked".to_owned());
    }
    if block.kind != Kind::Card {
        let named = block.options.iter().any(|o| o.value == want);
        return (!named)
            .then(|| format!("recommend=\"{want}\" names no option; nothing is marked"));
    }
    if block.attr("ask").is_none_or(str::is_empty) {
        return Some("recommend= needs ask=; a record has nothing to recommend".to_owned());
    }
    match block.tasks.iter().find(|t| t.reference == want) {
        None => Some(format!(
            "recommend=\"{want}\" names no row; nothing is marked"
        )),
        Some(row) if row.state != TaskState::Todo => Some(format!(
            "recommend=\"{want}\" is a {} row and only open rows can be picked; nothing is marked",
            row.state.as_str()
        )),
        Some(_) => None,
    }
}

/// What `default=` settled to: the names that stand, in block order, and one
/// problem per name dropped.
#[derive(Default)]
struct Settled<'b> {
    kept: Vec<&'b str>,
    problems: Vec<String>,
}

impl<'b> Settled<'b> {
    fn refused(problem: String) -> Self {
        Self {
            kept: Vec::new(),
            problems: vec![problem],
        }
    }
}

/// `default=email,push`: trimmed, empty entries dropped, each name once, in
/// the order written.
fn default_names(block: &Block) -> Vec<&str> {
    let Some(raw) = block.attr("default") else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    raw.split(',')
        .map(js::trim)
        .filter(|name| !name.is_empty() && seen.insert(*name))
        .collect()
}

/// `default=` checked entry by entry (§4.1.3).
///
/// A box may arrive checked only where a submit button stands between the
/// default and the stamp: a single-select stamps on the click, so a pre-picked
/// row is one keystroke from the agent answering its own question. Two rows are
/// never pre-checked even then: a destructive row, and a required switch, which
/// is consent. And a default set the block's own `min=`/`max=` refuses is
/// dropped whole: "accepted" has to be an answer the human can submit untouched.
fn settle(block: &Block) -> Settled<'_> {
    if !block.has_attr("default") {
        return Settled::default();
    }
    let names = default_names(block);
    match block.kind {
        Kind::Input => return settle_switches(block, &names),
        Kind::Choice | Kind::Gallery => {}
        kind => {
            return Settled::refused(format!(
                "default= has nothing to pre-check on @{}; only select=many rows and bool fields in @input can arrive checked",
                kind.as_str()
            ));
        }
    }
    if !block.is_multi() {
        return Settled::refused("default= needs select=many: a single-select stamps on the click, so a pre-picked row would be the agent answering its own question; nothing is pre-checked".to_owned());
    }
    settle_rows(block, &names)
}

/// `default=` on a select=many @choice or @gallery: option rows, never a
/// destructive one, and only a set the block's bounds accept.
fn settle_rows<'b>(block: &'b Block, names: &[&'b str]) -> Settled<'b> {
    if names.is_empty() {
        return Settled::refused("default= names no option; nothing is pre-checked".to_owned());
    }
    let rows = first_by(&block.options, |o| &o.value);
    let mut kept = HashSet::new();
    let mut problems = Vec::new();
    for &name in names {
        match rows.get(name) {
            None => problems.push(format!(
                "default=\"{name}\" names no option; it is not pre-checked"
            )),
            Some(row) if row.danger => problems.push(format!(
                "default=\"{name}\" is a destructive row; a destructive row is never pre-checked"
            )),
            Some(_) => {
                kept.insert(name);
            }
        }
    }
    if kept.is_empty() {
        return Settled {
            kept: Vec::new(),
            problems,
        };
    }
    if let Some(bound) = outside_bounds(block, kept.len()) {
        let rows = if kept.len() == 1 { "row" } else { "rows" };
        problems.push(format!(
            "default= checks {} {rows} and {bound} refuses that; defaults the submit button would refuse cannot be accepted, so nothing is pre-checked",
            kept.len()
        ));
        return Settled {
            kept: Vec::new(),
            problems,
        };
    }
    // Row order, not the order written: the stamp's values= is in row order
    // too, and "accepted" compares the two.
    let kept = block
        .options
        .iter()
        .filter(|o| kept.contains(o.value.as_str()))
        .map(|o| o.value.as_str())
        .collect();
    Settled { kept, problems }
}

/// The `min=`/`max=` a set of `checked` rows breaks, as written in the
/// warning: the bounds the stamp refuses by, so "accepted" is always an
/// answer it takes.
fn outside_bounds(block: &Block, checked: usize) -> Option<String> {
    let checked = count(checked);
    let (min, max) = block.pick_range(block.options.len());
    if checked > max {
        Some(format!("max={max}"))
    } else if checked < min {
        Some(format!("min={min}"))
    } else {
        None
    }
}

fn settle_switches<'b>(block: &'b Block, names: &[&'b str]) -> Settled<'b> {
    if names.is_empty() {
        return Settled::refused("default= names no field; nothing is switched on".to_owned());
    }
    let fields = first_by(&block.fields, |f| &f.name);
    let mut kept = HashSet::new();
    let mut problems = Vec::new();
    for &name in names {
        match fields.get(name) {
            None => problems.push(format!("default=\"{name}\" names no field; it is not switched on")),
            Some(f) if f.kind != FieldType::Bool => problems.push(format!(
                "default=\"{name}\" is a {} field; only a bool switch can arrive on",
                f.kind.as_str()
            )),
            Some(f) if f.required => problems.push(format!(
                "default=\"{name}\" is a required switch, which is consent; consent is never pre-checked"
            )),
            Some(_) => {
                kept.insert(name);
            }
        }
    }
    let kept = block
        .fields
        .iter()
        .filter(|f| kept.contains(f.name.as_str()))
        .map(|f| f.name.as_str())
        .collect();
    Settled { kept, problems }
}

/// Rows by name, the first of a name winning as `find` would: one pass, so
/// `default=` naming n entries over n rows is not n² comparisons.
pub(crate) fn first_by<'r, T>(
    rows: &'r [T],
    name: impl Fn(&'r T) -> &'r String,
) -> HashMap<&'r str, &'r T> {
    let mut index = HashMap::with_capacity(rows.len());
    for row in rows {
        index.entry(name(row).as_str()).or_insert(row);
    }
    index
}

/// What is wrong with `default=`, one entry per name dropped.
pub(crate) fn default_problems(block: &Block) -> Vec<String> {
    settle(block).problems
}

impl Block {
    /// The row `recommend=` marks: marked, never selected (§4.1.1). `None`
    /// when there is no recommendation, or it names nothing the human can pick.
    #[must_use]
    pub fn recommended(&self) -> Option<&str> {
        let raw = self.attr("recommend")?;
        recommend_problem(self).is_none().then(|| js::trim(raw))
    }

    /// The row values, or on an @input the bool field names, that arrive
    /// checked (§4.1.3), in block order. Empty when there is no `default=` or
    /// nothing it named could stand.
    #[must_use]
    pub fn defaulted(&self) -> Vec<&str> {
        settle(self).kept
    }
}
