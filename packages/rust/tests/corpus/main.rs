//! The conformance corpus (`packages/conformance/corpus.json`), run against
//! this crate the way `packages/conformance/src/run.test.ts` runs it against
//! the reference parser.
//!
//! Every key the reference runner reads is read here, and a key this runner
//! does not know fails the case: a corpus that grows a key must not go green
//! here by being ignored. The `html*` keys are a renderer's contract (§9) and
//! this crate draws nothing; they are counted and reported, never asserted.
//!
//! `cargo test --test corpus -- --nocapture` prints the table in the README.

mod block;
#[path = "../common/corpus.rs"]
mod common;
mod guard;
mod read;
mod stamp;

use std::panic;

use anvil_md::{Block, Doc, Fence, parse};
use serde_json::{Map, Value};

use self::block::{check_block, compare, id_of, strings};
use self::read::check_read;
use self::stamp::check_stamp;

const CATEGORIES: [&str; 8] = [
    "Totality: no panic on any prefix of any source, partial and complete",
    "Block model: every `blocks` key",
    "Layout: `tree`, `topLevelKinds`, `maxDepth`",
    "Clean parse: `warnings` exactly",
    "Required warnings: `warningsContain`",
    "Derived ids: `sameDerivedIdAs`",
    "Stamps: `stamp`, byte for byte, or the refusal's §6.5 code",
    "Reading stamps: `read`, every tag in a turn, in order, and its `prose`",
];
const TOTALITY: usize = 0;
const BLOCKS: usize = 1;
const LAYOUT: usize = 2;
const CLEAN: usize = 3;
const REQUIRED: usize = 4;
const SAME_ID: usize = 5;
const STAMP: usize = 6;
const READ: usize = 7;

const HTML_KEYS: [&str; 3] = ["htmlContains", "htmlExcludes", "htmlCount"];

/// The keys a case may carry beside `expect`.
const CASE_KEYS: [&str; 7] = [
    "id",
    "spec",
    "title",
    "source",
    "partial",
    "expect",
    "sameDerivedIdAs",
];

/// One case's result: per category, `None` when the case does not pin it,
/// else the mismatches found (empty means it passed).
type Verdicts = [Option<Vec<String>>; CATEGORIES.len()];

#[test]
fn the_corpus_passes() {
    let corpus = common::corpus();
    assert_eq!(
        corpus["version"], 1,
        "a corpus version this runner was not written for"
    );
    let cases = corpus["cases"].as_array().expect("cases is a list");

    let mut passed = [0_usize; CATEGORIES.len()];
    let mut total = [0_usize; CATEGORIES.len()];
    let mut html = 0;
    let mut failures = Vec::new();
    for case in cases {
        let case = case.as_object().expect("a case is an object");
        let id = case["id"].as_str().unwrap_or("?");
        if case["expect"]
            .as_object()
            .is_some_and(|e| HTML_KEYS.iter().any(|k| e.contains_key(*k)))
        {
            html += 1;
        }
        for (i, verdict) in run_case(case).into_iter().enumerate() {
            let Some(problems) = verdict else { continue };
            total[i] += 1;
            if problems.is_empty() {
                passed[i] += 1;
            }
            for problem in problems {
                failures.push(format!("{id} [{}]: {problem}", CATEGORIES[i]));
            }
        }
    }

    println!("| What the corpus checks | Passed |\n|---|---|");
    for (i, name) in CATEGORIES.iter().enumerate() {
        println!("| {name} | {} / {} |", passed[i], total[i]);
    }
    println!(
        "| HTML: `htmlContains`, `htmlExcludes`, `htmlCount` (a renderer's contract) | not run ({html} cases) |"
    );
    for failure in &failures {
        println!("FAIL {failure}");
    }
    assert!(
        failures.is_empty(),
        "{} corpus failures; run with --nocapture",
        failures.len()
    );
}

fn run_case(case: &Map<String, Value>) -> Verdicts {
    let mut verdicts: Verdicts = Default::default();
    let source = case["source"].as_str().unwrap_or_default();
    let fence = if case.get("partial") == Some(&Value::Bool(true)) {
        Fence::Partial
    } else {
        Fence::Complete
    };

    let mut prefixes = totality(source);
    for key in case.keys().filter(|k| !CASE_KEYS.contains(&k.as_str())) {
        prefixes.push(format!("unknown case key {key}"));
    }
    verdicts[TOTALITY] = Some(prefixes);

    let doc = parse(source, fence);
    let Some(expect) = case["expect"].as_object() else {
        verdicts[BLOCKS] = Some(vec!["no expect object".to_owned()]);
        return verdicts;
    };
    for (key, want) in expect {
        let slot = match key.as_str() {
            "blocks" => BLOCKS,
            "topLevelKinds" | "tree" | "maxDepth" => LAYOUT,
            "warnings" => CLEAN,
            "warningsContain" => REQUIRED,
            "neverThrows" => TOTALITY,
            "stamp" => {
                verdicts[STAMP] = Some(check_stamp(doc.blocks.first(), want));
                continue;
            }
            "read" => {
                verdicts[READ] = Some(check_read(want));
                continue;
            }
            k if HTML_KEYS.contains(&k) => continue,
            other => {
                verdicts[BLOCKS]
                    .get_or_insert_default()
                    .push(format!("unknown expect key {other}"));
                continue;
            }
        };
        let problems = verdicts[slot].get_or_insert_default();
        expectation(&doc, key, want, problems);
    }
    if let Some(other) = case.get("sameDerivedIdAs") {
        verdicts[SAME_ID] = Some(same_derived_id(&doc, other));
    }
    verdicts
}

/// `sameDerivedIdAs`: the other source derives at least one id this one does.
fn same_derived_id(doc: &Doc, other: &Value) -> Vec<String> {
    let theirs = parse(other.as_str().unwrap_or_default(), Fence::Complete);
    let derived = |doc: &Doc| -> Vec<String> {
        doc.blocks
            .iter()
            .filter_map(|b| {
                b.id.as_ref()
                    .filter(|id| id.is_derived())
                    .map(|id| id.as_str().to_owned())
            })
            .collect()
    };
    let (mine, theirs) = (derived(doc), derived(&theirs));
    if mine.iter().any(|id| theirs.contains(id)) {
        Vec::new()
    } else {
        vec![format!("derived ids drifted: {mine:?} vs {theirs:?}")]
    }
}

/// Every prefix, cut on a character boundary, parses without a panic. The
/// reference cuts on UTF-16 units; a Rust string cannot hold half a surrogate
/// pair, so a character boundary is every cut a Rust caller can make.
fn totality(source: &str) -> Vec<String> {
    let cuts = source.char_indices().map(|(i, _)| i).chain([source.len()]);
    let mut problems = Vec::new();
    for cut in cuts {
        let prefix = &source[..cut];
        for fence in [Fence::Partial, Fence::Complete] {
            if panic::catch_unwind(|| parse(prefix, fence)).is_err() {
                problems.push(format!("panicked on the prefix {prefix:?} ({fence:?})"));
            }
        }
    }
    problems
}

fn expectation(doc: &Doc, key: &str, want: &Value, problems: &mut Vec<String>) {
    match key {
        "blocks" => {
            for (i, want) in want.as_array().into_iter().flatten().enumerate() {
                let Some(block) = doc.blocks.get(i) else {
                    problems.push(format!("no block at index {i}"));
                    continue;
                };
                let want = want.as_object().cloned().unwrap_or_default();
                for problem in check_block(block, &want) {
                    problems.push(format!("block[{i}] {problem}"));
                }
            }
        }
        "topLevelKinds" => {
            let got: Vec<&str> = doc.blocks.iter().map(|b| b.kind.as_str()).collect();
            compare("top-level kinds", &strings(&got), want, problems);
        }
        "tree" => tree(doc, want, problems),
        "maxDepth" => {
            let deepest = depth(&doc.blocks, 0);
            if want.as_u64().is_none_or(|max| deepest as u64 > max) {
                problems.push(format!("nests {deepest} deep, past {want}"));
            }
        }
        "warnings" => {
            let all = warnings(doc);
            compare("warnings", &strings(&all), want, problems);
        }
        "warningsContain" => {
            let joined = warnings(doc).join(" · ");
            for needle in want.as_array().into_iter().flatten() {
                let needle = needle.as_str().unwrap_or_default();
                if !joined.contains(needle) {
                    problems.push(format!("no warning contains {needle:?}; got {joined:?}"));
                }
            }
        }
        "neverThrows" => {}
        other => problems.push(format!("unknown key {other}")),
    }
}

/// `tree`: each top-level block's kind, and the ids of its children.
fn tree(doc: &Doc, want: &Value, problems: &mut Vec<String>) {
    for (i, want) in want.as_array().into_iter().flatten().enumerate() {
        let Some(block) = doc.blocks.get(i) else {
            problems.push(format!("tree[{i}]: no block"));
            continue;
        };
        compare(
            &format!("tree[{i}] kind"),
            &Value::from(block.kind.as_str()),
            &want["kind"],
            problems,
        );
        let children: Vec<&str> = block.children.iter().map(id_of).collect();
        compare(
            &format!("tree[{i}] children"),
            &strings(&children),
            &want["children"],
            problems,
        );
    }
}

/// The reference's flatten order: a block, then its children.
fn warnings(doc: &Doc) -> Vec<&str> {
    fn walk<'d>(blocks: &'d [Block], out: &mut Vec<&'d str>) {
        for b in blocks {
            out.extend(b.warnings.iter().map(String::as_str));
            walk(&b.children, out);
        }
    }
    let mut out = Vec::new();
    walk(&doc.blocks, &mut out);
    out
}

fn depth(blocks: &[Block], at: usize) -> usize {
    blocks
        .iter()
        .filter(|b| !b.children.is_empty())
        .map(|b| depth(&b.children, at + 1))
        .fold(at, usize::max)
}
