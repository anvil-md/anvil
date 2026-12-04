//! The parser: line dispatch and the layout stack. A line's row is read in
//! `rows`, a finished block checked in `finish`, and each row's cells with
//! that row's type.
//!
//! Total by construction: no input reaches a panic. Agent-written text arrives
//! token by token, so every malformed shape degrades to something drawable
//! plus a warning (§11).

mod finish;
mod rows;

use self::finish::finish;
use self::rows::{Cursor, Spent, container_row, content_row, open_block, unknown_block};
use crate::model::{Block, Doc, Fence, Kind};
use crate::{a11y, header, js};

/// How deep layout nests. A container opened deeper is flattened: its blocks
/// still draw, one level up.
const MAX_LAYOUT_DEPTH: usize = 2;

/// Parses one fence's body into blocks (SPEC §3).
///
/// Never fails and never panics, whatever `source` holds: a malformed line
/// becomes something drawable and a warning on the block it touched.
/// `fence` says whether the closing delimiter has arrived (§5); every block
/// of a [`Fence::Partial`] doc refuses to stamp.
///
/// ```
/// use anvil_md::{Fence, Kind, parse};
///
/// let doc = parse(
///     "@choice id=env\n? Where should this deploy?\n- prod | Production\n- stage | Staging",
///     Fence::Complete,
/// );
/// let block = &doc.blocks[0];
/// assert_eq!(block.kind, Kind::Choice);
/// assert_eq!(block.id.as_ref().map(|id| id.as_str()), Some("env"));
/// assert_eq!(block.options.len(), 2);
/// assert!(block.warnings.is_empty());
/// ```
#[must_use]
pub fn parse(source: &str, fence: Fence) -> Doc {
    let mut parser = Parser::default();
    for line in source.split('\n') {
        parser.line(js::trim(line));
    }
    let mut blocks = parser.end();
    if fence == Fence::Partial {
        blocks.iter_mut().for_each(Block::mark_streaming);
    }
    Doc { blocks, fence }
}

#[derive(Default)]
struct Parser<'s> {
    blocks: Vec<Block>,
    /// The open containers, innermost last; never longer than
    /// `MAX_LAYOUT_DEPTH`. Each joins its parent when it closes, which is the
    /// place it opened at: nothing reaches the parent while it is open.
    open: Vec<Block>,
    /// Containers opened past the depth cap. They are always the innermost,
    /// so a count holds all a stack would, and `@end` drains them first.
    ghosts: usize,
    /// One flatten warning per parent, however many containers it swallowed.
    warned_flat: bool,
    /// The block rows go to, until the next header closes it.
    cur: Option<Block>,
    /// What the cursor's rows read with: its `steps=`, read once at its
    /// header, and the names its rows have used.
    cursor: Cursor,
    /// The cursor's edges counted but not kept, and the parse's room for
    /// compiled patterns.
    spent: Spent,
    /// The innermost open container is the cursor, so `? Title` titles it.
    on_container: bool,
    /// The cursor's lines, for its derived id.
    body: Vec<&'s str>,
}

impl<'s> Parser<'s> {
    /// Where a finished block goes: the innermost open container, else the doc.
    fn sink(&mut self) -> &mut Vec<Block> {
        match self.open.last_mut() {
            Some(container) => &mut container.children,
            None => &mut self.blocks,
        }
    }

    fn line(&mut self, line: &'s str) {
        if line.is_empty() || line.starts_with('#') {
            return;
        }
        if !line.starts_with('@') {
            self.content(line);
            return;
        }
        let name = header::header(line).map(|(kind, _)| kind.to_ascii_lowercase());
        if name.as_deref() == Some("end") {
            self.close_container(line);
            return;
        }
        self.close();
        if name
            .as_deref()
            .and_then(|name| name.parse().ok())
            .is_some_and(Kind::is_container)
        {
            self.open_container(line);
        } else {
            let (block, cursor) = open_block(line);
            self.cur = Some(block);
            self.cursor = cursor;
        }
    }

    fn content(&mut self, line: &'s str) {
        if self.cur.is_none() && !self.on_container {
            // Content before any header is an implicit note.
            self.cur = Some(Block::blank(Kind::Note));
            self.cursor = Cursor::default();
        }
        self.body.push(line);
        if self.on_container {
            if let Some(container) = self.open.last_mut() {
                container_row(line, container);
            }
        } else if let Some(block) = self.cur.as_mut() {
            content_row(line, block, &mut self.cursor, &mut self.spent);
        }
    }

    /// Finishes the cursor into its sink. A container was placed when it
    /// opened, so it is only let go of.
    fn close(&mut self) {
        let spill = std::mem::take(&mut self.spent.spill);
        if let Some(block) = self.cur.take() {
            let done = finish(block, &self.body, &spill);
            self.sink().push(done);
        }
        self.on_container = false;
        self.body.clear();
    }

    fn open_container(&mut self, line: &str) {
        if self.open.len() >= MAX_LAYOUT_DEPTH {
            self.ghosts += 1;
            if !self.warned_flat
                && let Some(parent) = self.open.last_mut()
            {
                parent.warnings.push(format!(
                    "layout nests {MAX_LAYOUT_DEPTH} deep at most; deeper containers are flattened"
                ));
                self.warned_flat = true;
            }
            return;
        }
        let (mut container, _) = open_block(line);
        // A container is never stamped, voided or targeted: an id would
        // promise it could be.
        if container
            .attrs
            .get("id")
            .is_some_and(|id| id.as_str() != Some(""))
        {
            container.warnings.push(
                "layout has no id: a @grid or @stack is never stamped, voided or targeted"
                    .to_owned(),
            );
        }
        // It never passes through finish().
        let problems = a11y::problems(&container);
        container.warnings.extend(problems);
        self.open.push(container);
        self.on_container = true;
    }

    fn close_container(&mut self, line: &str) {
        self.close();
        if self.ghosts > 0 {
            self.ghosts -= 1;
        } else if let Some(container) = self.open.pop() {
            self.warned_flat = false;
            self.sink().push(container);
        } else {
            let stray = "stray @end with no open @grid or @stack".to_owned();
            self.blocks.push(unknown_block(line, stray));
        }
    }

    /// An unclosed container is not an error: a fence cut off mid-grid draws
    /// what arrived, the way an unclosed fence closes at the end.
    fn end(mut self) -> Vec<Block> {
        self.close();
        while let Some(container) = self.open.pop() {
            self.sink().push(container);
        }
        self.blocks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containers_nest_two_deep_and_flatten_below() {
        let doc = parse(
            "@grid\n@stack\n@grid\n@note\n> deep\n@end\n@end\n@end\n@note\n> after",
            Fence::Complete,
        );
        assert_eq!(doc.blocks.len(), 2);
        let grid = &doc.blocks[0];
        assert_eq!(grid.children.len(), 1);
        let stack = &grid.children[0];
        assert_eq!(stack.children.len(), 1);
        assert_eq!(stack.children[0].prose, "deep");
        assert!(stack.warnings[0].starts_with("layout nests 2 deep"));
        assert_eq!(doc.blocks[1].prose, "after");
    }

    #[test]
    fn a_stray_end_is_a_warned_note_with_no_id() {
        let doc = parse("@end", Fence::Complete);
        assert_eq!(doc.blocks[0].kind, Kind::Note);
        assert_eq!(doc.blocks[0].id, None);
        assert_eq!(doc.blocks[0].prose, "@end");
    }
}
