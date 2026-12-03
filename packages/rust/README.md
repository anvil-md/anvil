# anvil-md

ANVIL in Rust: the parser and the stamp. Zero dependencies, no `unsafe`, MSRV 1.95.

```rust
use anvil_md::{Answer, Fence, StampOptions, parse};

let doc = parse(fence_body, Fence::Partial);   // still streaming: draw, do not answer
for block in &doc.blocks {
    for warning in &block.warnings { /* never ignore these */ }
}

let doc = parse(fence_body, Fence::Complete);  // the closing ~~~ arrived
let stamp = doc.blocks[0].stamp(&Answer::Pick(vec!["prod".into()]), &StampOptions::new())?;
send(stamp.to_xml());                           // the one serializer (SPEC 6.2)
```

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
| Totality: no panic on any prefix of any source, partial and complete | 126 / 126 |
| Block model: every `blocks` key | 87 / 87 |
| Layout: `tree`, `topLevelKinds`, `maxDepth` | 4 / 4 |
| Clean parse: `warnings` exactly | 38 / 38 |
| Required warnings: `warningsContain` | 39 / 39 |
| Derived ids: `sameDerivedIdAs` | 1 / 1 |
| HTML: `htmlContains`, `htmlExcludes`, `htmlCount` | not run (55 cases) |

Every key the reference runner reads is asserted, the task, progress, flow
and domain keys included. A key the runner does not know fails its case, so
the corpus cannot grow a key that this table silently skips; a self-test
proves the runner fails a wrong expectation. The `html*` keys are a
renderer's contract (SPEC §9) and this crate draws nothing.

The corpus cuts prefixes on UTF-16 units. A Rust string cannot hold half a
surrogate pair, so here a prefix is cut on every character boundary.

## Beyond the corpus

| Suite | What it pins | Runs |
|---|---|---|
| `tests/stamp/` | Every test in the reference's `stamp.test.ts`: SPEC 6.2's literals, `default=` verdicts, offered rows, refusals; and what this crate refuses beyond it | 29 tests, `cargo test` |
| `tests/totality.rs` | The reference's `FIXTURES`, `HOSTILE` and `HUGE` inputs, every prefix; a 200k-row chart, a 20k-edge flow, 10k nested grids, each shape that was once quadratic, a 40k-name answer | 7 tests, `cargo test` |
| `tests/api.rs` | What a block id's equality means, how a doc is walked, and that what the crate returns as `impl Trait` is `Send + Sync` | 3 tests, `cargo test` |
| `tests/differential/` | Record and replay against the reference itself, field by field | needs `bun`, see below |

### The differential test

```sh
cargo test --test differential -- --ignored --nocapture
```

`tests/differential/record.ts` runs the TypeScript reference on a list of
sources and writes every field of every block, every derived value
(progress, domain, deltas, flow layout, a11y, live source, recommended,
defaults), each field's verdict on sixteen probe values, the three
allowlists on every text a row carries, and thirteen stamp attempts per
block. The Rust test builds the same record from this crate and
compares the two. The sources: every corpus case, every input in the
reference's `parse.test.ts`, every prefix of each, and seeded mutations that
splice in the characters JavaScript and Rust read differently (U+2028,
U+FEFF, U+0085, the Kelvin sign, an astral emoji, a lone `\r`).

The default run compares 18,286 sources. A deeper run
(`ANVIL_DIFF_MUTANTS=1000 ANVIL_DIFF_SEED=987654321`) compared 261,310 with no
difference beyond the first two below, which it undoes, and the fifth, which
it checks as described there; no source it compares reaches the third or the
fourth.

### Where this crate is deliberately not the reference

1. A header's `__proto__=` is an attribute here. The reference assigns it to
   a plain object, where it hits the prototype setter and vanishes, a silent
   drop SPEC §11 forbids.
2. A layout container's `holds blocks, not "X" rows` warning quotes the
   line's first character. The reference quotes its first UTF-16 unit, half
   of an astral character.
3. A @flow block keeps at most 1600 edges in `Block::edges`, and past the
   first forty segments of a chain row only as many as 1 MiB of copied labels
   allows. Every edge still counts in the "edges is past" and "nodes is past"
   warnings, but `flow()` lays out only the kept ones. A chain shares one
   label, which the reference holds as one string; copied into every segment
   it was an allocation quadratic in the line's length (`- 0->1->…->9999 |`
   a 40 KB label took 400 MB). No input under those limits differs.
4. Rows handed to `StampOptions::offered` are refused
   (`Refusal::NotQueried`) unless the block's live `query=` calls the
   function named with them. The reference stamps them on any @choice or
   @gallery, writing a `query=` into the record that the agent never wrote.
   The differential test offers no rows, so it never reaches this.
5. A block parsed from a `Fence::Partial` doc refuses every answer
   (`Refusal::Streaming`): one answered before its last row arrived is a
   question nobody finished reading (SPEC §5). The reference leaves that to
   the renderer and stamps it. The differential test checks that every
   partial prefix refuses, and compares its stamps by parsing the same text
   as a closed fence.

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

This directory has no `package.json`, so the root `packages/*` bun workspace
glob passes over it.
