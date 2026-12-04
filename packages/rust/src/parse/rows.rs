//! A block's header, and what one sigil line adds to it.

use std::collections::HashSet;

use crate::cells::{dial_row, field_row, meta_row, option_row};
use crate::check::PatternRoom;
use crate::flow::Spill;
use crate::header::{self, key_at};
use crate::js::whole_number;
use crate::model::{Attr, Block, DEFAULT_STEPS, Kind, MAX_STEPS, MIN_STEPS, clamp_whole};
use crate::row::TaskState;
use crate::{chart, flow, js, task};

/// The block a header line opens, and the cursor its rows are read with.
pub(super) fn open_block(line: &str) -> (Block, Cursor) {
    let head = header::header(line);
    let name = head
        .map(|(kind, _)| kind.to_ascii_lowercase())
        .unwrap_or_default();
    let mut block = match name.parse() {
        Ok(kind) => {
            let mut block = Block::blank(kind);
            block.attrs = header::attrs(head.map_or("", |(_, rest)| rest));
            block
        }
        Err(_) => {
            let name = if name.is_empty() { "?" } else { &name };
            unknown_block(line, format!("unknown block \"@{name}\""))
        }
    };
    if block.kind.picks() {
        read_bounds(&mut block);
    }
    // steps= is a @scale's (§4.8): read, clamped and warned about there only.
    let steps = if block.kind == Kind::Scale {
        read_steps(&mut block)
    } else {
        DEFAULT_STEPS
    };
    (block, Cursor::new(steps))
}

/// `min=` and `max=` on a freshly opened @choice or @gallery (§11). The stamp
/// and the `default=` check read them as whole numbers, so one that is not
/// is not used, and that is said, as `steps=` says it.
fn read_bounds(block: &mut Block) {
    for (key, using) in [("min", "1"), ("max", "every row")] {
        let warning = block
            .attr(key)
            .filter(|said| whole_number(said).is_none())
            .map(|said| format!("{key}=\"{said}\" is not a whole number, using {using}"));
        block.warnings.extend(warning);
    }
}

/// `steps=` on a freshly opened @scale (§11): a whole number outside 2..11 is
/// clamped to the nearer end, anything else is 5, and both say so. The
/// result is written back, so a renderer reading the attribute reaches the
/// number the parse used rather than a second reading of the raw text.
fn read_steps(block: &mut Block) -> u32 {
    let said = match block.attrs.get("steps") {
        None => return DEFAULT_STEPS,
        // The reference reads a bare attribute as `true`, and says so.
        Some(Attr::Bare) => "true",
        Some(Attr::Value(raw)) => raw.as_str(),
    };
    let n = whole_number(said);
    let steps = n.map_or(DEFAULT_STEPS, |n| clamp_whole(n, MIN_STEPS, MAX_STEPS));
    let warning = match n {
        None => Some(format!(
            "steps=\"{said}\" is not a whole number, using {steps}"
        )),
        Some(n) if n != i64::from(steps) => Some(format!(
            "steps=\"{said}\" is out of range {MIN_STEPS}..{MAX_STEPS}, using {steps}"
        )),
        Some(_) => None,
    };
    block.warnings.extend(warning);
    block.attrs.set("steps", Attr::Value(steps.to_string()));
    steps
}

/// What the cursor's rows need from the rows before them: the track a `%`
/// row sits on, and the field and dial names so far, so what is wrong with a
/// repeat that is never drawn is not said (see `cells::row_says`).
#[derive(Debug)]
pub(super) struct Cursor {
    steps: u32,
    fields: HashSet<String>,
    dials: HashSet<String>,
}

impl Cursor {
    pub(super) fn new(steps: u32) -> Self {
        Self {
            steps,
            fields: HashSet::new(),
            dials: HashSet::new(),
        }
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new(DEFAULT_STEPS)
    }
}

/// What an unknown header or a stray `@end` becomes: the line, drawn as a
/// warned note, so nothing the agent wrote disappears.
pub(super) fn unknown_block(line: &str, warning: String) -> Block {
    let mut block = Block::blank(Kind::Note);
    block.attrs.set("tone", Attr::Value("warn".to_owned()));
    block.prose = line.to_owned();
    block.warnings.push(warning);
    block
}

/// A container holds blocks and a `?` title, nothing else. Any other row is
/// said out loud rather than parsed into something nothing draws.
pub(super) fn container_row(line: &str, container: &mut Block) {
    match line.strip_prefix('?') {
        Some(rest) => join(&mut container.prompt, js::trim(rest), "\n"),
        None => {
            let sigil = line.chars().next().unwrap_or_default();
            container.warnings.push(format!(
                "@{} holds blocks, not \"{sigil}\" rows; this line is not drawn",
                container.kind.as_str()
            ));
        }
    }
}

/// What rows spend of the parse's caps: the cursor's edges counted but not
/// kept, and what is left of the whole parse's room for compiled patterns.
#[derive(Debug, Default)]
pub(super) struct Spent {
    pub(super) spill: Spill,
    pub(super) patterns: PatternRoom,
}

/// One line under a block header. The first character is the sigil; a line
/// with none folds into the prompt, so a forgotten sigil draws slightly wrong
/// instead of vanishing.
pub(super) fn content_row(line: &str, block: &mut Block, cursor: &mut Cursor, spent: &mut Spent) {
    let Some(sigil) = line.chars().next() else {
        return;
    };
    let rest = js::trim(&line[sigil.len_utf8()..]);
    match sigil {
        '?' => join(&mut block.prompt, rest, "\n"),
        ':' => join(&mut block.subtext, rest, " "),
        '>' => prose_row(rest, block),
        '-' => dash_row(rest, block, &mut spent.spill),
        '+' => meta_row(rest, block),
        '_' => field_row(rest, block, &mut cursor.fields, &mut spent.patterns),
        '%' => dial_row(rest, block, cursor.steps, &mut cursor.dials),
        _ => {
            // A header is ONE line (§3.2). A wrapped one would otherwise fold
            // `from="…" ask="…"` into the prompt without a word.
            if key_at(line).is_some_and(|key| line[key.len()..].starts_with('=')) {
                let first = line.split(js::is_space).next().unwrap_or(line);
                block.warnings.push(format!(
                    "\"{first}\" looks like a wrapped @ header; keep attributes on one line"
                ));
            }
            join(&mut block.prompt, line, "\n");
        }
    }
}

fn join(into: &mut String, next: &str, sep: &str) {
    if !into.is_empty() {
        into.push_str(sep);
    }
    into.push_str(next);
}

const fn has_tasks(kind: Kind) -> bool {
    matches!(kind, Kind::Card | Kind::Board)
}

/// `>` is a note's prose, except under a task row, where it is that row's
/// detail: the sentence attached to the thing above it, in both places.
fn prose_row(rest: &str, block: &mut Block) {
    if has_tasks(block.kind)
        && let Some(last) = block.tasks.last_mut()
    {
        join(&mut last.detail, rest, "\n");
    } else {
        join(&mut block.prose, rest, "\n");
    }
}

/// A `-` row is an option, a task, a datum, a node or an edge. The block kind
/// and the checkbox decide; a box where it means nothing is warned about and
/// the row still draws.
fn dash_row(rest: &str, block: &mut Block, spill: &mut Spill) {
    let boxed = task::task_box(rest);
    let state = boxed.and_then(|(mark, _)| TaskState::from_box(mark));
    let unboxed = boxed.map_or(rest, |(_, tail)| tail);
    let mark = boxed.map(|(mark, _)| mark);
    if let Some(warning) = box_warning(block.kind, mark, state.is_some()) {
        block.warnings.push(warning);
    }
    let todo = state.unwrap_or(TaskState::Todo);
    match block.kind {
        Kind::Chart => chart::datum_row(unboxed, block),
        Kind::Flow => flow::flow_row(todo, boxed.is_some(), unboxed, block, spill),
        kind if has_tasks(kind) => task::task_row(todo, unboxed, block),
        // An option row keeps a box it cannot read as part of its value.
        _ => option_row(if state.is_some() { unboxed } else { rest }, block),
    }
}

/// What a row's box, or its missing box, earns on a block of `kind`.
fn box_warning(kind: Kind, mark: Option<&str>, known: bool) -> Option<String> {
    match (kind, mark) {
        (Kind::Chart, Some(mark)) => Some(format!(
            "[{mark}] state ignored: a @chart row is a value, not a task"
        )),
        (Kind::Chart, None) => None,
        (_, Some(mark)) if !known => Some(format!("unknown task state \"[{mark}]\", using todo")),
        (kind, None) if has_tasks(kind) => {
            Some("task row with no [ ] state, using todo".to_owned())
        }
        (kind, Some(mark)) if kind != Kind::Flow && !has_tasks(kind) => Some(format!(
            "[{mark}] state ignored: only @card and @board have task rows"
        )),
        _ => None,
    }
}
