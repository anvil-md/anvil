//! The pieces a stamp is written from: the elements under the tag, the
//! default= verdict, and the words of the default sentence.

use std::collections::HashSet;

use super::{Child, Pairs, STAMP_MASK};
use crate::row::{Dial, Field, FieldType, OptionRow};

pub(super) const ACCEPTED: &str = "accepted";

/// `accepted` when the human submitted exactly what arrived checked, `changed`
/// otherwise (§4.1.3). Derived from the answer and the block, so no renderer
/// can claim the human accepted something they edited. Compared as sets, as
/// the reference compares them: both sides say which values are checked.
pub(super) fn verdict(preset: &HashSet<&str>, submitted: &[&str]) -> &'static str {
    let submitted: HashSet<&str> = submitted.iter().copied().collect();
    if *preset == submitted {
        ACCEPTED
    } else {
        "changed"
    }
}

/// What a row looked like when offered, beyond its words, in a fixed order.
pub(super) fn offered_child(row: &OptionRow) -> Child {
    let mut attrs: Pairs = vec![("value", row.value.clone()), ("label", row.label.clone())];
    let swatch = row.swatch.join(",");
    let faces = [
        ("hint", row.hint.as_deref()),
        ("img", row.img.as_deref()),
        ("swatch", Some(swatch.as_str())),
        ("font", row.font.as_deref()),
        ("sample", row.sample.as_deref()),
        ("alt", row.alt.as_deref()),
    ];
    for (key, value) in faces {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            attrs.push((key, value.to_owned()));
        }
    }
    if row.danger {
        attrs.push(("danger", "true".to_owned()));
    }
    Child {
        name: "offered",
        attrs,
        text: None,
    }
}

/// One field's value; a secret is masked here, never by the caller (§7.6).
pub(super) fn field_child(field: &Field, value: &str) -> Child {
    let text = if field.kind == FieldType::Secret {
        STAMP_MASK
    } else {
        value
    };
    Child {
        name: "field",
        attrs: vec![("name", field.name.clone())],
        text: Some(text.to_owned()),
    }
}

pub(super) fn dial_child(dial: &Dial, notch: u32, steps: u32) -> Child {
    Child {
        name: "dial",
        attrs: vec![
            ("name", dial.name.clone()),
            ("value", notch.to_string()),
            ("norm", norm(notch, steps)),
            ("poles", format!("{}|{}", dial.left, dial.right)),
        ],
        text: None,
    }
}

/// The notch as `0..1`, two places at most, no trailing zeros: `0.25`, `0.5`,
/// `1`. JavaScript's `toFixed(2)` rounds the double half up; on a track of 2
/// to 11 notches `(notch-1)/(steps-1)` lands on a half only when the divisor
/// is 8, where the double is exact, so integer rounding gives the same digits.
fn norm(notch: u32, steps: u32) -> String {
    let span = steps.saturating_sub(1).max(1);
    let k = notch.saturating_sub(1).min(span);
    let hundredths = (200 * k + span) / (2 * span);
    match hundredths {
        100 => "1".to_owned(),
        0 => "0".to_owned(),
        h if h % 10 == 0 => format!("0.{}", h / 10),
        h => format!("0.{h:02}"),
    }
}

/// `a`, `a and b`, `a, b and c`; `nothing` for none.
pub(super) fn list<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => "nothing".to_owned(),
        [one] => one.as_ref().to_owned(),
        [head @ .., last] => {
            let head: Vec<&str> = head.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", head.join(", "), last.as_ref())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_prints_two_places_at_most() {
        assert_eq!(norm(2, 5), "0.25");
        assert_eq!(norm(3, 5), "0.5");
        assert_eq!(norm(5, 5), "1");
        assert_eq!(norm(1, 5), "0");
        assert_eq!(norm(2, 4), "0.33");
        assert_eq!(norm(3, 4), "0.67");
        assert_eq!(norm(2, 9), "0.13");
        assert_eq!(norm(2, 11), "0.1");
        assert_eq!(norm(2, 8), "0.14");
    }

    #[test]
    fn lists_read_as_a_sentence() {
        assert_eq!(list::<&str>(&[]), "nothing");
        assert_eq!(list(&["a"]), "a");
        assert_eq!(list(&["a", "b", "c"]), "a, b and c");
    }
}
