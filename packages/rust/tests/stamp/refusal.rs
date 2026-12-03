//! An answer the block could not have produced is refused.

use anvil_md::{Fence, Kind, Reason, Refusal, RefusalCode, StampOptions, parse};

use crate::{COMPANY, KIND, MOOD, SLOT, TONE, block, input, live, none, pick, refused, s, scale};

#[test]
fn a_value_nobody_was_offered() {
    assert_eq!(
        refused(KIND, &pick(&["admin"]), &none()),
        Refusal::NotOffered {
            value: "admin".to_owned()
        }
    );
}

#[test]
fn a_written_row_when_the_live_rows_were_what_the_human_saw() {
    let rows = live(&[&[("value", s("1000")), ("label", s("10:00"))]]);
    let refusal = refused(
        SLOT,
        &pick(&["morning"]),
        &StampOptions::new().offered("calendar.free", rows),
    );
    assert_eq!(
        refusal,
        Refusal::NotOffered {
            value: "morning".to_owned()
        }
    );
}

#[test]
fn two_picks_on_select_one_and_more_than_max_on_select_many() {
    assert_eq!(
        refused(KIND, &pick(&["site", "product"]), &none()),
        Refusal::NotOne
    );
    assert_eq!(
        refused(MOOD, &pick(&["ed", "sw", "br"]), &none()),
        Refusal::TooMany { max: 2 }
    );
}

#[test]
fn a_max_below_zero_refuses_even_an_empty_pick() {
    let fence = "@choice id=m select=many min=0 max=-1\n- a | A";
    assert_eq!(
        refused(fence, &pick(&[]), &none()),
        Refusal::TooMany { max: -1 }
    );
}

#[test]
fn a_bound_past_the_integers_saturates_and_still_refuses() {
    let fence = "@choice id=m select=many min=99999999999999999999\n- a | A";
    assert_eq!(
        refused(fence, &pick(&["a"]), &none()),
        Refusal::TooFew { min: i64::MAX }
    );
}

#[test]
fn a_renderer_reads_the_bounds_and_the_track_the_stamp_reads() {
    let rows = block("@choice id=m select=many min=2 max=3\n- a\n- b\n- c\n- d");
    assert!(rows.is_multi());
    assert_eq!(rows.pick_bounds(), (2, Some(3)));
    assert_eq!(
        rows.stamp(&pick(&["a"]), &none()),
        Err(Refusal::TooFew { min: 2 })
    );
    assert_eq!(
        block("@choice id=m select=many\n- a").pick_bounds(),
        (1, None)
    );
    assert!(!block("@choice id=m select=Many\n- a\n- b").is_multi());
}

#[test]
fn a_bound_or_a_track_is_a_whole_number_or_it_is_not_written() {
    // `2abc` and `2.5` are not whole numbers (§11): parseInt read them as 2.
    let rows = block("@choice id=m select=many min=2abc max=2.5\n- a\n- b\n- c");
    assert_eq!(rows.pick_bounds(), (1, None));
    assert!(rows.stamp(&pick(&["a"]), &none()).is_ok());
    assert_eq!(block("@scale id=s steps=7abc\n% a | L | R").steps(), 5);
    // A whole number out of range is clamped to the nearer end.
    assert_eq!(block("@scale id=s steps=12\n% a | L | R").steps(), 11);
    assert_eq!(block("@scale id=s steps=-4\n% a | L | R").steps(), 2);
}

#[test]
fn a_field_that_fails_its_own_check_or_one_the_block_never_asked_for() {
    let legal = refused(COMPANY, &input(&[("legal", "")]), &none());
    assert!(
        matches!(&legal, Refusal::Field { name, source } if name == "legal" && source.reason == Reason::Required)
    );
    // The failed check is the source, not repeated in the refusal's own words.
    assert!(std::error::Error::source(&legal).is_some());

    let site = refused(
        COMPANY,
        &input(&[("legal", "Acme"), ("site", "not a url")]),
        &none(),
    );
    assert!(
        matches!(&site, Refusal::Field { name, source } if name == "site" && source.reason == Reason::Format)
    );

    assert_eq!(
        refused(
            COMPANY,
            &input(&[("legal", "Acme"), ("admin", "yes")]),
            &none(),
        ),
        Refusal::NotAField {
            name: "admin".to_owned()
        }
    );
}

#[test]
fn a_notch_off_the_track_or_a_dial_that_is_not_there() {
    let notch = |notch| Refusal::Notch {
        name: "formal".to_owned(),
        notch,
        steps: 5,
    };
    assert_eq!(refused(TONE, &scale(&[("formal", 6)]), &none()), notch(6));
    // The reference also refuses 2.5; an `i64` notch cannot be fractional.
    assert_eq!(refused(TONE, &scale(&[("formal", 0)]), &none()), notch(0));
    assert_eq!(
        refused(TONE, &scale(&[("volume", 2)]), &none()),
        Refusal::NotADial {
            name: "volume".to_owned()
        }
    );
}

#[test]
fn an_answer_of_the_wrong_shape_for_the_block() {
    assert_eq!(
        refused(KIND, &scale(&[]), &none()),
        Refusal::NoDials { kind: Kind::Choice }
    );
    assert_eq!(
        refused(TONE, &pick(&["x"]), &none()),
        Refusal::NoRows { kind: Kind::Scale }
    );
    assert_eq!(
        refused(TONE, &input(&[]), &none()),
        Refusal::NoFields { kind: Kind::Scale }
    );
}

#[test]
fn a_block_with_no_id_cannot_stamp() {
    let grid = block("@grid\n@choice id=a\n- x | X\n@end");
    assert_eq!(grid.stamp(&pick(&["x"]), &none()), Err(Refusal::NoId));
    assert!(grid.children[0].stamp(&pick(&["x"]), &none()).is_ok());
}

#[test]
fn rows_offered_by_a_function_the_block_never_named() {
    let rows = || live(&[&[("value", s("1000")), ("label", s("10:00"))]]);
    let by = |function: &str| StampOptions::new().offered(function, rows());
    let not_queried = |function: &str| Refusal::NotQueried {
        function: function.to_owned(),
    };
    assert_eq!(
        refused(SLOT, &pick(&["1000"]), &by("weather.now")),
        not_queried("weather.now")
    );
    // No query= at all, or one that is not live: nothing could have offered rows.
    assert_eq!(
        refused(KIND, &pick(&["1000"]), &by("calendar.free")),
        not_queried("calendar.free")
    );
    let bad = "@choice id=b query=\"Not A Function\"\n- a | A";
    assert_eq!(
        refused(bad, &pick(&["1000"]), &by("Not")),
        not_queried("Not")
    );
}

#[test]
fn a_block_still_streaming_refuses_every_answer() {
    let streaming = parse(KIND, Fence::Partial);
    assert_eq!(
        streaming.blocks[0].stamp(&pick(&["site"]), &none()),
        Err(Refusal::Streaming)
    );
    let nested = parse("@grid\n@choice id=a\n- x | X\n@end", Fence::Partial);
    let inner = nested.block("a").map(|b| b.stamp(&pick(&["x"]), &none()));
    assert_eq!(inner, Some(Err(Refusal::Streaming)));
    // The same text, once the fence closed, stamps.
    assert!(block(KIND).stamp(&pick(&["site"]), &none()).is_ok());
}

#[test]
fn every_refusal_carries_its_section_6_5_code() {
    let code =
        |fence: &str, answer, options: &StampOptions| refused(fence, &answer, options).code();
    let streaming = parse(KIND, Fence::Partial).blocks.remove(0);
    let grid = block("@grid\n@choice id=a\n- x | X\n@end");
    let offered = StampOptions::new().offered("weather.now", Vec::new());
    let cases = [
        (
            streaming
                .stamp(&pick(&["site"]), &none())
                .unwrap_err()
                .code(),
            "streaming",
        ),
        (
            grid.stamp(&pick(&["x"]), &none()).unwrap_err().code(),
            "noId",
        ),
        (code(TONE, pick(&["x"]), &none()), "wrongKind"),
        (code(KIND, scale(&[]), &none()), "wrongKind"),
        (code(TONE, input(&[]), &none()), "wrongKind"),
        (code(SLOT, pick(&["1000"]), &offered), "notQueried"),
        (code(KIND, pick(&["site", "site"]), &none()), "pickedTwice"),
        (code(KIND, pick(&["admin"]), &none()), "notOffered"),
        (
            code(KIND, pick(&["site", "product"]), &none()),
            "wrongCount",
        ),
        (code(MOOD, pick(&["ed", "sw", "br"]), &none()), "outOfRange"),
        (
            code(
                "@choice id=m select=many min=2\n- a\n- b",
                pick(&["a"]),
                &none(),
            ),
            "outOfRange",
        ),
        (
            code(COMPANY, input(&[("admin", "yes")]), &none()),
            "notAField",
        ),
        (
            code(COMPANY, input(&[("legal", "")]), &none()),
            "failsCheck",
        ),
        (code(TONE, scale(&[("volume", 2)]), &none()), "notADial"),
        (code(TONE, scale(&[("formal", 6)]), &none()), "notANotch"),
    ];
    for (got, want) in cases {
        assert_eq!(got.as_str(), want);
    }
    assert_eq!(RefusalCode::WrongCount.as_str(), "wrongCount");
}

#[test]
fn a_row_whose_value_holds_a_comma_is_drawn_and_never_picked() {
    let fence = "@choice id=c select=many\n- a,b | A and B\n- c | C";
    let doc = parse(fence, Fence::Complete);
    let rows = &doc.blocks[0];
    assert_eq!(rows.options.len(), 2);
    assert_eq!(rows.warnings.len(), 1);
    // values="a,b,c" could not say whether two rows were picked or three.
    let refusal = refused(fence, &pick(&["a,b", "c"]), &none());
    assert_eq!(
        refusal,
        Refusal::Comma {
            value: "a,b".to_owned()
        }
    );
    assert_eq!(refusal.code(), RefusalCode::NotOffered);
    assert!(rows.stamp(&pick(&["c"]), &none()).is_ok());
    // A single select refuses it too: one rule for every pick.
    let one = "@choice id=c\n- a,b | A and B\n- c | C";
    assert_eq!(
        refused(one, &pick(&["a,b"]), &none()).code(),
        RefusalCode::NotOffered
    );
    // And so does a live row: the same warning where it is read.
    let read = live(&[&[("value", s("x,y"))], &[("value", s("z"))]]);
    assert_eq!(read.len(), 2);
    let options = StampOptions::new().offered("calendar.free", read);
    assert_eq!(
        refused(SLOT, &pick(&["x,y"]), &options).code(),
        RefusalCode::NotOffered
    );
}
