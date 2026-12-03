//! An answer the block could not have produced is refused.

use anvil_md::{Kind, Reason, Refusal, StampOptions};

use crate::{COMPANY, KIND, MOOD, SLOT, TONE, block, input, live, none, pick, refused, s, scale};

#[test]
fn a_value_nobody_was_offered() {
    let refusal = refused(KIND, &pick(&["admin"]), &none());
    assert_eq!(
        refusal,
        Refusal::NotOffered {
            value: "admin".to_owned()
        }
    );
    assert!(refusal.to_string().contains("not one of the rows offered"));
}

#[test]
fn a_written_row_when_the_live_rows_were_what_the_human_saw() {
    let rows = live(&[&[("value", s("1000")), ("label", s("10:00"))]]);
    let refusal = refused(
        SLOT,
        &pick(&["morning"]),
        &StampOptions::new().offered("calendar.free", rows),
    );
    assert!(refusal.to_string().contains("not one of the rows offered"));
}

#[test]
fn two_picks_on_select_one_and_more_than_max_on_select_many() {
    let one = refused(KIND, &pick(&["site", "product"]), &none());
    assert!(one.to_string().contains("exactly one"));
    let many = refused(MOOD, &pick(&["ed", "sw", "br"]), &none());
    assert_eq!(many, Refusal::TooMany { max: 2.0 });
    assert!(many.to_string().contains("at most 2"));
}

#[test]
fn a_field_that_fails_its_own_check_or_one_the_block_never_asked_for() {
    let legal = refused(COMPANY, &input(&[("legal", "")]), &none());
    assert!(
        matches!(&legal, Refusal::Field { name, source } if name == "legal" && source.reason == Reason::Required)
    );
    assert!(legal.to_string().contains("legal"));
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

    let stray = refused(
        COMPANY,
        &input(&[("legal", "Acme"), ("admin", "yes")]),
        &none(),
    );
    assert!(stray.to_string().contains("\"admin\""));
}

#[test]
fn a_notch_off_the_track_or_a_dial_that_is_not_there() {
    assert!(
        refused(TONE, &scale(&[("formal", 6)]), &none())
            .to_string()
            .contains("from 1 to 5")
    );
    // The reference also refuses 2.5; an `i64` notch cannot be fractional.
    assert!(
        refused(TONE, &scale(&[("formal", 0)]), &none())
            .to_string()
            .contains("from 1 to 5")
    );
    assert!(
        refused(TONE, &scale(&[("volume", 2)]), &none())
            .to_string()
            .contains("\"volume\"")
    );
}

#[test]
fn an_answer_of_the_wrong_shape_for_the_block() {
    assert_eq!(
        refused(KIND, &scale(&[]), &none()),
        Refusal::NoDials { kind: Kind::Choice }
    );
    assert!(
        refused(KIND, &scale(&[]), &none())
            .to_string()
            .contains("no dials")
    );
    assert!(
        refused(TONE, &pick(&["x"]), &none())
            .to_string()
            .contains("no rows to pick")
    );
}

#[test]
fn a_block_with_no_id_cannot_stamp() {
    let grid = block("@grid\n@choice id=a\n- x | X\n@end");
    assert_eq!(grid.stamp(&pick(&["x"]), &none()), Err(Refusal::NoId));
    assert!(grid.children[0].stamp(&pick(&["x"]), &none()).is_ok());
}
