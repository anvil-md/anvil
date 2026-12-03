//! Differential test against the reference parser: record its answers with
//! `tests/differential/record.ts`, replay the same sources here, compare
//! every field.
//!
//! The corpus pins what the language promises. This pins the rest of what
//! the reference does, on inputs nobody wrote a case for: every prefix of
//! every corpus source, and seeded mutations of each that splice in the
//! characters where JavaScript and Rust disagree (U+2028, U+FEFF, U+0085,
//! the Kelvin sign, an astral emoji, a lone `\r`).
//!
//! Needs `bun` and the repository's `packages/parser`, so it is ignored by
//! default: `cargo test --test differential -- --ignored --nocapture`.

#[path = "../fixtures/mod.rs"]
mod fixtures;
mod shape;

use std::io::Write as _;
use std::process::{Command, Stdio};

use anvil_md::{Fence, parse};
use serde_json::{Value, json};

use self::shape::record;

const CORPUS: &str = include_str!("../../../conformance/corpus.json");

/// Mutants per source.
const MUTANTS: usize = 24;

/// Past this many bytes a source is compared whole, without prefixes or mutants.
const LONG: usize = 1000;

/// What a mutation splices in: the places JavaScript and Rust read text
/// differently, and the syntax that moves a row from one meaning to another.
const SPICE: &[&str] = &[
    "\u{2028}",
    "\u{2029}",
    "\r",
    "\u{a0}",
    "\u{feff}",
    "\u{85}",
    "\u{212a}",
    "😀",
    "İ",
    "ß",
    "\"",
    "'",
    "|",
    "=",
    "[",
    "]",
    "[x]",
    "[?]",
    "[😀]",
    "->",
    " -- ",
    " — ",
    "→",
    "\n@end\n",
    "\n@grid\n",
    "\n@stack\n",
    "#",
    " ",
    "\t",
    "0",
    "9",
    "1/2",
    " · 3/4",
    ",",
    "\n- ",
    "\n_ ",
    "\n% ",
    "\n+ ",
    "\n> ",
    "\n? ",
    "\n: ",
    "@",
    "*",
    "!",
    "1e21",
    "4.8k",
    "-3.5%",
    "1,204",
    " was=10",
    " better=up",
    " render=stat",
    " select=many",
    " default=a",
    " recommend=a",
    " query=\"a.b k=v k=w\"",
    " steps=11",
    " steps=1",
    " min=3",
    " max=2",
    " pattern=\"[a-z]+\"",
    " id=x",
    " alt=",
    " live=polite",
    " decorative",
    " ask=\"q\"",
    " status=done",
    " shape=round",
    " goal=50",
    " subject=hi",
    " values=1,x,3",
    "__proto__=1",
];

#[test]
#[ignore = "needs bun and packages/parser: cargo test --test differential -- --ignored"]
fn the_rust_parser_answers_what_the_reference_answers() {
    let inputs = inputs();
    let payload: Vec<Value> = inputs
        .iter()
        .map(|(source, fence)| json!({ "source": source, "partial": *fence == Fence::Partial }))
        .collect();
    let recorded = replay_reference(&Value::from(payload));
    let recorded = recorded.as_array().expect("record.ts writes a list");
    assert_eq!(recorded.len(), inputs.len());

    let (mut differ, mut known) = (0, 0);
    for ((source, fence), want) in inputs.iter().zip(recorded) {
        let doc = parse(source, *fence);
        let mut got = json!({
            "partial": *fence == Fence::Partial,
            "blocks": doc.blocks.iter().map(record).collect::<Vec<_>>(),
        });
        let Some(path) = first_difference(&got, want, String::new()) else {
            continue;
        };
        as_the_reference_writes_it(&mut got, want);
        if first_difference(&got, want, String::new()).is_none() {
            known += 1;
            continue;
        }
        differ += 1;
        if differ <= 25 {
            println!("DIFF {source:?}\n  at {path}");
        }
    }
    println!(
        "{} sources: {differ} differ from the reference, {known} only by the two rules it has not landed yet",
        inputs.len()
    );
    assert_eq!(differ, 0);
}

/// The two rules this crate has and the reference has not landed yet,
/// undone so that nothing else hides behind them (README, "Where this crate
/// is not the reference yet"):
///
/// 1. A line break or tab in a stamp's attribute value is written `&#10;`,
///    `&#13;`, `&#9;`; the reference writes it raw.
/// 2. A pick row whose value holds a `,` is warned about and refused for
///    picking (`notOffered`); the reference stamps it.
fn as_the_reference_writes_it(got: &mut Value, want: &Value) {
    match (got, want) {
        (Value::Object(got), Value::Object(want)) => {
            if let Some(Value::Array(stamps)) = got.get_mut("stamps") {
                for stamp in stamps.iter_mut() {
                    if let Some(xml) = stamp.as_str() {
                        let raw = xml
                            .replace("&#10;", "\n")
                            .replace("&#13;", "\r")
                            .replace("&#9;", "\t");
                        *stamp = Value::from(raw);
                    }
                }
            }
            undo_the_comma_rule(got, want);
            for (key, value) in got.iter_mut() {
                if let Some(theirs) = want.get(key) {
                    as_the_reference_writes_it(value, theirs);
                }
            }
        }
        (Value::Array(got), Value::Array(want)) => {
            for (value, theirs) in got.iter_mut().zip(want) {
                as_the_reference_writes_it(value, theirs);
            }
        }
        _ => {}
    }
}

/// Divergence 2 on one recorded block: its comma warnings dropped, and each
/// of record.ts's first two picks (the first row, the first two) that named
/// a comma value and was refused taken as the reference stamped it.
fn undo_the_comma_rule(
    got: &mut serde_json::Map<String, Value>,
    want: &serde_json::Map<String, Value>,
) {
    const SAID: &str = "holds a comma, which a stamp's values= cannot carry; the row is drawn and cannot be picked";
    let values: Vec<String> = (got
        .get("options")
        .and_then(Value::as_array)
        .into_iter()
        .flatten())
    .filter_map(|o| o["value"].as_str().map(str::to_owned))
    .collect();
    if !values.iter().any(|v| v.contains(',')) {
        return;
    }
    if let Some(Value::Array(warnings)) = got.get_mut("warnings") {
        warnings.retain(|w| !w.as_str().is_some_and(|w| w.ends_with(SAID)));
    }
    let comma = |n: usize| values.iter().take(n).any(|v| v.contains(','));
    let theirs = want.get("stamps").and_then(Value::as_array);
    if let (Some(Value::Array(stamps)), Some(theirs)) = (got.get_mut("stamps"), theirs) {
        for (i, picked) in [(0, 1), (1, 2)] {
            if comma(picked) && stamps[i] == "refused: notOffered" {
                stamps[i] = theirs[i].clone();
            }
        }
    }
}

/// Every corpus source and parse.test.ts input, each of its prefixes, and
/// seeded mutants of each. `ANVIL_DIFF_MUTANTS` and `ANVIL_DIFF_SEED` widen
/// or move the search for a one-off deeper run.
fn inputs() -> Vec<(String, Fence)> {
    let corpus: Value = serde_json::from_str(CORPUS).expect("corpus.json is JSON");
    let knob = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let mutants = knob("ANVIL_DIFF_MUTANTS").map_or(MUTANTS, |n| n as usize);
    let mut rng = XorShift(knob("ANVIL_DIFF_SEED").unwrap_or(0x9e37_79b9_7f4a_7c15) | 1);
    let hostile = fixtures::hostile();
    let sources = corpus["cases"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|case| case["source"].as_str().unwrap_or_default())
        .chain(fixtures::FIXTURES)
        .chain(fixtures::BEHAVIOR)
        .chain(hostile.iter().map(String::as_str));
    let mut out = Vec::new();
    for source in sources {
        out.push((source.to_owned(), Fence::Complete));
        // The 500-row hostile inputs are compared whole: their prefixes cost
        // a minute and test nothing a short source does not.
        if source.len() > LONG {
            continue;
        }
        for (cut, _) in source.char_indices() {
            out.push((source[..cut].to_owned(), Fence::Partial));
        }
        for _ in 0..mutants {
            let mut mutant = source.to_owned();
            for _ in 0..=rng.below(3) {
                mutate(&mut mutant, &mut rng);
            }
            out.push((mutant, Fence::Complete));
        }
    }
    out
}

fn mutate(s: &mut String, rng: &mut XorShift) {
    let cuts: Vec<usize> = s.char_indices().map(|(i, _)| i).chain([s.len()]).collect();
    let at = cuts[rng.below(cuts.len())];
    match rng.below(4) {
        0 | 1 => s.insert_str(at, SPICE[rng.below(SPICE.len())]),
        2 => {
            let end = cuts[(cuts.iter().position(|&c| c == at).unwrap_or(0) + 1 + rng.below(4))
                .min(cuts.len() - 1)];
            s.replace_range(at..end, "");
        }
        _ => {
            let lines: Vec<&str> = s.split('\n').collect();
            let line = lines[rng.below(lines.len())].to_owned();
            s.insert_str(at, &format!("\n{line}\n"));
        }
    }
}

struct XorShift(u64);

impl XorShift {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

fn replay_reference(payload: &Value) -> Value {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/differential/record.ts");
    let mut child = Command::new("bun")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("bun runs record.ts");
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(payload.to_string().as_bytes())
        .expect("record.ts reads its input");
    let output = child.wait_with_output().expect("record.ts finishes");
    assert!(output.status.success(), "record.ts failed");
    serde_json::from_slice(&output.stdout).expect("record.ts writes JSON")
}

/// The first path where the two disagree; numbers compare as doubles, since
/// JSON has no `-0` to tell apart.
fn first_difference(got: &Value, want: &Value, at: String) -> Option<String> {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) if a.as_f64() == b.as_f64() => None,
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{at}: got {got}, want {want}"));
            }
            a.iter()
                .zip(b)
                .enumerate()
                .find_map(|(i, (x, y))| first_difference(x, y, format!("{at}[{i}]")))
        }
        (Value::Object(a), Value::Object(b)) => {
            let keys = a.keys().chain(b.keys().filter(|k| !a.contains_key(*k)));
            keys.into_iter().find_map(|k| {
                let (x, y) = (
                    a.get(k).unwrap_or(&Value::Null),
                    b.get(k).unwrap_or(&Value::Null),
                );
                first_difference(x, y, format!("{at}.{k}"))
            })
        }
        _ if got == want => None,
        _ => Some(format!("{at}: got {got}, want {want}")),
    }
}
