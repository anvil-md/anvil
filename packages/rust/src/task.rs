//! Task rows on @card and @board, and the numbers counted from them (§4.12.1).
//!
//! There is no `progress=` attribute to read. An agent that writes `3/7` above
//! nine subtasks is lying, and the language gives it no vocabulary to: every
//! number a card draws is counted from the rows on screen.

use crate::cells::cells;
use crate::js;
use crate::model::Block;
use crate::row::{Rollup, Task, TaskState};

/// `^\[([^\]]?)\]\s*(.*)$`: the leading box's character (one UTF-16 unit, or
/// none) and the rest of the row.
pub(crate) fn task_box(rest: &str) -> Option<(&str, &str)> {
    let inner = rest.strip_prefix('[')?;
    let (state, after) = match inner.strip_prefix(']') {
        Some(after) => ("", after),
        None => {
            let c = inner.chars().next()?;
            // One unit: an astral character is two, and never fits the box.
            if c.len_utf16() != 1 {
                return None;
            }
            let (state, tail) = inner.split_at(c.len_utf8());
            (state, tail.strip_prefix(']')?)
        }
    };
    let tail = after.trim_start_matches(js::is_space);
    (!tail.contains(js::is_line_break)).then_some((state, tail))
}

/// `- [x] ref | Label | meta`
pub(crate) fn task_row(state: TaskState, rest: &str, block: &mut Block) {
    let mut parts = cells(rest).into_iter();
    let reference = parts.next().unwrap_or_default();
    if reference.is_empty() {
        block.warnings.push("task row with no ref".to_owned());
        return;
    }
    let label = parts.next().filter(|l| !l.is_empty());
    let (meta, rollup) = meta_cell(parts.next().unwrap_or_default(), &mut block.warnings);
    block.tasks.push(Task {
        state,
        label: label.unwrap_or_else(|| reference.clone()),
        reference,
        meta,
        detail: String::new(),
        rollup,
    });
}

/// A task's meta cell, without the rollup count it ended in, and that count.
fn meta_cell(meta: String, warnings: &mut Vec<String>) -> (String, Option<Rollup>) {
    let Some((cut, count)) = rollup_at_end(&meta) else {
        if has_count(&meta) {
            // Mid-cell is ambiguous, "PR 3/7 checks" and "due 24/12" are not
            // rollups, so it is refused out loud rather than guessed at.
            warnings.push(format!(
                "\"{meta}\" looks like a count but is not a rollup; write \"· n/m\" to roll it up"
            ));
        }
        return (meta, None);
    };
    // A child claiming 9 of 4 is a typo, not a count to clamp: clamping
    // laundered it into a confident 4/4, an open row drawn 100% done.
    if count.done > count.total {
        warnings.push(format!(
            "\"{}/{}\" claims more done than total; not rolled up",
            count.done, count.total
        ));
        return (meta, None);
    }
    let text = meta[..cut].trim_end_matches(|c| js::is_space(c) || c == '·' || c == ',');
    (text.to_owned(), Some(count))
}

/// `(^|\s*[·,]\s*)(\d{1,4})\s*\/\s*(\d{1,4})\s*$`: a child's own count at the
/// end of its meta cell, after an EXPLICIT separator. With a space as the
/// separator, `due 24/12` scored twelve of twelve and drew the card done.
/// Returns where the separator ends, and the count.
///
/// The leftmost match wins, and at the start `^` is tried before a separator.
/// Every start inside a run of spaces reaches the same separator, so the
/// separators are walked rather than the starts: per start was quadratic in
/// the run.
fn rollup_at_end(meta: &str) -> Option<(usize, Rollup)> {
    if let Some(count) = count_to_end(meta) {
        return Some((0, count));
    }
    meta.match_indices(['·', ',']).find_map(|(at, sep)| {
        let after = meta[at + sep.len()..].trim_start_matches(js::is_space);
        count_to_end(after).map(|count| (meta.len() - after.len(), count))
    })
}

/// `(\d{1,4})\s*\/\s*(\d{1,4})\s*$`, anchored where `s` starts.
fn count_to_end(s: &str) -> Option<Rollup> {
    let (done, rest) = leading_digits(s)?;
    let rest = rest.trim_start_matches(js::is_space).strip_prefix('/')?;
    let (total, rest) = leading_digits(rest.trim_start_matches(js::is_space))?;
    rest.trim_start_matches(js::is_space)
        .is_empty()
        .then_some(Rollup { done, total })
}

/// One to four ASCII digits, and what follows them. A longer run is no count.
fn leading_digits(s: &str) -> Option<(u32, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    if !(1..=4).contains(&end) {
        return None;
    }
    let (digits, rest) = s.split_at(end);
    Some((digits.parse().ok()?, rest))
}

/// `\d{1,4}\s*\/\s*\d{1,4}` anywhere: a slash with a digit on each side, past
/// any spaces.
fn has_count(meta: &str) -> bool {
    meta.match_indices('/').any(|(i, _)| {
        let before = meta[..i].trim_end_matches(js::is_space);
        let after = meta[i + 1..].trim_start_matches(js::is_space);
        before.ends_with(|c: char| c.is_ascii_digit())
            && after.starts_with(|c: char| c.is_ascii_digit())
    })
}

/// A card's or board's progress, counted from its rows (§4.12.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Rows done, or with any rollup, the children's parts done.
    pub done: u64,
    /// Rows, or with any rollup, the children's parts, a bare row counting 1 of 1.
    pub total: u64,
    /// `done` of `total` as a whole percentage, rounded; 0 when nothing counts.
    pub pct: u32,
    /// True when at least one row carried its own `n/m` and the bar sums children.
    pub rollup: bool,
    counts: [u64; 4],
}

impl Progress {
    /// How many rows are in `state`.
    #[must_use]
    pub const fn count(&self, state: TaskState) -> u64 {
        self.counts[state.index()]
    }
}

impl Block {
    /// The progress counted from the task rows. No attribute can move it.
    ///
    /// When any row carries its own `n/m`, every row contributes its pair and
    /// a bare row counts as 1 of 1, so mixing the two stays exact.
    #[must_use]
    pub fn progress(&self) -> Progress {
        let rollup = self.tasks.iter().any(|t| t.rollup.is_some());
        let mut counts = [0; 4];
        let (mut done, mut total) = (0_u64, 0_u64);
        for t in &self.tasks {
            counts[t.state.index()] += 1;
            let bare = u64::from(t.state == TaskState::Done);
            let (d, n) = match t.rollup {
                Some(r) if rollup => (u64::from(r.done), u64::from(r.total)),
                _ => (bare, 1),
            };
            done += d;
            total += n;
        }
        // Both counts stay far below 2^53 for any fence that fits in memory.
        let share = if total > 0 {
            (done as f64 / total as f64 * 100.0).round()
        } else {
            0.0
        };
        Progress {
            done,
            total,
            pct: share as u32,
            rollup,
            counts,
        }
    }
}

/// The state the rows add up to. Nothing authored reaches this.
pub(crate) fn counted_status(p: &Progress) -> TaskState {
    if p.total == 0 {
        TaskState::Todo
    } else if p.count(TaskState::Blocked) > 0 && p.count(TaskState::Flight) == 0 && p.done == 0 {
        TaskState::Blocked
    } else if p.done == 0 {
        TaskState::Todo
    } else if p.done == p.total {
        TaskState::Done
    } else {
        TaskState::Flight
    }
}

/// Does an authored `status=` contradict the rows? `blocked` never does: a
/// card can be blocked at any progress, a fact the rows cannot know.
pub(crate) fn status_conflict(block: &Block) -> Option<String> {
    let authored = block.attr("status")?.to_lowercase();
    let known = matches!(authored.as_str(), "todo" | "flight" | "done");
    let p = block.progress();
    if !known || p.total == 0 {
        return None;
    }
    let counted = counted_status(&p);
    if counted.as_str() == authored || counted == TaskState::Blocked {
        return None;
    }
    Some(format!(
        "status=\"{authored}\" contradicts {}/{}; using \"{}\"",
        p.done,
        p.total,
        counted.as_str()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roll(meta: &str) -> Option<(String, u32, u32)> {
        rollup_at_end(meta).map(|(cut, r)| (meta[..cut].to_owned(), r.done, r.total))
    }

    #[test]
    fn a_rollup_needs_the_start_or_an_explicit_separator() {
        assert_eq!(roll("3/7"), Some((String::new(), 3, 7)));
        assert_eq!(roll("Kit · 6/6"), Some(("Kit · ".to_owned(), 6, 6)));
        assert_eq!(roll("a,b, 3/4"), Some(("a,b, ".to_owned(), 3, 4)));
        assert_eq!(roll(",1/2"), Some((",".to_owned(), 1, 2)));
        assert_eq!(roll("a   ·  ,  3/4"), Some(("a   ·  ,  ".to_owned(), 3, 4)));
        assert_eq!(
            roll("a, 1/2 x, 3/4 "),
            Some(("a, 1/2 x, ".to_owned(), 3, 4))
        );
        assert_eq!(roll("due 24/12"), None);
        assert_eq!(roll("12345/6"), None);
        assert_eq!(roll("1/2 x"), None);
        assert_eq!(roll(""), None);
    }

    #[test]
    fn a_count_anywhere_is_only_a_hint() {
        assert!(has_count("PR 3/7 checks"));
        assert!(has_count("12345 / 6"));
        assert!(!has_count("a/b"));
        assert!(!has_count("1/"));
    }

    #[test]
    fn the_box_is_one_utf16_unit_or_nothing() {
        assert_eq!(task_box("[x] a"), Some(("x", "a")));
        assert_eq!(task_box("[] a"), Some(("", "a")));
        assert_eq!(task_box("[]]"), Some(("", "]")));
        assert_eq!(task_box("[xy] a"), None);
        assert_eq!(task_box("[😀] a"), None);
        assert_eq!(task_box("[x] a\rb"), None);
        assert_eq!(task_box("[\r] a"), Some(("\r", "a")));
    }
}
