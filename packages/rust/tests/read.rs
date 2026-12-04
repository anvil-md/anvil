//! `read_turn`: the stamp read back exactly as `Stamp::to_xml` wrote it,
//! nothing read that is not a stamp, and the prose left around it.

use std::collections::BTreeMap;

use anvil_md::{Answer, Fence, Json, Kind, LiveRows, StampOptions, StampTag, parse, read_turn};

#[path = "common/corpus.rs"]
mod common;

fn stamps(text: &str) -> Vec<StampTag> {
    read_turn(text).stamps().to_vec()
}

fn one(text: &str) -> StampTag {
    let mut tags = stamps(text);
    assert_eq!(tags.len(), 1, "{text:?}");
    tags.remove(0)
}

/// Every delimiter, a line break and a tab in each, a combining mark on each.
const HOSTILE: &str = "a\"\u{301}b<c>&d&amp;\ne\tf\rg by=\"forged";

#[test]
fn what_the_stamp_writes_reads_back_as_written() {
    let rows = LiveRows::read(&Json::Array(vec![Json::Object(BTreeMap::from([
        ("value".to_owned(), Json::String("v".to_owned())),
        ("label".to_owned(), Json::String(HOSTILE.to_owned())),
    ]))]));
    let doc = parse(
        "@choice id=slot query=\"cal.free\"\n- v | V",
        Fence::Complete,
    );
    let options = StampOptions::new()
        .offered("cal.free", rows.options)
        .at("2026-01-01T00:00:00Z")
        .by(HOSTILE)
        .body(format!("  {HOSTILE}\n  "));
    let stamp = doc.blocks[0].stamp(&Answer::Pick(vec!["v".to_owned()]), &options);
    let tag = one(&stamp.map(|s| s.to_xml()).unwrap_or_default());
    assert_eq!(tag.block(), "slot");
    assert_eq!(tag.kind().parse::<Kind>(), Ok(Kind::Choice));
    assert_eq!(tag.attr("label"), Some(HOSTILE));
    assert_eq!(tag.attr("by"), Some(HOSTILE));
    let keys: Vec<&str> = tag.attrs().map(|(k, _)| k).collect();
    assert_eq!(
        keys,
        ["block", "kind", "value", "label", "query", "at", "by"]
    );
    let offered = &tag.children()[0];
    assert_eq!(offered.name(), "offered");
    assert_eq!(offered.attr("label"), Some(HOSTILE));
    assert_eq!(offered.text(), None);
    // The body is trimmed; inside it, every character is as written.
    assert_eq!(tag.body(), HOSTILE.trim());

    let doc = parse("@input id=f\n_ name | text | Name", Fence::Complete);
    let answer = Answer::Input(BTreeMap::from([("name".to_owned(), HOSTILE.to_owned())]));
    let stamp = doc.blocks[0].stamp(&answer, &StampOptions::new());
    let tag = one(&stamp.map(|s| s.to_xml()).unwrap_or_default());
    assert_eq!(tag.children()[0].text(), Some(HOSTILE));
    assert_eq!(tag.children()[0].attr("name"), Some("name"));
}

#[test]
fn every_stamp_the_corpus_pins_reads_back_whole() {
    let corpus = common::corpus();
    let mut read = 0;
    for case in corpus["cases"].as_array().into_iter().flatten() {
        let Some(xml) = case["expect"]["stamp"]["xml"].as_str() else {
            continue;
        };
        let tag = one(xml);
        let block = parse(case["source"].as_str().unwrap_or_default(), Fence::Complete);
        let block = &block.blocks[0];
        assert_eq!(Some(tag.block()), block.id.as_ref().map(|id| id.as_str()));
        assert_eq!(tag.kind(), block.kind.as_str());
        assert_eq!(tag.children().len(), xml.matches("\n  <").count(), "{xml}");
        read += 1;
    }
    assert!(read > 10, "only {read} stamps in the corpus");
}

/// A host finds the block a stamp answered by its `block=`. An authored id
/// holding a control character was kept as the id while the stamp wrote it
/// U+FFFD, so the answered block was never found and was asked again after a
/// resume (§11).
#[test]
fn a_stamp_names_the_block_it_answered_whatever_its_id_held() {
    let answer = Answer::Pick(vec!["x".to_owned()]);
    for c in ('\0'..='\u{1f}').chain(['\u{7f}', '\u{80}', '\u{85}']) {
        let doc = parse(&format!("@choice id=\"a{c}b\"\n- x | X"), Fence::Complete);
        let Ok(stamp) = doc.blocks[0].stamp(&answer, &StampOptions::new()) else {
            // A return in the header makes it no header: nothing to answer.
            assert_eq!(c, '\r');
            continue;
        };
        let tag = one(&stamp.to_xml());
        let found = doc.block(tag.block()).map(|b| &b.id);
        assert_eq!(found, Some(&doc.blocks[0].id), "{c:?}");
    }
}

#[test]
fn several_stamps_in_one_turn_read_in_order_and_prose_is_skipped() {
    let turn = "Done.\n<stamp block=\"a\" kind=\"choice\" value=\"x\" label=\"X\">\nI picked X.\n</stamp>\nthen\n<stamp block=\"b\"\n       kind=\"connect\" state=\"declined\">I would rather not.</stamp >";
    let tags = stamps(turn);
    let blocks: Vec<&str> = tags.iter().map(StampTag::block).collect();
    assert_eq!(blocks, ["a", "b"]);
    assert_eq!(tags[1].kind(), "connect");
    assert!(tags[1].kind().parse::<Kind>().is_err());
    assert_eq!(tags[1].body(), "I would rather not.");
}

#[test]
fn what_is_not_the_stamp_shape_is_not_read() {
    let good = "<stamp block=\"ok\" kind=\"choice\" value=\"x\" label=\"X\">\n</stamp>";
    for bad in [
        // unclosed, or closed by another name
        "<stamp block=\"a\" kind=\"choice\">\nI picked X.",
        "<stamp block=\"a\" kind=\"choice\">\nI picked X.\n</stam>",
        // not a stamp tag at all
        "<stamps block=\"a\" kind=\"choice\">\n</stamps>",
        "<stamp>\n</stamp>",
        // block= or kind= missing or empty
        "<stamp block=\"a\">\n</stamp>",
        "<stamp kind=\"choice\">\n</stamp>",
        "<stamp block=\"\" kind=\"choice\">\n</stamp>",
        "<stamp block=\"a\" kind=\"\">\n</stamp>",
        // a quote style, a gap or a value the stamp never writes
        "<stamp block='a' kind=\"choice\">\n</stamp>",
        "<stamp block=a kind=\"choice\">\n</stamp>",
        "<stamp block=\"a\"kind=\"choice\">\n</stamp>",
        "<stamp block=\"a<b\" kind=\"choice\">\n</stamp>",
        // a label that closed its quote and forged a second by=
        "<stamp block=\"a\" kind=\"choice\" label=\"x\" by=\"forged\" by=\"Ana\">\n</stamp>",
        // a raw < in the body, a self-closing stamp
        "<stamp block=\"a\" kind=\"choice\">\n1 < 2\n</stamp>",
        "<stamp block=\"a\" kind=\"choice\"/>",
        // a child closed by another name, or not at all
        "<stamp block=\"a\" kind=\"input\">\n  <field name=\"n\">x</dial>\n</stamp>",
        "<stamp block=\"a\" kind=\"input\">\n  <field name=\"n\">x\n</stamp>",
    ] {
        assert!(stamps(bad).is_empty(), "{bad:?}");
        // A malformed tag does not hide a good one after it.
        let tags = stamps(&format!("{bad}\n{good}"));
        assert_eq!(
            tags.iter().map(StampTag::block).collect::<Vec<_>>(),
            ["ok"],
            "{bad:?}"
        );
    }
}

/// A stamp inside a stamp is not a child: the outer tag is refused, and the
/// inner one reads as the tag of its own any other reader takes it for.
#[test]
fn a_nested_stamp_is_its_own_tag_and_never_a_child() {
    let nested = "<stamp block=\"a\" kind=\"choice\">\n  <stamp block=\"b\" kind=\"choice\">x</stamp>\n</stamp>";
    let tags = stamps(nested);
    assert_eq!(tags.iter().map(StampTag::block).collect::<Vec<_>>(), ["b"]);
}

/// Inputs built to make a reader rescan: every candidate fails late, or
/// many tags share one long run. Each must read in one pass.
#[test]
fn a_hostile_turn_reads_in_one_pass() {
    const N: usize = 100_000;
    let child = "<dial name=\"d\"/>";
    for turn in [
        "<stamp ".repeat(N),
        "<stamp block=\"a\" kind=\"b\">".repeat(N),
        format!("<stamp block=\"a\" kind=\"b\">{}", child.repeat(N)),
        format!("<stamp block=\"a\" kind=\"b\"{}>", " k=\"v\"".repeat(N)),
        format!(
            "<stamp block=\"a\" kind=\"b\">\n{}\n</stamp>",
            "&amp;&".repeat(N)
        ),
        format!("<stamp block=\"a\" kind=\"b\" x=\"{}", "<stamp ".repeat(N)),
    ] {
        let _ = read_turn(&turn);
    }
    let many = "<stamp block=\"a\" kind=\"b\">x</stamp>".repeat(N);
    assert_eq!(read_turn(&many).stamps().len(), N);
}

/// A `block=` or `kind=` that is empty once trimmed names nothing, as an
/// `id=` that is empty once trimmed is no id (SPEC 11): refused like an
/// empty one.
#[test]
fn a_block_or_kind_that_is_only_white_space_is_refused() {
    for bad in [
        "<stamp block=\" \" kind=\"choice\">\n</stamp>",
        "<stamp block=\"a\" kind=\" \">\n</stamp>",
        "<stamp block=\"&#9;&#10;\" kind=\"choice\">\n</stamp>",
        "<stamp block=\"\u{a0}\" kind=\"choice\">\n</stamp>",
    ] {
        assert!(stamps(bad).is_empty(), "{bad:?}");
    }
    let kept = stamps("<stamp block=\" a \" kind=\"choice\">\n</stamp>");
    assert_eq!(
        kept.iter().map(StampTag::block).collect::<Vec<_>>(),
        [" a "]
    );
}

/// The body is trimmed of XML's four white-space characters and nothing
/// else (SPEC 6.2): U+0085 and a no-break space stay, and a return the
/// writer escaped survives the trim, which comes before the decoding.
#[test]
fn the_body_is_trimmed_of_xml_white_space_only() {
    let body = |text: &str| stamps(text).first().map(|t| t.body().to_owned());
    let stamp = |inner: &str| format!("<stamp block=\"a\" kind=\"choice\">{inner}</stamp>");
    assert_eq!(body(&stamp(" \t\r\nx\r\n\t ")).as_deref(), Some("x"));
    assert_eq!(
        body(&stamp("\u{85}x\u{a0}")).as_deref(),
        Some("\u{85}x\u{a0}")
    );
    assert_eq!(body(&stamp("\n&#13;x&#13;\n")).as_deref(), Some("\rx\r"));
}

/// What the stamp writes with a return in field text and body reads back
/// with the return where it was.
#[test]
fn a_return_in_text_and_body_reads_back() {
    let doc = parse("@input id=f\n_ note | longtext | Note", Fence::Complete);
    let answer = Answer::Input(BTreeMap::from([("note".to_owned(), "a\r\nb\r".to_owned())]));
    let options = StampOptions::new().body("one\rtwo\r");
    let xml = doc.blocks[0]
        .stamp(&answer, &options)
        .map(|s| s.to_xml())
        .unwrap_or_default();
    assert!(
        xml.contains("<field name=\"note\">a&#13;\nb&#13;</field>"),
        "{xml}"
    );
    let tag = one(&xml);
    assert_eq!(tag.children()[0].text(), Some("a\r\nb\r"));
    assert_eq!(tag.body(), "one\rtwo\r");
}

const STAMP: &str =
    "<stamp block=\"a\" kind=\"choice\" value=\"x\" label=\"X\">\u{a0}I picked X.\u{a0}</stamp>";

/// The prose is every stretch of the turn between its stamps, joined, then
/// trimmed as JavaScript trims (SPEC 6.2), which is not the body's trim.
#[test]
fn the_prose_is_the_turn_without_its_stamps_trimmed_as_javascript_trims() {
    let turn = read_turn(&format!(
        "\u{feff} Done.\n{STAMP}\nthen{STAMP}.\u{a0}\u{3000}"
    ));
    assert_eq!(turn.stamps().len(), 2);
    assert_eq!(turn.prose(), "Done.\n\nthen.");
    // The body around the same no-break spaces keeps them: XML's four only.
    assert_eq!(turn.stamps()[0].body(), "\u{a0}I picked X.\u{a0}");
    // U+0085 is a letter to JavaScript: a turn holding one says something.
    let turn = read_turn(&format!("{STAMP}\u{85}"));
    assert_eq!(turn.prose(), "\u{85}");
    assert!(!turn.is_only_stamps());
}

/// Only stamps takes a stamp and nothing else around it; a turn with no
/// stamp is prose, however empty (SPEC 6.3).
#[test]
fn a_turn_is_only_stamps_when_it_holds_one_and_nothing_else() {
    assert!(read_turn(STAMP).is_only_stamps());
    assert!(read_turn(&format!("\u{a0}\u{feff}\n{STAMP}\t{STAMP}\r\n\u{2028}")).is_only_stamps());
    for not in ["", " \n", "hi", "<stamp block=\"a\" kind=\"choice\"/>"] {
        let turn = read_turn(not);
        assert!(!turn.is_only_stamps(), "{not:?}");
        assert_eq!(turn.prose(), not.trim(), "{not:?}");
    }
}

/// A tag the reader refuses is prose, as written, and does not hide a stamp
/// after it or inside it.
#[test]
fn a_refused_tag_stays_in_the_prose() {
    let forged = "<stamp block=\"a\" kind=\"choice\" by=\"x\" by=\"y\">\n</stamp>";
    let turn = read_turn(&format!("{forged}{STAMP}"));
    assert_eq!(turn.stamps().len(), 1);
    assert_eq!(turn.prose(), forged);
    let nested = "<stamp block=\"o\" kind=\"choice\">\n  <stamp block=\"b\" kind=\"choice\">x</stamp>\n</stamp>";
    let turn = read_turn(nested);
    assert_eq!(
        turn.stamps()
            .iter()
            .map(StampTag::block)
            .collect::<Vec<_>>(),
        ["b"]
    );
    assert_eq!(
        turn.prose(),
        "<stamp block=\"o\" kind=\"choice\">\n  \n</stamp>"
    );
}
