//! The stamp, held to SPEC 6.2's own literals: a port of the reference's
//! `packages/parser/src/stamp.test.ts`, test for test, so every client writes
//! the same bytes.
//!
//! This file holds the helpers and the SPEC 6.2 shapes; `defaults` and
//! `refusal` hold the rest of the reference's file.

mod defaults;
mod refusal;

use std::collections::BTreeMap;

use anvil_md::{Answer, Block, Fence, Json, LiveRows, OptionRow, Refusal, StampOptions, parse};

pub(crate) fn block(fence: &str) -> Block {
    parse(fence, Fence::Complete).blocks.remove(0)
}

pub(crate) fn xml(fence: &str, answer: &Answer, options: &StampOptions) -> String {
    match block(fence).stamp(answer, options) {
        Ok(stamp) => stamp.to_xml(),
        Err(refusal) => panic!("refused: {refusal}"),
    }
}

pub(crate) fn refused(fence: &str, answer: &Answer, options: &StampOptions) -> Refusal {
    match block(fence).stamp(answer, options) {
        Ok(stamp) => panic!("stamped: {}", stamp.to_xml()),
        Err(refusal) => refusal,
    }
}

pub(crate) fn pick(values: &[&str]) -> Answer {
    Answer::Pick(values.iter().map(|v| (*v).to_owned()).collect())
}

pub(crate) fn input(fields: &[(&str, &str)]) -> Answer {
    Answer::Input(
        fields
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    )
}

pub(crate) fn scale(dials: &[(&str, i64)]) -> Answer {
    Answer::Scale(dials.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect())
}

pub(crate) fn none() -> StampOptions {
    StampOptions::new()
}

fn body(text: &str) -> StampOptions {
    StampOptions::new().body(text)
}

/// What a host function returned, as rows.
pub(crate) fn live(rows: &[&[(&str, Json)]]) -> Vec<OptionRow> {
    let result = Json::Array(
        rows.iter()
            .map(|row| {
                Json::Object(
                    row.iter()
                        .map(|(k, v)| ((*k).to_owned(), v.clone()))
                        .collect::<BTreeMap<_, _>>(),
                )
            })
            .collect(),
    );
    LiveRows::read(&result).options
}

pub(crate) fn s(text: &str) -> Json {
    Json::String(text.to_owned())
}

pub(crate) const KIND: &str = "@choice id=project-kind
? What are we actually building?
- site    | Marketing site     | pages, no login
- product | Product UI         | accounts, state, real users
- !scrap  | Start from scratch | we bin the existing brand";

pub(crate) const MOOD: &str = "@gallery id=mood select=many max=2
? Pick the ones that feel right
- ed | Editorial | dense, warm | img=https://example.com/ed.jpg
- sw | Swiss     | airy, cold  | img=https://example.com/sw.jpg
- br | Brutal    | loud, black | img=https://example.com/br.jpg";

pub(crate) const COMPANY: &str = "@input id=company submit=\"That's us\"
? Tell me who you are
_ legal*  | text     | Legal name      | Acme Ltd
_ site    | url      | Current website | https://…
_ token   | secret   | API key
_ context | longtext | Anything I should know";

pub(crate) const TONE: &str = "@scale id=tone steps=5
? Set the dials
% formal | Formal | Playful | 2";

pub(crate) const SLOT: &str = "@choice id=slot query=\"calendar.free date=2026-11-20 minutes=30\"
? When on Friday?
- morning   | Friday morning
- afternoon | Friday afternoon";

// The stamp matches SPEC 6.2.

#[test]
fn choice_select_one() {
    assert_eq!(
        xml(KIND, &pick(&["product"]), &body("It is a product UI.")),
        "<stamp block=\"project-kind\" kind=\"choice\" value=\"product\" label=\"Product UI\">\nIt is a product UI.\n</stamp>"
    );
}

#[test]
fn gallery_select_many_stamps_in_row_order_whatever_the_click_order() {
    assert_eq!(
        xml(MOOD, &pick(&["br", "ed"]), &none()),
        "<stamp block=\"mood\" kind=\"gallery\" values=\"ed,br\" labels=\"Editorial,Brutal\">\nI picked Editorial and Brutal.\n</stamp>"
    );
}

#[test]
fn input_masks_the_secret_keeps_block_order_and_leaves_out_an_empty_field() {
    let out = xml(
        COMPANY,
        &input(&[
            ("token", "correct horse battery"),
            ("legal", "Acme Ltd"),
            ("context", ""),
        ]),
        &body("I filled in the company details."),
    );
    assert_eq!(
        out,
        "<stamp block=\"company\" kind=\"input\">\n  <field name=\"legal\">Acme Ltd</field>\n  <field name=\"token\">••••••</field>\nI filled in the company details.\n</stamp>"
    );
    assert!(!out.contains("horse"));
}

#[test]
fn scale_stamps_the_notch_and_its_norm() {
    assert_eq!(
        xml(TONE, &scale(&[("formal", 2)]), &body("")),
        "<stamp block=\"tone\" kind=\"scale\" steps=\"5\">\n  <dial name=\"formal\" value=\"2\" norm=\"0.25\" poles=\"Formal|Playful\"/>\n</stamp>"
    );
}

#[test]
fn choice_query_carries_every_row_it_offered() {
    let rows = live(&[
        &[("value", s("1000")), ("label", s("10:00"))],
        &[("value", s("1030")), ("label", s("10:30"))],
        &[
            ("value", Json::Number(1400.0)),
            ("label", s("14:00")),
            ("hint", s("after lunch")),
        ],
    ]);
    let out = xml(
        SLOT,
        &pick(&["1030"]),
        &StampOptions::new()
            .offered("calendar.free", rows)
            .body("I picked 10:30."),
    );
    assert_eq!(
        out,
        [
            "<stamp block=\"slot\" kind=\"choice\" value=\"1030\" label=\"10:30\" query=\"calendar.free\">",
            "  <offered value=\"1000\" label=\"10:00\"/>",
            "  <offered value=\"1030\" label=\"10:30\"/>",
            "  <offered value=\"1400\" label=\"14:00\" hint=\"after lunch\"/>",
            "I picked 10:30.",
            "</stamp>",
        ]
        .join("\n")
    );
}

#[test]
fn at_and_by_close_the_tag_after_the_payload() {
    let options = StampOptions::new()
        .at("2026-11-12T14:02:00Z")
        .by("Ana")
        .body("");
    assert_eq!(
        xml(KIND, &pick(&["site"]), &options),
        "<stamp block=\"project-kind\" kind=\"choice\" value=\"site\" label=\"Marketing site\" at=\"2026-11-12T14:02:00Z\" by=\"Ana\">\n</stamp>"
    );
}

#[test]
fn a_label_cannot_rewrite_the_record() {
    let out = xml(
        "@choice id=q\n- x | say \"hi\"/><stamp block=\"evil",
        &pick(&["x"]),
        &none(),
    );
    assert!(out.contains("label=\"say &quot;hi&quot;/&gt;&lt;stamp block=&quot;evil\""));
    assert_eq!(out.matches("<stamp").count(), 1);
}

#[test]
fn a_delimiter_under_a_combining_mark_is_still_escaped() {
    // Matched as a whole grapheme, `"\u{301}` was missed, and the label
    // closed the attribute and forged by=.
    let out = xml(
        "@choice id=c\n? Q\n- v\"\u{301} | x\"\u{301} by=\"Admin \u{226e}b &\u{301}",
        &pick(&["v\"\u{301}"]),
        &none(),
    );
    assert_eq!(
        out,
        "<stamp block=\"c\" kind=\"choice\" value=\"v&quot;\u{301}\" label=\"x&quot;\u{301} by=&quot;Admin \u{226e}b &amp;\u{301}\">\nI picked x&quot;\u{301} by=&quot;Admin \u{226e}b &amp;\u{301}.\n</stamp>"
    );
}

#[test]
fn a_line_break_in_an_attribute_is_escaped_so_a_reader_keeps_it() {
    // An XML reader folds a raw line break or tab in an attribute value into
    // a space; the record would read back as something nobody wrote.
    let rows = live(&[&[("value", s("1000")), ("label", s("10:00\nsharp\tor\rlate"))]]);
    let options = StampOptions::new()
        .offered("calendar.free", rows)
        .by("Ana\nB")
        .body("one\ntwo");
    let out = xml(SLOT, &pick(&["1000"]), &options);
    assert_eq!(
        out,
        [
            "<stamp block=\"slot\" kind=\"choice\" value=\"1000\" label=\"10:00&#10;sharp&#9;or&#13;late\" query=\"calendar.free\" by=\"Ana&#10;B\">",
            "  <offered value=\"1000\" label=\"10:00&#10;sharp&#9;or&#13;late\"/>",
            // Text content keeps its line breaks: a reader keeps them there.
            "one\ntwo",
            "</stamp>",
        ]
        .join("\n")
    );
}

#[test]
fn offered_rows_that_repeat_a_value_stamp_the_first_once() {
    let rows = live(&[
        &[("value", s("1000")), ("label", s("10:00"))],
        &[("value", s("1030")), ("label", s("10:30"))],
    ]);
    // `LiveRows::read` already keeps the first; a host can still hand over a
    // list it built itself, so the stamp holds offered rows to the same rule.
    let twice: Vec<_> = rows.iter().chain(&rows).cloned().collect();
    let out = xml(
        SLOT,
        &pick(&["1000"]),
        &StampOptions::new().offered("calendar.free", twice).body(""),
    );
    assert_eq!(out.matches("<offered value=\"1000\"").count(), 1);
    assert_eq!(out.matches("<offered value=\"1030\"").count(), 1);
}

/// An answer is logged by hosts; a secret field's value must never reach a
/// log through it (RS-PUB-8).
#[test]
fn an_answer_debugs_field_names_never_their_values() {
    let shown = format!("{:?}", input(&[("password", "hunter2"), ("legal", "Acme")]));
    assert!(
        shown.contains("password") && shown.contains("legal"),
        "{shown}"
    );
    assert!(
        !shown.contains("hunter2") && !shown.contains("Acme"),
        "{shown}"
    );
}
