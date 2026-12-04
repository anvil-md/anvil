//! Guards the guard: if `check_block` stopped reading a key, a wrong
//! expectation would pass and the corpus would go quietly green.

use anvil_md::{Block, Fence, parse};
use serde_json::Value;

use crate::block::check_block;

fn first(source: &str) -> Block {
    parse(source, Fence::Complete).blocks.remove(0)
}

fn holds(block: &Block, want: Value) -> bool {
    check_block(block, want.as_object().expect("an object")).is_empty()
}

#[test]
fn the_runner_fails_a_wrong_task_or_chart_key() {
    use serde_json::json;

    let card = first("@card id=c\n- [x] a\n- [ ] b");
    assert!(holds(&card, json!({ "taskStates": ["done", "todo"] })));
    assert!(!holds(&card, json!({ "taskStates": ["todo", "todo"] })));
    assert!(!holds(&card, json!({ "progress": { "done": 9 } })));
    assert!(!holds(&card, json!({ "taskRollups": ["1/2", null] })));
    assert!(!holds(&card, json!({ "notAKey": 1 })));

    let chart = first("@chart id=c\n- a | 4\n- b | 9");
    assert!(holds(
        &chart,
        json!({ "dataValues": [4, 9], "domain": { "top": 9 } })
    ));
    assert!(!holds(&chart, json!({ "dataValues": [4, 8] })));
    assert!(!holds(&chart, json!({ "domain": { "floor": 4 } })));

    let stat = first("@chart id=s render=stat better=up\n- a | 12 | was=10");
    assert!(holds(
        &stat,
        json!({ "dataDeltas": [{ "diff": 2, "pct": 20, "tone": "good" }] })
    ));
    assert!(!holds(
        &stat,
        json!({ "dataDeltas": [{ "diff": 2, "pct": 20, "tone": "bad" }] })
    ));
}

#[test]
fn the_runner_fails_a_wrong_pick_or_verdict() {
    use serde_json::json;

    let pick = first("@choice id=p recommend=b\n- a | A\n- b | B");
    assert!(holds(&pick, json!({ "recommended": "b" })));
    assert!(!holds(&pick, json!({ "recommended": "" })));

    let preset = first("@choice id=p select=many default=b\n- a | A\n- b | B");
    assert!(holds(&preset, json!({ "defaults": ["b"] })));
    assert!(!holds(&preset, json!({ "defaults": [] })));

    let input = first("@input id=i\n_ n* | number | N | max=9");
    assert!(holds(
        &input,
        json!({ "verdicts": [{ "field": "n", "value": "10", "ok": false, "reason": "max" }] })
    ));
    assert!(!holds(
        &input,
        json!({ "verdicts": [{ "field": "n", "value": "10", "ok": true }] })
    ));
    assert!(!holds(
        &input,
        json!({ "verdicts": [{ "field": "n", "value": "", "ok": false, "reason": "max" }] })
    ));
}

#[test]
fn the_runner_fails_a_wrong_live_or_flow_key() {
    use serde_json::json;

    let live = first("@choice id=l query=\"a.b k=v\"\n- x | X");
    assert!(holds(
        &live,
        json!({ "liveFn": "a.b", "liveArgs": { "k": "v" } })
    ));
    assert!(!holds(&live, json!({ "liveFn": "" })));
    assert!(!holds(&live, json!({ "liveArgs": { "k": "w" } })));
    assert!(holds(
        &live,
        json!({ "liveRows": [{ "result": [{ "value": "a" }], "values": ["a"] }] })
    ));
    assert!(!holds(
        &live,
        json!({ "liveRows": [{ "result": [{ "value": "a" }], "values": [] }] })
    ));

    let flow = first("@flow id=f\n- a -> b\n- b -> a");
    assert!(holds(
        &flow,
        json!({ "nodeIds": ["a", "b"], "backEdges": ["b>a"] })
    ));
    assert!(!holds(&flow, json!({ "backEdges": [] })));
    assert!(!holds(&flow, json!({ "ranks": [["a", "b"]] })));
}

#[test]
fn the_runner_fails_a_wrong_dial_danger_or_steps_key() {
    use serde_json::json;

    let pick = first("@choice id=p\n- !a | A\n- b | B");
    assert!(holds(&pick, json!({ "optionDanger": [true, false] })));
    assert!(!holds(&pick, json!({ "optionDanger": [false, false] })));

    let scale = first("@scale id=s steps=20\n% a | Lo | Hi | 15\n% b | Lo | Hi");
    assert!(holds(
        &scale,
        json!({ "dialNames": ["a", "b"], "dialValues": [11, 6], "steps": 11 })
    ));
    assert!(!holds(&scale, json!({ "dialNames": ["a"] })));
    assert!(!holds(&scale, json!({ "dialValues": [11, 5] })));
    assert!(!holds(&scale, json!({ "steps": 5 })));
}

#[test]
fn the_runner_fails_a_wrong_stamp() {
    use serde_json::json;

    use crate::stamp::check_stamp;

    let one = first("@choice id=o\n- a | A\n- b | B");
    let stamped = |want: Value| check_stamp(Some(&one), &want).is_empty();
    let xml = "<stamp block=\"o\" kind=\"choice\" value=\"a\" label=\"A\">\nI picked A.\n</stamp>";
    assert!(stamped(json!({ "answer": { "picks": ["a"] }, "xml": xml })));
    assert!(!stamped(
        json!({ "answer": { "picks": ["b"] }, "xml": xml })
    ));
    assert!(stamped(
        json!({ "answer": { "picks": ["a", "b"] }, "refused": "wrongCount" })
    ));
    assert!(!stamped(
        json!({ "answer": { "picks": ["a", "b"] }, "refused": "notOffered" })
    ));
    assert!(!stamped(
        json!({ "answer": { "picks": ["a"] }, "refused": "wrongCount" })
    ));
    assert!(!stamped(
        json!({ "answer": { "picks": ["a"], "dials": {} }, "xml": xml })
    ));
    assert!(!stamped(json!({ "answer": { "picks": ["a"] } })));
    assert!(!stamped(
        json!({ "answer": { "picks": ["a"] }, "xml": xml, "refused": "noId" })
    ));
    assert!(!stamped(
        json!({ "answer": { "picks": ["a"] }, "xml": xml, "extra": 1 })
    ));
    assert!(!check_stamp(None, &json!({ "answer": { "picks": ["a"] }, "xml": xml })).is_empty());
}

#[test]
fn the_runner_fails_a_wrong_read() {
    use serde_json::json;

    use crate::read::check_read;

    let text = " Thanks.\n<stamp block=\"o\" kind=\"choice\">I picked A.</stamp>";
    let tag = json!({ "block": "o", "kind": "choice", "attrs": [], "children": [], "body": "I picked A." });
    let read = |entry: Value| check_read(&json!([entry])).is_empty();
    assert!(read(json!({ "text": text, "tags": [tag] })));
    assert!(read(
        json!({ "text": text, "tags": [tag], "prose": "Thanks." })
    ));
    assert!(!read(json!({ "text": text, "tags": [] })));
    assert!(!read(
        json!({ "text": text, "tags": [tag], "prose": " Thanks.\n" })
    ));
    assert!(!read(json!({ "text": text, "tags": [tag], "prose": "" })));
    assert!(!read(
        json!({ "text": text, "tags": [tag], "onlyStamps": false })
    ));
}
