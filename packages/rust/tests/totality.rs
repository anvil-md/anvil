//! The totality contract, ported from the reference's parse.test.ts: no input
//! makes `parse` panic, every prefix included, because a fence arrives token
//! by token and every prefix is a real input a renderer will see.

mod fixtures;

use anvil_md::{Answer, Fence, StampOptions, parse};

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

/// One line per name.
fn lines(names: &[String], line: impl Fn(&str) -> String) -> String {
    names.iter().map(|n| line(n)).collect::<Vec<_>>().join("\n")
}

fn stamps(source: &str, answer: &Answer) -> bool {
    let doc = parse(source, Fence::Complete);
    doc.blocks[0].stamp(answer, &StampOptions::new()).is_ok()
}

/// An answer as big as its block, each kind once. Each was once checked
/// name by name against every row, field or dial: 40,000 rows took 1.5 s.
#[test]
fn a_huge_answer_stamps_in_one_pass() {
    const N: usize = 40_000;
    let names = |prefix: &str| -> Vec<String> { (0..N).map(|i| format!("{prefix}{i}")).collect() };
    let (rows, fields, dials) = (names("v"), names("f"), names("d"));
    let choice = format!(
        "@choice id=s select=many max={N} default={}\n{}",
        rows.join(","),
        lines(&rows, |v| format!("- {v}"))
    );
    assert!(stamps(&choice, &Answer::Pick(rows)));
    let input = format!(
        "@input id=i default={}\n{}",
        fields.join(","),
        lines(&fields, |f| format!("_ {f} | bool"))
    );
    let on = fields.iter().map(|f| (f.clone(), "true".to_owned()));
    assert!(stamps(&input, &Answer::Input(on.collect())));
    let scale = format!(
        "@scale id=s\n{}",
        lines(&dials, |d| format!("% {d} | L | R"))
    );
    let notches = dials.iter().map(|d| (d.clone(), 2));
    assert!(stamps(&scale, &Answer::Scale(notches.collect())));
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

/// `dropped` is what a renderer prints for the nodes it leaves out, so a node
/// only an unkept edge names is dropped too, not forgotten.
#[test]
fn a_flow_counts_every_node_it_drops_whether_its_edge_was_kept_or_not() {
    let dropped = |source: &str| parse(source, Fence::Complete).blocks[0].flow().dropped;
    let disjoint: Vec<String> = (0..2000).map(|i| format!("- a{i} -> b{i}")).collect();
    assert_eq!(
        dropped(&format!("@flow id=f\n{}", disjoint.join("\n"))),
        4000 - 40
    );
    let hops: Vec<String> = (0..=10_000).map(|i| i.to_string()).collect();
    let chain = format!("@flow id=f\n- {} | {}", hops.join("->"), "L".repeat(40_000));
    assert_eq!(dropped(&chain), 10_001 - 40);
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
