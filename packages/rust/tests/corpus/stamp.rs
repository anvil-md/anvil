//! `expect.stamp`: the first block answered, its stamp held to the corpus
//! byte for byte, or its refusal to the SPEC §6.5 code, never the wording.

use std::collections::BTreeMap;

use anvil_md::{Answer, Block, LiveRows, StampOptions};
use serde_json::{Map, Value};

use crate::block::json;

const STAMP_KEYS: [&str; 4] = ["answer", "offered", "xml", "refused"];
const ANSWER_KEYS: [&str; 3] = ["picks", "fields", "dials"];
const OFFERED_KEYS: [&str; 2] = ["fn", "rows"];

/// Stamps `block` with the case's answer and holds the result to `want`.
pub(crate) fn check_stamp(block: Option<&Block>, want: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    let Some(want) = want.as_object() else {
        return vec!["stamp is not an object".to_owned()];
    };
    unknown_keys("stamp", want, &STAMP_KEYS, &mut problems);
    let Some(block) = block else {
        problems.push("no block to stamp".to_owned());
        return problems;
    };
    let Some(answer) = answer(&want["answer"], &mut problems) else {
        return problems;
    };
    let mut options = StampOptions::new();
    if let Some(offered) = want.get("offered") {
        let offered = offered.as_object().cloned().unwrap_or_default();
        unknown_keys("offered", &offered, &OFFERED_KEYS, &mut problems);
        // A host that names no function hands over no name at all; no
        // `query=` calls the empty one.
        let function = offered
            .get("fn")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let rows = offered
            .get("rows")
            .map(json)
            .unwrap_or(anvil_md::Json::Null);
        options = options.offered(function, LiveRows::read(&rows).options);
    }
    let got = block.stamp(&answer, &options);
    match (want.get("xml"), want.get("refused")) {
        (Some(xml), None) => match got {
            Ok(stamp) if Some(stamp.to_xml().as_str()) == xml.as_str() => {}
            Ok(stamp) => problems.push(format!("stamped {:?}, want {xml}", stamp.to_xml())),
            Err(refusal) => problems.push(format!(
                "refused, {}: {refusal}; want {xml}",
                refusal.code().as_str()
            )),
        },
        (None, Some(code)) => match got {
            Err(refusal) if Some(refusal.code().as_str()) == code.as_str() => {}
            Err(refusal) => {
                problems.push(format!("refused {}, want {code}", refusal.code().as_str()))
            }
            Ok(stamp) => problems.push(format!("stamped {:?}, want {code}", stamp.to_xml())),
        },
        _ => problems.push("exactly one of xml and refused".to_owned()),
    }
    problems
}

/// The host's answer. A notch is a whole number here, so a fractional one is
/// a notch off every track: 0, which refuses at the same dial, with the same
/// code, as the reference refuses 2.5.
fn answer(want: &Value, problems: &mut Vec<String>) -> Option<Answer> {
    let want = want.as_object().cloned().unwrap_or_default();
    unknown_keys("answer", &want, &ANSWER_KEYS, problems);
    if want.len() != 1 {
        problems.push("an answer has exactly one key".to_owned());
        return None;
    }
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    let answer = if let Some(picks) = want.get("picks") {
        Answer::Pick(picks.as_array().into_iter().flatten().map(text).collect())
    } else if let Some(fields) = want.get("fields") {
        let fields = fields.as_object().into_iter().flatten();
        Answer::Input(fields.map(|(k, v)| (k.clone(), text(v))).collect())
    } else {
        let dials = want["dials"].as_object().into_iter().flatten();
        let whole = |f: f64| (f.fract() == 0.0 && f.abs() < 1e15).then_some(f as i64);
        let notch = |v: &Value| {
            v.as_i64()
                .or_else(|| v.as_f64().and_then(whole))
                .unwrap_or(0)
        };
        Answer::Scale(
            dials
                .map(|(k, v)| (k.clone(), notch(v)))
                .collect::<BTreeMap<_, _>>(),
        )
    };
    Some(answer)
}

fn unknown_keys(what: &str, map: &Map<String, Value>, known: &[&str], problems: &mut Vec<String>) {
    for key in map.keys().filter(|k| !known.contains(&k.as_str())) {
        problems.push(format!("unknown key {what}.{key}"));
    }
}
