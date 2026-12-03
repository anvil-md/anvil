//! One block against one `blocks[i]` expectation: every key the reference
//! runner reads off a block, read off this one.

use anvil_md::{Block, Edge, Json, LiveRows};
use serde_json::{Map, Value};

/// The reference writes a block with no id as `""`.
pub(crate) fn id_of(block: &Block) -> &str {
    block.id.as_ref().map_or("", |id| id.as_str())
}

pub(crate) fn strings<S: AsRef<str>>(items: &[S]) -> Value {
    items.iter().map(|s| Value::from(s.as_ref())).collect()
}

fn number(n: f64) -> Value {
    serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number)
}

/// `toEqual`: structural, with numbers compared by `Object.is`.
fn equal(got: &Value, want: &Value) -> bool {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (
                a.as_f64().unwrap_or(f64::NAN),
                b.as_f64().unwrap_or(f64::NAN),
            );
            (a == b && a.is_sign_negative() == b.is_sign_negative()) || (a.is_nan() && b.is_nan())
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, x)| b.get(k).is_some_and(|y| equal(x, y)))
        }
        _ => got == want,
    }
}

pub(crate) fn compare(what: &str, got: &Value, want: &Value, problems: &mut Vec<String>) {
    if !equal(got, want) {
        problems.push(format!("{what}: got {got}, want {want}"));
    }
}

/// One block against one `blocks[i]` expectation; every mismatch, worded.
pub(crate) fn check_block(block: &Block, want: &Map<String, Value>) -> Vec<String> {
    let mut problems = Vec::new();
    for (key, want) in want {
        match key.as_str() {
            "progress" | "domain" | "a11y" => partial(block, key, want, &mut problems),
            "verdicts" => verdicts(block, want, &mut problems),
            "liveArgs" => live_args(block, want, &mut problems),
            "liveRows" => live_rows(want, &mut problems),
            _ => match read_header(block, key)
                .or_else(|| read_rows(block, key))
                .or_else(|| read_drawn(block, key))
            {
                Some(got) => compare(key, &got, want, &mut problems),
                None => problems.push(format!("unknown block key {key}")),
            },
        }
    }
    problems
}

/// One text per row, as the reference maps a list.
fn each<T>(rows: &[T], text: impl Fn(&T) -> &str) -> Value {
    rows.iter().map(|row| Value::from(text(row))).collect()
}

/// A key on the header: what the block is and what it asks.
fn read_header(block: &Block, key: &str) -> Option<Value> {
    Some(match key {
        "kind" => Value::from(block.kind.as_str()),
        "id" => Value::from(id_of(block)),
        "derivedId" => Value::from(block.id.as_ref().is_some_and(|id| id.is_derived())),
        "prompt" => Value::from(block.prompt.as_str()),
        "subtext" => Value::from(block.subtext.as_str()),
        "recommended" => Value::from(block.recommended().unwrap_or_default()),
        "defaults" => strings(&block.defaulted()),
        "liveFn" => Value::from(block.live_source().map(|s| s.function).unwrap_or_default()),
        _ => return None,
    })
}

/// A key on the rows a human answers or reads: options, tasks, meta, fields.
fn read_rows(block: &Block, key: &str) -> Option<Value> {
    Some(match key {
        "optionValues" => each(&block.options, |o| o.value.as_str()),
        "optionLabels" => each(&block.options, |o| o.label.as_str()),
        "optionAlts" => each(&block.options, |o| o.accessible_name()),
        "optionDanger" => block
            .options
            .iter()
            .map(|o| Value::from(o.danger))
            .collect(),
        "taskStates" => each(&block.tasks, |t| t.state.as_str()),
        "taskRefs" => each(&block.tasks, |t| t.reference.as_str()),
        "taskLabels" => each(&block.tasks, |t| t.label.as_str()),
        "taskMeta" => each(&block.tasks, |t| t.meta.as_str()),
        "taskDetails" => each(&block.tasks, |t| t.detail.as_str()),
        "taskRollups" => block
            .tasks
            .iter()
            .map(|t| {
                t.rollup.map_or(Value::Null, |r| {
                    Value::from(format!("{}/{}", r.done, r.total))
                })
            })
            .collect(),
        "meta" => block.meta.iter().map(|row| strings(row)).collect(),
        "fieldTypes" => each(&block.fields, |f| f.kind.as_str()),
        "dialNames" => each(&block.dials, |d| d.name.as_str()),
        "dialValues" => block.dials.iter().map(|d| Value::from(d.value)).collect(),
        // The parse writes the resolved steps= back; the reference's runner
        // reads that attribute as a whole number, and so does `steps()`.
        "steps" => Value::from(block.steps()),
        _ => return None,
    })
}

/// A key on what a @chart or a @flow draws.
fn read_drawn(block: &Block, key: &str) -> Option<Value> {
    let arrow = |e: &Edge| Value::from(format!("{}>{}", e.from, e.to));
    Some(match key {
        "dataLabels" => each(&block.data, |d| d.label.as_str()),
        "dataValues" => block.data.iter().map(|d| number(d.value)).collect(),
        "dataRaw" => each(&block.data, |d| d.raw.as_str()),
        "dataDeltas" => block
            .data
            .iter()
            .map(|d| {
                block.delta(d).map_or(Value::Null, |x| {
                    serde_json::json!({
                        "diff": number(x.diff),
                        "pct": x.pct.map_or(Value::Null, number),
                        "tone": x.tone.as_str(),
                    })
                })
            })
            .collect(),
        "nodeIds" => each(&block.flow().nodes, |n| n.id.as_str()),
        "nodeStates" => each(&block.flow().nodes, |n| n.state.as_str()),
        "ranks" => {
            let flow = block.flow();
            let ids = |rank: &Vec<usize>| -> Value {
                (rank.iter())
                    .map(|&i| Value::from(flow.nodes[i].id.as_str()))
                    .collect()
            };
            flow.ranks.iter().map(ids).collect()
        }
        "backEdges" => (block.flow().edges.iter())
            .filter(|e| e.back)
            .map(|e| arrow(&e.edge))
            .collect(),
        "edges" => block.edges.iter().map(arrow).collect(),
        _ => return None,
    })
}

/// A partial-object key (`progress`, `domain`, `a11y`): each sub-key named,
/// compared on its own, as the reference's `toBe` per entry does.
fn partial(block: &Block, what: &str, want: &Value, problems: &mut Vec<String>) {
    for (key, want) in want.as_object().into_iter().flatten() {
        match read_partial(block, what, key) {
            Some(got) => compare(&format!("{what}.{key}"), &got, want, problems),
            None => problems.push(format!("unknown key {what}.{key}")),
        }
    }
}

fn read_partial(block: &Block, what: &str, key: &str) -> Option<Value> {
    Some(match (what, key) {
        ("progress", "done") => Value::from(block.progress().done),
        ("progress", "total") => Value::from(block.progress().total),
        ("progress", "pct") => Value::from(block.progress().pct),
        ("progress", "rollup") => Value::from(block.progress().rollup),
        ("domain", "floor") => number(block.domain().floor),
        ("domain", "top") => number(block.domain().top),
        ("domain", "zeroPct") => number(block.domain().zero_pct),
        ("domain", "authoredTop") => Value::from(block.domain().authored_top),
        ("domain", "authoredFloor") => Value::from(block.domain().authored_floor),
        ("a11y", "label") => Value::from(block.a11y().label),
        ("a11y", "description") => Value::from(block.a11y().description),
        ("a11y", "live") => Value::from(block.a11y().live.as_str()),
        ("a11y", "hidden") => Value::from(block.a11y().hidden),
        _ => return None,
    })
}

/// `liveArgs` is an object in the corpus and an ordered list here: compared
/// as `[key, value]` pairs, so the order counts.
fn live_args(block: &Block, want: &Value, problems: &mut Vec<String>) {
    let args = block.live_source().map(|s| s.args).unwrap_or_default();
    let got: Value = args
        .iter()
        .map(|(k, v)| serde_json::json!([k, v]))
        .collect();
    let want: Value = (want.as_object().into_iter().flatten())
        .map(|(k, v)| serde_json::json!([k, v]))
        .collect();
    compare("liveArgs", &got, &want, problems);
}

fn verdicts(block: &Block, want: &Value, problems: &mut Vec<String>) {
    for v in want.as_array().into_iter().flatten() {
        let name = v["field"].as_str().unwrap_or_default();
        let value = v["value"].as_str().unwrap_or_default();
        let Some(field) = block.fields.iter().find(|f| f.name == name) else {
            problems.push(format!("no field {name}"));
            continue;
        };
        let got = field.check(value);
        compare(
            &format!("verdict {name}={value:?}"),
            &Value::from(got.is_ok()),
            &v["ok"],
            problems,
        );
        if let Some(reason) = v.get("reason") {
            let got = got.err().map_or("", |e| e.reason.as_str());
            compare(
                &format!("reason {name}={value:?}"),
                &Value::from(got),
                reason,
                problems,
            );
        }
    }
}

/// The keys a `liveRows` entry may carry.
const LIVE_ROW_KEYS: [&str; 5] = ["result", "values", "labels", "alts", "warnings"];

fn live_rows(want: &Value, problems: &mut Vec<String>) {
    for (i, case) in want.as_array().into_iter().flatten().enumerate() {
        let keys = case.as_object().into_iter().flatten().map(|(k, _)| k);
        for key in keys.filter(|k| !LIVE_ROW_KEYS.contains(&k.as_str())) {
            problems.push(format!("unknown key liveRows[{i}].{key}"));
        }
        let read = LiveRows::read(&json(&case["result"]));
        if let Some(warnings) = case.get("warnings") {
            compare(
                &format!("live rows {i} warnings"),
                &strings(&read.warnings),
                warnings,
                problems,
            );
        }
        let rows = read.options;
        let values: Vec<&str> = rows.iter().map(|o| o.value.as_str()).collect();
        compare(
            &format!("live rows {i} values"),
            &strings(&values),
            &case["values"],
            problems,
        );
        if let Some(labels) = case.get("labels") {
            let got: Vec<&str> = rows.iter().map(|o| o.label.as_str()).collect();
            compare(
                &format!("live rows {i} labels"),
                &strings(&got),
                labels,
                problems,
            );
        }
        if let Some(alts) = case.get("alts") {
            let got: Vec<&str> = rows.iter().map(|o| o.accessible_name()).collect();
            compare(
                &format!("live rows {i} alts"),
                &strings(&got),
                alts,
                problems,
            );
        }
    }
}

/// serde_json's value as the crate's own: the conversion a host writes once.
pub(crate) fn json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Number(n) => Json::Number(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => Json::String(s.clone()),
        Value::Array(a) => Json::Array(a.iter().map(json).collect()),
        Value::Object(o) => Json::Object(o.iter().map(|(k, v)| (k.clone(), json(v))).collect()),
    }
}
