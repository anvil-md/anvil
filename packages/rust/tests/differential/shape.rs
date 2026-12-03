//! The record a block is compared by: the same shape `record.ts` writes.

use anvil_md::{
    Answer, Attr, Block, Bound, OptionRow, Refusal, StampOptions, safe_color, safe_font, safe_url,
};
use serde_json::{Value, json};

/// The values every field is checked against, as record.ts lists them.
const PROBES: &[&str] = &[
    "",
    "x",
    "abc",
    "12",
    "-3.5",
    "1e3",
    "2026-02-30",
    "2026-01-15",
    "a@b.co",
    "https://x.y/z",
    "true",
    "false",
    "  ",
    "ünï",
    "😀😀",
    "9999999999",
];

fn text(s: Option<&str>) -> Value {
    s.filter(|s| !s.is_empty()).map_or(Value::Null, Value::from)
}

/// A bound as the reference holds it: a length as its count, anything else
/// as written.
fn bound(b: Option<&Bound>) -> Option<String> {
    b.map(|b| match b {
        Bound::Length { chars, .. } => chars.to_string(),
        _ => b.raw().to_owned(),
    })
}

/// The three allowlists on every text a row carries, as record.ts runs them.
fn allowed(o: &OptionRow) -> Vec<Value> {
    let faces = [&o.img, &o.font].map(|v| v.as_deref().unwrap_or_default());
    [o.value.as_str(), o.label.as_str()]
        .into_iter()
        .chain(faces)
        .chain(o.swatch.iter().map(String::as_str))
        .map(|v| json!([safe_color(v), safe_font(v), safe_url(v)]))
        .collect()
}

fn number(n: f64) -> Value {
    serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number)
}

/// The same shape record.ts writes for a block.
pub(crate) fn record(b: &Block) -> Value {
    let mut out = json!({
        "kind": b.kind.as_str(),
        "id": b.id.as_ref().map_or("", |id| id.as_str()),
        "derivedId": b.id.as_ref().map(|id| id.is_derived()),
        "prompt": b.prompt,
        "subtext": b.subtext,
        "attrs": b.attrs.iter().map(|(k, v)| match v {
            Attr::Bare => json!([k, true]),
            Attr::Value(v) => json!([k, v]),
        }).collect::<Vec<_>>(),
        "warnings": b.warnings,
        "children": b.children.iter().map(record).collect::<Vec<_>>(),
    });
    for part in [answered(b), drawn(b), derived(b)] {
        if let (Value::Object(out), Value::Object(part)) = (&mut out, part) {
            out.extend(part);
        }
    }
    out
}

/// The rows a human answers or reads.
fn answered(b: &Block) -> Value {
    json!({
        "options": b.options.iter().map(|o| json!({
            "value": o.value,
            "label": o.label,
            "hint": text(o.hint.as_deref()),
            "danger": o.danger,
            "img": text(o.img.as_deref()),
            "swatch": o.swatch,
            "font": text(o.font.as_deref()),
            "sample": text(o.sample.as_deref()),
            "alt": text(o.alt.as_deref()),
            "accessible": o.accessible_name(),
            "allow": allowed(o),
        })).collect::<Vec<_>>(),
        "fields": b.fields.iter().map(|f| json!({
            "name": f.name,
            "type": f.kind.as_str(),
            "label": f.label,
            "placeholder": text(f.placeholder.as_deref()),
            "required": f.required,
            "checks": [bound(f.checks.min.as_ref()), bound(f.checks.max.as_ref()), f.checks.pattern, f.checks.error],
            "probes": PROBES.iter().map(|v| f.check(v).map_or_else(|e| e.reason.as_str(), |()| "ok")).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "dials": b.dials.iter().map(|d| json!([d.name, d.left, d.right, d.value])).collect::<Vec<_>>(),
        "tasks": b.tasks.iter().map(|t| json!({
            "state": t.state.as_str(),
            "ref": t.reference,
            "label": t.label,
            "meta": t.meta,
            "detail": t.detail,
            "rollup": t.rollup.map(|r| format!("{}/{}", r.done, r.total)),
        })).collect::<Vec<_>>(),
        "meta": b.meta,
        "prose": b.prose,
    })
}

/// The rows a @chart or a @flow draws, and what it draws from them.
fn drawn(b: &Block) -> Value {
    json!({
        "data": b.data.iter().map(|d| json!({
            "label": d.label,
            "value": number(d.value),
            "note": d.note,
            "raw": d.raw,
            "was": d.was.as_ref().map(|w| number(w.value)),
            "wasRaw": d.was.as_ref().map(|w| w.raw.as_str()),
            "better": d.better.map(|x| x.as_str()),
            "delta": b.delta(d).map(|x| json!([
                number(x.diff), x.pct.map(number), x.direction.as_str(), x.tone.as_str()
            ])),
        })).collect::<Vec<_>>(),
        "nodes": b.nodes.iter().map(|n| json!([n.id, n.label, n.note, n.state.as_str(), n.shape.as_str(), n.declared])).collect::<Vec<_>>(),
        "edges": b.edges.iter().map(|e| json!([e.from, e.to, e.label, e.undirected])).collect::<Vec<_>>(),
        "domain": (b.kind == anvil_md::Kind::Chart).then(|| {
            let d = b.domain();
            json!([number(d.floor), number(d.top), number(d.zero_pct), d.authored_top, d.authored_floor])
        }),
        "flow": (b.kind == anvil_md::Kind::Flow).then(|| {
            let f = b.flow();
            json!({
                "nodes": f.nodes.iter().map(|n| json!([n.id, n.label, n.note, n.state.as_str(), n.shape.as_str(), n.declared])).collect::<Vec<_>>(),
                "ranks": f.ranks.iter().map(|r| r.iter().map(|&i| f.nodes[i].id.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "edges": f.edges.iter().map(|e| json!([e.edge.from, e.edge.to, e.edge.label, e.edge.undirected, e.from_rank, e.to_rank, e.back])).collect::<Vec<_>>(),
                "dropped": f.dropped,
            })
        }),
    })
}

/// What the block's methods derive from it, stamps included.
fn derived(b: &Block) -> Value {
    let p = b.progress();
    let a = b.a11y();
    json!({
        "progress": [
            p.done, p.total, p.pct, p.rollup,
            p.count(anvil_md::TaskState::Todo), p.count(anvil_md::TaskState::Flight),
            p.count(anvil_md::TaskState::Done), p.count(anvil_md::TaskState::Blocked),
        ],
        "a11y": [a.label, a.description, a.live.as_str(), a.hidden],
        "live": b.live_source().map(|s| json!({ "fn": s.function, "args": s.args })),
        "recommended": b.recommended(),
        "defaulted": b.defaulted(),
        "stamps": stamps(b),
    })
}

/// Each answer record.ts tries, stamped or refused as the reference words it.
fn stamps(b: &Block) -> Vec<String> {
    answers(b)
        .iter()
        .map(|(answer, signed)| {
            let options = if *signed {
                StampOptions::new().at("2026-01-01T00:00:00Z").by("Ana")
            } else {
                StampOptions::new()
            };
            match b.stamp(answer, &options) {
                Ok(stamp) => stamp.to_xml(),
                // The reference words a field refusal as `name: error= or reason`.
                Err(Refusal::Field { name, source }) => {
                    format!(
                        "refused: {name}: {}",
                        source.message.as_deref().unwrap_or(source.reason.as_str())
                    )
                }
                Err(refusal) => format!("refused: {refusal}"),
            }
        })
        .collect()
}

/// The answers record.ts tries, in its order, each with whether it is signed.
fn answers(b: &Block) -> [(Answer, bool); 13] {
    let values: Vec<String> = b.options.iter().map(|o| o.value.clone()).collect();
    let first: Vec<String> = values.iter().take(1).cloned().collect();
    let fields = |v: &str| {
        b.fields
            .iter()
            .map(|f| (f.name.clone(), v.to_owned()))
            .collect()
    };
    let dial = |n: i64| {
        b.dials
            .iter()
            .take(1)
            .map(|d| (d.name.clone(), n))
            .collect()
    };
    [
        (Answer::Pick(first.clone()), false),
        (Answer::Pick(values.iter().take(2).cloned().collect()), true),
        (Answer::Pick(Vec::new()), false),
        (
            Answer::Pick(b.defaulted().into_iter().map(str::to_owned).collect()),
            false,
        ),
        (Answer::Pick(vec!["nope".to_owned()]), false),
        (
            Answer::Pick(first.iter().chain(&first).cloned().collect()),
            false,
        ),
        (Answer::Input(Default::default()), false),
        (Answer::Input(fields("x")), false),
        (Answer::Input(fields("true")), true),
        (
            Answer::Input([("nope".to_owned(), "1".to_owned())].into()),
            false,
        ),
        (Answer::Scale(Default::default()), false),
        (Answer::Scale(dial(2)), true),
        (Answer::Scale(dial(99)), false),
    ]
}
