//! The totality contract, ported from the reference's parse.test.ts: no input
//! makes `parse` panic, every prefix included, because a fence arrives token
//! by token and every prefix is a real input a renderer will see.

mod fixtures;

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

/// `- 0->1->…->9999 | <40 KB label>`: one row, ten thousand segments, each
/// owning the row's label.
fn long_chain_under_a_long_label() -> String {
    let hops: Vec<String> = (0..10_000).map(|i| i.to_string()).collect();
    format!("@flow id=f\n- {} | {}", hops.join("->"), "L".repeat(40_000))
}

/// `default=` naming 30,000 entries none of 30,000 rows holds.
fn defaults_over_rows() -> String {
    let names: Vec<String> = (0..30_000).map(|i| format!("x{i}")).collect();
    let rows: Vec<String> = (0..30_000).map(|i| format!("- v{i}")).collect();
    format!(
        "@choice id=d select=many default={}\n{}",
        names.join(","),
        rows.join("\n")
    )
}

/// Inputs too big to walk prefix by prefix. Size is its own failure mode:
/// these break a limit, not a line. Each of the last four was once
/// quadratic in its length: a chain copying its label into every segment,
/// a `query=` argument with no `=`, a run of spaces in a task's meta cell,
/// and `default=` matched name by name against every row.
#[test]
fn a_fence_far_bigger_than_anyone_should_write_still_parses() {
    let chain: Vec<String> = (0..4000).map(|i| format!("- n{i} -> n{}", i + 1)).collect();
    for source in [
        format!("@chart max=1\n{}", "- x | 1\n".repeat(200_000)),
        format!("@chart render=line\n{}", "- 1\n".repeat(200_000)),
        format!("@flow\n{}", "- a -> b\n".repeat(20_000)),
        format!("@flow\n{}", chain.join("\n")),
        long_chain_under_a_long_label(),
        format!(
            "@choice id=q query=\"a.b {}\"\n- x | X",
            "a".repeat(400_000)
        ),
        format!("@card id=c\n- [ ] a | A | x{}y", " ".repeat(400_000)),
        defaults_over_rows(),
    ] {
        let _ = parse(&source, Fence::Complete);
    }
}

#[test]
fn a_chain_keeps_a_bounded_number_of_edges_and_still_counts_every_one() {
    let source = long_chain_under_a_long_label();
    let doc = parse(&source, Fence::Complete);
    let flow = &doc.blocks[0];
    assert!(flow.edges.len() <= 1600, "{} edges kept", flow.edges.len());
    // Linear: forty segments a row whatever the label, then 1 MiB of copies.
    let copied: usize = flow.edges.iter().map(|e| e.label.len()).sum();
    assert!(
        copied <= 40 * source.len() + (1 << 20),
        "{copied} label bytes for a {} byte source",
        source.len()
    );
    let warnings = flow.warnings.join(",");
    assert!(warnings.contains("10000 nodes"), "{warnings}");
    assert!(warnings.contains("9999 edges"), "{warnings}");
    assert_eq!(flow.flow().edges.len(), 39);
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
    let doc = parse(&source, Fence::Complete);
    assert!(doc.blocks[0].children[0].warnings.len() <= 1);
}
