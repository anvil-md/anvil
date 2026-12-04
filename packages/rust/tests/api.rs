//! The public surface's promises no corpus case pins: what a block id's
//! equality means, how a doc is walked, and the auto traits of what the
//! crate returns as `impl Trait` (RS-TEST-4, RS-PUB-6).

use std::collections::HashSet;
use std::panic::{RefUnwindSafe, UnwindSafe};

use anvil_md::{Answer, Block, BlockId, Doc, Fence, StampOptions, parse, read_turn};

fn id(source: &str) -> BlockId {
    let doc = parse(source, Fence::Complete);
    doc.blocks[0].id.clone().expect("the block has an id")
}

/// The text is all a stamp's `block=` carries, so an authored id that spells
/// a derived one names the same block.
#[test]
fn an_authored_id_equals_the_derived_id_it_spells() {
    let derived = id("@choice\n- a | A");
    assert!(derived.is_derived());
    let authored = id(&format!("@choice id={derived}\n- b | B"));
    assert!(!authored.is_derived());
    assert_eq!(authored, derived);
    assert!(HashSet::from([derived]).contains(&authored));
}

#[test]
fn a_walk_visits_each_container_before_what_it_holds() {
    let doc = parse(
        "@choice id=a\n- x\n@grid\n@choice id=b\n- x\n@stack\n@choice id=c\n- x\n@end\n@end\n@choice id=d\n- x",
        Fence::Complete,
    );
    let order: Vec<&str> = doc
        .walk()
        .map(|b| b.id.as_ref().map_or(b.kind.as_str(), BlockId::as_str))
        .collect();
    assert_eq!(order, ["a", "grid", "b", "stack", "c", "d"]);
    assert_eq!(doc.block("c").map(|b| b.kind.as_str()), Some("choice"));
}

/// `cargo semver-checks` sees a named type's auto traits, never an
/// `impl Trait`'s: this compiles only while every one holds.
fn auto_traits<T: Send + Sync + UnwindSafe + RefUnwindSafe>(_: &T) {}

#[test]
fn what_the_crate_returns_as_impl_trait_is_send_sync_and_unwind_safe() {
    let doc: Doc = parse("@choice id=a k=v\n- x", Fence::Complete);
    let block: &Block = &doc.blocks[0];
    auto_traits(&block.attrs.iter());
    auto_traits(&doc.walk());
    let options = StampOptions::new().offered("x.y", Vec::new());
    let stamp = block.stamp(&Answer::Pick(vec!["x".to_owned()]), &StampOptions::new());
    let xml = stamp.map(|s| s.to_xml()).unwrap_or_default();
    let turn = read_turn(&xml);
    auto_traits(&turn.stamps()[0].attrs());
    auto_traits(&options);
    let child = read_turn("<stamp block=\"a\" kind=\"scale\">\n  <dial name=\"d\"/>\n</stamp>");
    auto_traits(&child.stamps()[0].children()[0].attrs());
}
