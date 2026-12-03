//! `default=` on the stamp (§4.1.3): derived from the answer and the block,
//! never claimed by the client.

use anvil_md::StampOptions;

use crate::{MOOD, input, live, none, pick, s, xml};

const ALERTS: &str = "@choice id=alerts select=many default=email,push
? Where should alerts go?
- email | Email
- push  | Push
- sms   | SMS";

const PREFS: &str = "@input id=prefs default=digest
? Notifications
_ digest | bool | Weekly digest
_ promo  | bool | Product news
_ name   | text | Name";

#[test]
fn the_defaults_submitted_untouched_say_accepted_and_the_sentence_claims_no_pick() {
    assert_eq!(
        xml(ALERTS, &pick(&["push", "email"]), &none()),
        "<stamp block=\"alerts\" kind=\"choice\" values=\"email,push\" labels=\"Email,Push\" default=\"accepted\">\nI kept the defaults: Email and Push.\n</stamp>"
    );
}

#[test]
fn any_row_added_or_removed_says_changed() {
    assert_eq!(
        xml(ALERTS, &pick(&["email"]), &none()),
        "<stamp block=\"alerts\" kind=\"choice\" values=\"email\" labels=\"Email\" default=\"changed\">\nI picked Email.\n</stamp>"
    );
    assert!(xml(ALERTS, &pick(&["email", "push", "sms"]), &none()).contains("default=\"changed\""));
}

#[test]
fn a_block_with_no_defaults_carries_no_marker() {
    assert!(!xml(MOOD, &pick(&["ed"]), &none()).contains("default="));
}

#[test]
fn a_refused_default_marks_nothing() {
    let fence = "@choice id=plan default=pro\n- basic | Basic\n- pro | Pro";
    assert!(!xml(fence, &pick(&["pro"]), &none()).contains("default="));
}

#[test]
fn only_the_rows_shown_count_a_default_the_live_rows_lack_is_no_default() {
    let fence = "@choice id=slot select=many default=morning query=\"calendar.free\"\n- morning | Morning\n- noon | Noon";
    let rows = live(&[&[("value", s("1000")), ("label", s("10:00"))]]);
    let out = xml(
        fence,
        &pick(&["1000"]),
        &StampOptions::new().offered("calendar.free", rows),
    );
    assert!(!out.contains("default="));
}

#[test]
fn input_the_switches_as_they_arrived_say_accepted() {
    assert_eq!(
        xml(
            PREFS,
            &input(&[("digest", "true"), ("promo", "false"), ("name", "Ana")]),
            &none()
        ),
        [
            "<stamp block=\"prefs\" kind=\"input\" default=\"accepted\">",
            "  <field name=\"digest\">true</field>",
            "  <field name=\"promo\">false</field>",
            "  <field name=\"name\">Ana</field>",
            "I filled it in.",
            "</stamp>",
        ]
        .join("\n")
    );
}

#[test]
fn input_a_preset_switch_left_out_keeps_its_default() {
    let out = xml(PREFS, &input(&[("name", "Ana")]), &none());
    assert!(out.contains("default=\"accepted\""));
    assert!(out.contains("<field name=\"digest\">true</field>"));
}

#[test]
fn input_turning_the_default_off_or_another_switch_on_says_changed() {
    let off = xml(
        PREFS,
        &input(&[("digest", "false"), ("promo", "false")]),
        &none(),
    );
    assert!(off.contains("default=\"changed\""));
    assert!(off.contains("<field name=\"digest\">false</field>"));
    assert!(
        xml(
            PREFS,
            &input(&[("digest", "true"), ("promo", "true")]),
            &none()
        )
        .contains("default=\"changed\"")
    );
}

#[test]
fn input_typing_in_a_text_field_is_not_changing_a_default() {
    assert!(
        xml(
            PREFS,
            &input(&[("digest", "true"), ("name", "Someone else")]),
            &none()
        )
        .contains("default=\"accepted\"")
    );
}
