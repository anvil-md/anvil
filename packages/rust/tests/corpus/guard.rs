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
