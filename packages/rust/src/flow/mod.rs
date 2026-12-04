//! @flow: node and edge rows, and the layered layout they resolve to (§4.17).
//!
//! This file reads the rows and checks the caps at parse time; `layout`
//! ranks what a renderer draws from them.

mod layout;

use std::collections::HashSet;

use self::layout::MAX_FLOW_NODES;
pub use self::layout::{FlowEdge, FlowLayout};
use crate::cells::{cells, key_cell};
use crate::js;
use crate::model::Block;
use crate::row::{Edge, Node, Shape, TaskState};

/// How many arrows a flow draws. A separate cap from the nodes', because forty
/// nodes admit sixteen hundred edges and the ranking relaxation is
/// O(nodes × edges).
const MAX_FLOW_EDGES: usize = 120;

/// How many edges a block keeps: every edge forty nodes can have, once each.
const MAX_KEPT_EDGES: usize = MAX_FLOW_NODES * MAX_FLOW_NODES;

/// How many label bytes a block copies into a chain's segments past each
/// row's first forty (all one chain can draw). A chain shares one label, and
/// ten thousand hops under a long one was an allocation quadratic in the
/// line's length.
const MAX_LABEL_COPIES: usize = 1 << 20;

/// The edges a block counted but did not keep, so the caps' warnings still
/// count every edge and every node one names.
#[derive(Debug, Default)]
pub(crate) struct Spill {
    edges: usize,
    names: HashSet<String>,
    copied: usize,
}

/// The directed arrows, longest first: `-->` before `->`.
const DIRECTED: [&str; 4] = ["-->", "->", "=>", "→"];

/// Splits a flow row's first cell on its arrows. `->` needs no spaces; `--` is
/// a hyphen away from `dead-letter`, so it is an arrow only with whitespace on
/// both sides. Returns the hops and, per gap, whether it was undirected.
fn split_arrows(s: &str) -> (Vec<String>, Vec<bool>) {
    let mut hops = Vec::new();
    let mut undirected = Vec::new();
    let mut cur = String::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let arrow = DIRECTED
            .iter()
            .find(|a| rest.starts_with(**a))
            .map(|a| (a.len(), false))
            .or_else(|| undirected_arrow(rest).map(|len| (len, true)));
        if let Some((len, plain)) = arrow {
            hops.push(js::trim(&cur).to_owned());
            undirected.push(plain);
            cur.clear();
            rest = &rest[len..];
        } else {
            cur.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    hops.push(js::trim(&cur).to_owned());
    (hops, undirected)
}

/// `^\s(--|—)\s`: exactly one space on each side. The byte length, if it is one.
fn undirected_arrow(s: &str) -> Option<usize> {
    let mut chars = s.char_indices();
    let (_, open) = chars.next()?;
    let body = &s[open.len_utf8()..];
    let dash = ["--", "—"].into_iter().find(|d| body.starts_with(*d))?;
    let close = body[dash.len()..].chars().next()?;
    (js::is_space(open) && js::is_space(close))
        .then(|| open.len_utf8() + dash.len() + close.len_utf8())
}

const SHAPE_KEY: [&str; 1] = ["shape"];

/// `- [x] id | Label | note | shape=…` declares a node; `- a -> b | label`
/// connects two. One sigil, and the arrow tells them apart.
pub(crate) fn flow_row(
    state: TaskState,
    boxed: bool,
    rest: &str,
    block: &mut Block,
    spill: &mut Spill,
) {
    let mut parts = cells(rest).into_iter();
    let head = parts.next().unwrap_or_default();
    let (hops, undirected) = split_arrows(&head);
    if hops.len() == 1 {
        node_row(head, parts, state, block);
        return;
    }
    if boxed {
        // The box means "this step already has an answer", and an edge is not
        // a step. It belongs on the node row that declares one side.
        block.warnings.push(
            "a [ ] state on an edge row is ignored; put it on the node row instead".to_owned(),
        );
    }
    let chain = Chain {
        head: &head,
        hops: &hops,
        undirected: &undirected,
    };
    edge_row(&chain, parts.collect(), block, spill);
}

/// `- [x] id | Label | note | shape=…`: a node, declared, its cells after the id.
fn node_row(id: String, cells: impl Iterator<Item = String>, state: TaskState, block: &mut Block) {
    if id.is_empty() {
        block.warnings.push("flow row with no node id".to_owned());
        return;
    }
    let mut shape = Shape::Box;
    let mut positional = Vec::new();
    for cell in cells {
        let Some((_, want)) = key_cell(&cell, &SHAPE_KEY) else {
            positional.push(cell);
            continue;
        };
        let want = js::trim(want).to_lowercase();
        match want.parse() {
            Ok(known) => shape = known,
            Err(_) => block.warnings.push(format!(
                "unknown shape \"{want}\", drawn as a box. Known: box, round, diamond"
            )),
        }
    }
    let mut positional = positional.into_iter();
    let label = positional.next().filter(|l| !l.is_empty());
    block.nodes.push(Node {
        label: label.unwrap_or_else(|| id.clone()),
        id,
        note: positional.next().unwrap_or_default(),
        state,
        shape,
        declared: true,
    });
}

/// An edge row's first cell, split on its arrows.
struct Chain<'r> {
    head: &'r str,
    hops: &'r [String],
    undirected: &'r [bool],
}

fn edge_row(chain: &Chain<'_>, cells: Vec<String>, block: &mut Block, spill: &mut Spill) {
    // A chain shares one label across its segments.
    let label = cells
        .into_iter()
        .find(|c| key_cell(c, &SHAPE_KEY).is_none())
        .unwrap_or_default();
    let mut made = false;
    let mut kept = 0;
    for (i, pair) in chain.hops.windows(2).enumerate() {
        let [from, to] = pair else { continue };
        if from.is_empty() || to.is_empty() {
            continue;
        }
        made = true;
        // `a -> a` ranks fine and draws as a loop, but it is almost always a
        // copy-paste rather than a deliberate self-transition.
        if from == to {
            block
                .warnings
                .push(format!("\"{from} -> {to}\" points at itself"));
        } else if spill.keeps(block.edges.len(), kept, &label) {
            kept += 1;
            block.edges.push(Edge {
                from: from.clone(),
                to: to.clone(),
                label: label.clone(),
                undirected: chain.undirected.get(i).copied().unwrap_or(false),
            });
        } else {
            spill.count(from, to);
        }
    }
    if !made {
        block.warnings.push(format!(
            "\"{}\" is an arrow with nothing on one side of it",
            chain.head
        ));
    }
}

impl Spill {
    /// Whether the block keeps one more edge labeled `label`, `kept` of its
    /// row's already kept: never past the block's edge cap, and past a row's
    /// first forty segments only while the label copies fit their budget.
    /// A kept edge's label copy is booked.
    fn keeps(&mut self, edges: usize, kept: usize, label: &str) -> bool {
        let copied = self.copied.saturating_add(label.len());
        let affordable = kept < MAX_FLOW_NODES || copied <= MAX_LABEL_COPIES;
        if edges >= MAX_KEPT_EDGES || !affordable {
            return false;
        }
        self.copied = copied;
        true
    }

    fn count(&mut self, from: &str, to: &str) {
        self.edges += 1;
        for name in [from, to] {
            if !self.names.contains(name) {
                self.names.insert(name.to_owned());
            }
        }
    }
}

/// The parse-time caps: a flow past them says out loud what it will not draw.
/// The edges the block did not keep count too.
pub(crate) fn finish(block: &mut Block, spill: &Spill) {
    let kept: HashSet<&str> = block
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .chain(
            block
                .edges
                .iter()
                .flat_map(|e| [e.from.as_str(), e.to.as_str()]),
        )
        .collect();
    let unkept = spill
        .names
        .iter()
        .filter(|name| !kept.contains(name.as_str()))
        .count();
    let named = kept.len() + unkept;
    block.unkept_nodes = unkept;
    if named > MAX_FLOW_NODES {
        block.warnings.push(format!(
            "{named} nodes is past the {MAX_FLOW_NODES} a flow draws; the rest are not shown"
        ));
    }
    let edges = block.edges.len() + spill.edges;
    if edges > MAX_FLOW_EDGES {
        block.warnings.push(format!(
            "{edges} edges is past the {MAX_FLOW_EDGES} a flow draws; the rest are not shown"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_split_hops_and_undirected_needs_spaces() {
        let (hops, und) = split_arrows("a -> b --> c => d → e -- f");
        assert_eq!(hops, ["a", "b", "c", "d", "e", "f"]);
        assert_eq!(und, [false, false, false, false, true]);
        assert_eq!(split_arrows("dead-letter").0, ["dead-letter"]);
        assert_eq!(split_arrows("multi--word").0, ["multi--word"]);
        assert_eq!(split_arrows("a — b").0, ["a", "b"]);
        assert_eq!(split_arrows("a --> b").1, [false]);
    }
}
