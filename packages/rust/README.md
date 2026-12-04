# anvil-md

ANVIL in Rust: the parser and the stamp. Zero dependencies, no `unsafe`, MSRV 1.95.

```rust
use anvil_md::{Answer, Fence, Kind, Refusal, StampOptions, parse, read_stamps};

fn main() -> Result<(), Refusal> {
    let fence_body = "@choice id=env\n? Deploy where?\n- prod | Production\n- stage | Staging";

    // Still streaming: draw what arrived, do not answer it.
    let doc = parse(&fence_body[..32], Fence::Partial);
    for block in &doc.blocks {
        for warning in &block.warnings {
            eprintln!("{warning}"); // never ignore these
        }
    }

    // The closing fence arrived and the human picked: the stamp goes back.
    let doc = parse(fence_body, Fence::Complete);
    let stamp = doc.blocks[0].stamp(&Answer::Pick(vec!["prod".into()]), &StampOptions::new())?;
    let user_turn = stamp.to_xml(); // the one serializer (SPEC 6.2)

    // And its one reader, on the agent's side.
    let tags = read_stamps(&user_turn);
    assert_eq!(tags[0].block(), "env");
    assert_eq!(tags[0].kind().parse::<Kind>(), Ok(Kind::Choice));
    Ok(())
}
```

A refusal says why in words for people and in a stable `code()` for code:
`RefusalCode::WrongCount.as_str()` is SPEC §6.5's `"wrongCount"`, the same in
every port. Match on the code, never on the sentence.

`parse` is total: it never fails and never panics, on any input and on every
prefix of any input, because a fence arrives token by token and every prefix
is a real input a renderer will see. A malformed line becomes something
drawable and a warning (SPEC §11).

A derived block id is the reference parser's, hash for hash (FNV-1a over the
UTF-16 units of the normalized body), because it is the `block=` another
client's stamp will carry.

## Status against the corpus

```sh
cargo test --test corpus -- --nocapture
```

| What the corpus checks | Passed |
|---|---|
| Totality: no panic on any prefix of any source, partial and complete | 271 / 271 |
| Block model: every `blocks` key | 149 / 149 |
| Layout: `tree`, `topLevelKinds`, `maxDepth` | 9 / 9 |
| Clean parse: `warnings` exactly | 98 / 98 |
| Required warnings: `warningsContain` | 53 / 53 |
| Derived ids: `sameDerivedIdAs` | 1 / 1 |
| Stamps: `stamp`, byte for byte, or the refusal's §6.5 code | 66 / 67 |
| Reading stamps: `read`, every tag in a turn, in order | 14 / 14 |
| HTML: `htmlContains`, `htmlExcludes`, `htmlCount` | not run (55 cases) |

The one stamp case that fails, `stamp-replaces-control-characters-in-a-typed-field`,
pins a raw return in field text, which this crate writes `&#13;` (under
"Ahead of the reference"). `ANVIL_CORPUS=<path to corpus.json>` runs the
same suites against another checkout's corpus.

Every key the reference runner reads is asserted, the task, progress, flow
and domain keys included. A stamp case answers the first block: its XML is
compared byte for byte, a refusal by its code. A fractional notch, which an
`i64` answer cannot hold, is sent as notch 0, which refuses at the same dial
with the same code (`notANotch`). A key the runner does not know fails its case, so
the corpus cannot grow a key that this table silently skips; a self-test
proves the runner fails a wrong expectation. The `html*` keys are a
renderer's contract (SPEC §9) and this crate draws nothing.

The corpus cuts prefixes on UTF-16 units. A Rust string cannot hold half a
surrogate pair, so here a prefix is cut on every character boundary.

## Beyond the corpus

| Suite | What it pins | Runs |
|---|---|---|
| `tests/stamp/` | Every test in the reference's `stamp.test.ts`: SPEC 6.2's literals, `default=` verdicts, offered rows, refusals and their codes; and what this crate refuses beyond it | 35 tests, `cargo test` |
| `tests/read.rs` | `read_stamps`: every stamp the corpus pins and a hostile one read back as written; every shape that is not a stamp skipped without hiding the next; a `block=` or `kind=` of white space refused; the body trimmed of XML's white space only; a return in field text and body read back; turns built to make a reader rescan | 9 tests, `cargo test` |
| `tests/totality.rs` | The reference's `FIXTURES`, `HOSTILE` and `HUGE` inputs, every prefix; a 200k-row chart, a 20k-edge flow, 10k nested grids, each shape that was once quadratic, a 40k-name answer | 8 tests, `cargo test` |
| `tests/api.rs` | What a block id's equality means, how a doc is walked, and that what the crate returns as `impl Trait` is `Send`, `Sync`, `UnwindSafe` and `RefUnwindSafe` | 3 tests, `cargo test` |
| `tests/scaling.rs` | That what a renderer reads per row stays one lookup however long the header: the same work at n and 4n, compared as a ratio | 1 test, `cargo test` |
| `tests/differential/` | Record and replay against the reference itself, field by field | needs `bun`, see below |

### The differential test

```sh
cargo test --test differential -- --ignored --nocapture
```

`tests/differential/record.ts` runs the TypeScript reference on a list of
sources and writes every field of every block, every derived value
(progress, domain, deltas, flow layout, a11y, live source, recommended,
defaults), each field's verdict on sixteen probe values, the three
allowlists on every text a row carries, and fourteen stamp attempts per
block, one of them with every control character a stamp writes specially in
each field, a refusal recorded by its code. The Rust test builds the same record
from this crate and compares the two. The sources: every corpus case, every input in the
reference's `parse.test.ts`, every prefix of each, and seeded mutations that
splice in the characters JavaScript and Rust read differently (U+2028,
U+FEFF, U+0085, the Kelvin sign, an astral emoji, a lone `\r`) and the ones
a stamp may not write raw (ESC, DEL).

The default run compares 28,888 sources, and a deeper one
(`ANVIL_DIFF_MUTANTS=300 ANVIL_DIFF_SEED=424242`) 137,632. None differ
beyond the return escaped in text under "Ahead of the reference", which the
test folds out of both records before it compares them again: 443 sources
in the default run and 5,398 in the deeper one differ by that alone.
`ANVIL_PARSER=<path to parser/src/index.ts>` replays another checkout's
reference instead of this one's, and `ANVIL_CORPUS` swaps the corpus.

### Where this crate is deliberately not the reference

A @flow block keeps at most 1600 edges in `Block::edges`, and past the first
forty segments of a chain row only as many as 1 MiB of copied labels allows.
Every edge still counts in the "edges is past" and "nodes is past" warnings,
and every node one names in `FlowLayout::dropped`, but `flow()` lays out only
the kept ones. A chain shares one label, which the reference holds as one
string; copied into every segment it was an allocation quadratic in the
line's length (`- 0->1->…->9999 |` a 40 KB label took 400 MB). No input under
those limits differs, and no source the differential test compares reaches
them.

### Ahead of the reference

Two rules here that SPEC and the corpus have not written down yet:

- The stamp writes a return as `&#13;` in field text and the body too, as
  it does in an attribute value: XML reads a raw one as a line feed. A tab
  and a line feed stay raw there.
- The stamp reader refuses a `block=` or `kind=` that is empty once
  trimmed, as it refuses an empty one. It names nothing, as an `id=` that
  is empty once trimmed is no id. The reference writes stamps and reads
  none.

`RefusalCode` lists all thirteen SPEC §6.5 codes, `badShape` among them,
which only a port that reads its answers from JSON refuses with: this
crate's `Answer` is typed and never earns it.

The model also says some things in Rust's terms rather than JavaScript's: a
block with no id (a layout container, a stray `@end`) has `id: None` rather
than `""`; an empty face cell (`img=`) is `None` rather than `""`; a scale
answer is an `i64`, so a fractional notch cannot be expressed rather than
being refused; a field's `min=` and `max=` are a typed `Bound` (a length,
a number or a date, each with the text it was read from) rather than a
string; a pick's `min=` and `max=` are `i64`, so a bound past
them saturates (`Refusal::TooFew { min: i64::MAX }` where the reference
writes `1e+21`) and still refuses what the reference refuses; and
`Refusal::Field` keeps the failed check as its error `source` instead of
repeating it in its own message.

## What is not here

Rendering, and the helpers only a renderer reads: message state and chrome,
card status, chart percentages and unit formatting, and gallery render modes
(SPEC §9). Those belong with a renderer. The SPEC §8.3 allowlists are here
(`safe_color`, `safe_font`, `safe_url`): a native host checking a live row a
function returned needs the same answer as a renderer.

## Consuming it

```toml
[dependencies]
anvil-md = "0.1"
```

A release of the crate is tagged `rust-v<version>`, the first `rust-v0.1.0`:
the bare version tags (`0.6.0`) belong to the TypeScript packages, which
version on their own.

`public-api.txt` is the crate's public API as `cargo public-api -s` lists
it, and CI (`.github/workflows/rust.yml`) fails when the two differ: a change
to the API changes that file in the same commit. Once a `rust-v` tag exists,
CI also runs `cargo semver-checks` against the latest one.
