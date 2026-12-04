# AnvilKit

ANVIL in Swift. Foundation only -- no SwiftUI, no UIKit, no AppKit. A parser has
no business knowing what a pixel is.

```swift
let document = AnvilParser.parse(source)
for block in document.blocks { ... }
for warning in document.warnings { ... }   // never ignore these
```

## Status against the corpus

Run it:

```sh
swift test
```

| What the corpus checks (277 cases, 2026-12-04) | State |
|---|---|
| **Totality** -- no throw on every prefix of every source | **277 / 277** |
| **Block model** -- kinds, ids, derived ids, prompts, options, defaults, fields and their checks, dial names and values, `steps`, task states, refs and labels, chart data and deltas, flow edges, domain, a11y, live rows | **151 / 151** |
| **Layout** -- `topLevelKinds`, `tree`, `maxDepth` | **9 / 9** |
| **Warnings** -- `warningsContain` | **53 / 53** |
| **Warnings** -- the exact list (`warnings`) | **100 / 100** |
| **Stamps** -- the exact XML, or the SPEC 6.5 refusal code (`stamp`) | **70 / 70** |
| **Reading stamps back** -- every tag taken out of a turn, and the prose left (`read`) | **18 / 18** |

`swift test` prints these counts from the corpus itself; the table is copied
from that output.

`AnvilParser.parse` has no throwing path at all, so totality is enforced by the
type system rather than by discipline. That is the rule CLAUDE.md cares about
most and it is met by construction.

## Stamps

The answer half of SPEC 6 and 7. The TypeScript parser writes the same stamps
(`stampAnswer` and `stampXml` in `@anvil-md/parser`, since 0.5.0) against the
same SPEC 6.2 literals. Reading stamps back out of a turn and keeping the first
one per block (`AnvilStamp.read`, `AnvilTranscript`) is this package's alone.

```swift
let document = AnvilParser.parse(source, partial: !fenceClosed)  // SPEC 5
let stamp = try AnvilAnswer.choice(option).stamp(for: block, at: .now, by: "Ana")
send(stamp.xml)                                  // the one serializer (6.2)

let read = AnvilStamp.read(humanTurnText)        // stamps back out of a turn (6.2)
let transcript = AnvilTranscript(turns)          // first stamp per block wins
transcript.ledger["deploy"]?.stamp               // decided, frozen
transcript.ledger["deploy"]?.refused             // later ones, kept and inert
```

Ids are compared as the reference compares them, scalar for scalar: `é` as one
scalar and as `e` plus a combining accent are two blocks, two turns, two rows.
Swift's `String` calls them one, so `folds`, `asked`, `ledger.entries` and a
state's picked rows are keyed by `AnvilKey`. A literal is a key
(`folds["h"]`); a `String` in hand is `AnvilKey(id)`.

A stamp is refused, as the reference refuses it, with an `AnvilRefusal`. Its
`code` is the SPEC 6.5 code, and the checks run in the same order:

| Case | Refused when |
|---|---|
| `.streaming` | the block is from a fence still arriving (SPEC 5) |
| `.noId` | the block has no id: a `@grid`, a `@stack`, the note a stray `@end` becomes |
| `.badShape` | the answer is not shaped as one: here, a `.connect` state other than `connected`, `partial` or `declined`, or a field or dial name given twice |
| `.wrongKind` | picks on a block with no rows, fields on anything but `@input`, dials on anything but `@scale` |
| `.notQueried` | offered rows came from a function other than the block's `query=`, or the block has none |
| `.pickedTwice` | the same row picked twice |
| `.notOffered` | a pick not among the rows shown |
| `.wrongCount` | `select=one` got other than one pick |
| `.outOfRange` | `select=many` got fewer than `min=` or more than `max=` |
| `.notAField` | a field the `@input` does not have |
| `.failsCheck` | a field value, or a left-out field's empty value, fails its check |
| `.notADial` | a dial the `@scale` does not have |
| `.notANotch` | a notch outside 1...`steps` (SPEC 8.1) |

Match a refusal on `code`; the description is for people and may change. The
corpus pins every code but `badShape` (`expect.stamp`), so the same bad answer
gets the same code from both ports; the corpus's answers are typed, so a
malformed one cannot be written there.

Tested against SPEC 6.2's own literals (`StampSerializerTests`). Derived ids
are the reference parser's, hash for hash (`DerivedIdTests`), because the id
is the `block=` another client's stamp will carry.

### What is not covered

The corpus's `html*` keys name substrings the reference renderer must emit.
They are a renderer's contract, not a parser's, and this package draws nothing.

Some `blocks` keys are NOT asserted yet: `taskMeta`, `taskDetails`,
`taskRollups`, `progress`, `meta`, `nodeIds`, `nodeStates`, `ranks` and
`backEdges` (AnvilKit has no flow layout to rank nodes with). The 115 / 115
above is 115 of the cases that pin a block model, judged on the keys listed in
its row -- not every key those cases pin. `derivedId` was in this list until
2026-09-23, and the ids were wrong the whole time it was. `tree`,
`topLevelKinds` and `maxDepth` were in it until 2026-12-03, while a flattened
container's `@end` closed its real parent here and the case written to catch
that stayed green. `taskStates`, `taskRefs`, `taskLabels` and the exact
`warnings` list left it the same day; meanwhile a card row with no box was an
option here and not a task.

Follow-up: a flow layout for AnvilKit (nodes resolved and ranked as the
reference's `flowGraph` does), so `nodeIds`, `nodeStates`, `ranks` and
`backEdges` can be asserted.

## Why `Package.swift` is at the repository root

SwiftPM resolves a git dependency by cloning the repo and reading
`Package.swift` **at the root**. There is no subdirectory option -- no path
component in the URL form. So a Swift package inside a polyglot repo either
lives at the root or lives in a separate repo.

It lives here because **the corpus is the oracle**. A separate repo would let
the two drift, and a corpus case added on Monday with a Swift parser that has
never seen it is exactly the failure the corpus exists to prevent. One repo, one
commit, one truth.

The sources are under `packages/swift/`, matching every other implementation.

## Consuming it

```swift
.package(url: "https://github.com/anvil-md/anvil.git", from: "0.1.0")
```

Working on both sides at once, without editing `Package.swift`:

```sh
swift package edit AnvilKit --path ../anvil-md
```

Never use a relative `.package(path:)` that escapes the consuming repo's root --
it resolves against whoever happens to have checked out what, and breaks every
clone that does not match your disk.
