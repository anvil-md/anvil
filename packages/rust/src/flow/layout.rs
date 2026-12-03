//! The layered layout a flow resolves to (§4.17.3).

use std::collections::HashMap;

use super::MAX_FLOW_EDGES;
use crate::model::Block;
use crate::row::{Edge, Node};

/// How big a graph a flow draws before it stops being a sentence.
pub(super) const MAX_FLOW_NODES: usize = 40;

/// A flow resolved for drawing (§4.17.3).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FlowLayout {
    /// Every node, declared or implied, in first-named order, after the cap.
    pub nodes: Vec<Node>,
    /// The ranks, left to right: indexes into `nodes`, in draw order.
    pub ranks: Vec<Vec<usize>>,
    /// The edges between kept nodes, after the cap, in source order.
    pub edges: Vec<FlowEdge>,
    /// How many nodes the cap left out. Never silent: a renderer prints it.
    pub dropped: usize,
}

/// An edge with what the layout adds: the ranks it spans, and whether it goes
/// backwards.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FlowEdge {
    /// The edge as written.
    pub edge: Edge,
    /// The rank of the node it leaves.
    pub from_rank: usize,
    /// The rank of the node it reaches.
    pub to_rank: usize,
    /// True when it closes a cycle and was left out of the ranking: drawn as a
    /// return, never dropped.
    pub back: bool,
}

impl Block {
    /// The flow's layout: implied nodes resolved, cycles broken, nodes ranked.
    ///
    /// Longest-path layering, so a step waiting on two things is drawn after
    /// both; then one barycenter pass orders each rank, ties broken by source
    /// order so the output is deterministic. A cycle terminates: its closing
    /// edges are marked `back` and drawn, not ranked.
    #[must_use]
    pub fn flow(&self) -> FlowLayout {
        let (nodes, dropped) = resolve_nodes(self);
        let index: HashMap<&str, usize> = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();
        let edges: Vec<(&Edge, usize, usize)> = self
            .edges
            .iter()
            .filter_map(|e| Some((e, *index.get(e.from.as_str())?, *index.get(e.to.as_str())?)))
            .take(MAX_FLOW_EDGES)
            .collect();
        let links: Vec<(usize, usize)> = edges.iter().map(|&(_, a, b)| (a, b)).collect();
        let back = back_edges(nodes.len(), &links);
        let forward: Vec<(usize, usize)> = links
            .iter()
            .zip(&back)
            .filter(|(_, back)| !**back)
            .map(|(&link, _)| link)
            .collect();
        let rank = longest_path(nodes.len(), &forward);
        let ranks = order_ranks(&rank, &forward);
        let edges = edges
            .iter()
            .zip(back)
            .map(|(&(edge, from, to), back)| FlowEdge {
                edge: edge.clone(),
                from_rank: rank[from],
                to_rank: rank[to],
                back,
            })
            .collect();
        FlowLayout {
            nodes,
            ranks,
            edges,
            dropped,
        }
    }
}

/// Everything declared, plus everything an edge names. A second declaration
/// of an id replaces the first in its place; an implied node takes its id as
/// its label and `todo` as its state.
fn resolve_nodes(block: &Block) -> (Vec<Node>, usize) {
    let mut nodes: Vec<Node> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for n in &block.nodes {
        match index.get(n.id.as_str()) {
            Some(&i) => nodes[i] = n.clone(),
            None => {
                index.insert(&n.id, nodes.len());
                nodes.push(n.clone());
            }
        }
    }
    for e in &block.edges {
        for id in [&e.from, &e.to] {
            if !index.contains_key(id.as_str()) {
                index.insert(id, nodes.len());
                nodes.push(Node::implied(id));
            }
        }
    }
    let dropped = nodes.len().saturating_sub(MAX_FLOW_NODES);
    nodes.truncate(MAX_FLOW_NODES);
    (nodes, dropped)
}

/// Which edges close a cycle, by iterative DFS coloring: an edge to a node
/// still on the stack is a back edge. Iterative, because a parser that must
/// never fail must never blow a stack either.
fn back_edges(count: usize, links: &[(usize, usize)]) -> Vec<bool> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (i, &(from, _)) in links.iter().enumerate() {
        out[from].push(i);
    }
    let mut back = vec![false; links.len()];
    // 0 unvisited, 1 on the stack, 2 finished.
    let mut color = vec![0_u8; count];
    for start in 0..count {
        if color[start] != 0 {
            continue;
        }
        color[start] = 1;
        let mut stack = vec![(start, 0)];
        while let Some((node, next)) = stack.last_mut() {
            let Some(&edge) = out[*node].get(*next) else {
                color[*node] = 2;
                stack.pop();
                continue;
            };
            *next += 1;
            let to = links[edge].1;
            match color[to] {
                1 => back[edge] = true,
                2 => {}
                _ => {
                    color[to] = 1;
                    stack.push((to, 0));
                }
            }
        }
    }
    back
}

/// Each node one rank after its LAST dependency. Relaxed until stable; the
/// back edges are already out, so it is bounded by the node count.
fn longest_path(count: usize, forward: &[(usize, usize)]) -> Vec<usize> {
    let mut rank = vec![0; count];
    for _ in 0..count {
        let mut moved = false;
        for &(from, to) in forward {
            let want = rank[from] + 1;
            if want > rank[to] {
                rank[to] = want;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    rank
}

/// Groups nodes by rank, then orders each rank after the first by the mean
/// position of its parents in the rank before, source order on ties.
fn order_ranks(rank: &[usize], forward: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let depth = rank.iter().copied().max().unwrap_or(0);
    let mut ranks: Vec<Vec<usize>> = vec![Vec::new(); depth + 1];
    for (node, &r) in rank.iter().enumerate() {
        ranks[r].push(node);
    }
    let mut row_of = vec![0; rank.len()];
    for row in &ranks {
        for (i, &node) in row.iter().enumerate() {
            row_of[node] = i;
        }
    }
    let mut bary = vec![0.0; rank.len()];
    for row in ranks.iter_mut().skip(1) {
        for &node in row.iter() {
            let parents: Vec<usize> = forward
                .iter()
                .filter(|l| l.1 == node)
                .map(|l| row_of[l.0])
                .collect();
            // Every node past the first rank got there by a forward edge, so it
            // has a parent and the mean is finite: sorting by it, then by source
            // order, is the reference's comparator and a total order.
            let sum = parents.iter().fold(0.0, |sum, &p| sum + p as f64);
            bary[node] = if parents.is_empty() {
                f64::INFINITY
            } else {
                sum / parents.len() as f64
            };
        }
        row.sort_by(|&a, &b| bary[a].total_cmp(&bary[b]).then(a.cmp(&b)));
        for (i, &node) in row.iter().enumerate() {
            row_of[node] = i;
        }
    }
    ranks
}
