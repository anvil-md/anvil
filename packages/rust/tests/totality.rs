//! The totality contract, ported from the reference's parse.test.ts: no input
//! makes `parse` panic, every prefix included, because a fence arrives token
//! by token and every prefix is a real input a renderer will see.

mod fixtures;

use std::time::{Duration, Instant};

use anvil_md::{Fence, parse};

/// Every prefix, cut on a character boundary.
fn prefixes(source: &str) -> impl Iterator<Item = &str> {
    source
        .char_indices()
        .map(|(i, _)| &source[..i])
        .chain([source])
}

#[test]
fn no_prefix_of_any_fixture_panics() {
    let hostile = fixtures::hostile();
    let sources = fixtures::FIXTURES
        .into_iter()
        .chain(fixtures::BEHAVIOR)
        .chain(hostile.iter().map(String::as_str));
    for source in sources {
        for prefix in prefixes(source) {
            let _ = parse(prefix, Fence::Partial);
        }
        let _ = parse(source, Fence::Complete);
    }
}

/// Inputs too big to walk prefix by prefix. Size is its own failure mode:
/// these break a limit, not a line.
#[test]
fn a_fence_far_bigger_than_anyone_should_write_still_parses() {
    let chain: Vec<String> = (0..4000).map(|i| format!("- n{i} -> n{}", i + 1)).collect();
    for source in [
        format!("@chart max=1\n{}", "- x | 1\n".repeat(200_000)),
        format!("@chart render=line\n{}", "- 1\n".repeat(200_000)),
        format!("@flow\n{}", "- a -> b\n".repeat(20_000)),
        format!("@flow\n{}", chain.join("\n")),
    ] {
        let _ = parse(&source, Fence::Complete);
    }
}

#[test]
fn a_huge_chart_is_folded_not_spread() {
    let doc = parse(
        &format!("@chart id=c max=1\n{}", "- x | 5\n".repeat(200_000)),
        Fence::Complete,
    );
    let chart = &doc.blocks[0];
    assert_eq!(chart.data.len(), 200_000);
    assert_eq!(chart.domain().top, 5.0);
    assert!(
        chart
            .warnings
            .join(",")
            .contains("below the largest value (5)")
    );
}

#[test]
fn a_flow_with_twenty_thousand_edges_is_bounded_before_it_is_ranked() {
    let doc = parse(
        &format!("@flow id=f\n{}", "- a -> b\n".repeat(20_000)),
        Fence::Complete,
    );
    let flow = &doc.blocks[0];
    assert!(
        flow.warnings
            .join(",")
            .contains("20000 edges is past the 120")
    );
    let layout = flow.flow();
    assert_eq!(layout.edges.len(), 120);
    assert_eq!(layout.nodes.len(), 2);
}

#[test]
fn deep_nesting_is_bounded_work_not_quadratic() {
    // 60k containers once took the reference 5.7 s and hung 60k warnings off
    // one block. Flattened levels are a count, so this is linear.
    let source = format!("{}@card id=a\n? A", "@grid\n".repeat(10_000));
    let started = Instant::now();
    let doc = parse(&source, Fence::Complete);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "took {:?}",
        started.elapsed()
    );
    assert!(doc.blocks[0].children[0].warnings.len() <= 1);
}
