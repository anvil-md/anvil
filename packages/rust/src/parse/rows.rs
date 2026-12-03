//! A block's header, and what one sigil line adds to it.

use crate::cells::{dial_row, field_row, meta_row, option_row};
use crate::check::PatternRoom;
use crate::flow::Spill;
use crate::header::{self, key_at};
use crate::model::{Attr, Block, DEFAULT_STEPS, Kind, valid_steps};
use crate::row::TaskState;
use crate::{chart, flow, js, task};

/// The block a header line opens, and its `steps=`.
pub(super) fn open_block(line: &str) -> (Block, u32) {
    let head = header::header(line);
    let name = head
        .map(|(kind, _)| kind.to_ascii_lowercase())
        .unwrap_or_default();
    let mut block = match Kind::from_name(&name) {
        Some(kind) => {
            let mut block = Block::blank(kind);
            block.attrs = header::attrs(head.map_or("", |(_, rest)| rest));
            block
        }
        None => {
            let name = if name.is_empty() { "?" } else { &name };
            unknown_block(line, format!("unknown block \"@{name}\""))
        }
    };
    let steps = read_steps(&mut block);
    (block, steps)
}

/// `steps=`, warned and written back as the default when out of range, so a
/// renderer reading the attribute reaches the number the parse used.
fn read_steps(block: &mut Block) -> u32 {
    let Some(raw) = block.attr("steps") else {
        return DEFAULT_STEPS;
    };
    if let Some(steps) = valid_steps(raw) {
        return steps;
    }
    let warning = format!("steps=\"{raw}\" out of range, using {DEFAULT_STEPS}");
    block.warnings.push(warning);
    block
        .attrs
        .set("steps", Attr::Value(DEFAULT_STEPS.to_string()));
    DEFAULT_STEPS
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
pub(super) fn content_row(line: &str, block: &mut Block, steps: u32, spent: &mut Spent) {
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
        '_' => field_row(rest, block, &mut spent.patterns),
        '%' => dial_row(rest, block, steps),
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
