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

| What the corpus checks (143 cases, 2026-12-03) | State |
|---|---|
| **Totality** -- no throw on every prefix of every source | **143 / 143** |
| **Block model** -- kinds, ids, derived ids, prompts, options, defaults, fields and their checks, dial names and values, `steps`, task states, refs and labels, chart data and deltas, flow edges, domain, a11y, live rows | **101 / 101** |
| **Layout** -- `topLevelKinds`, `tree`, `maxDepth` | **8 / 8** |
| **Warnings** -- `warningsContain` | **53 / 53** |
| **Warnings** -- the exact list (`warnings`) | **41 / 41** |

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

let read = AnvilStamp.read(humanTurnText)        // stamps back out of a turn
let transcript = AnvilTranscript(turns)          // first stamp per block wins
transcript.ledger["deploy"]?.stamp               // decided, frozen
transcript.ledger["deploy"]?.refused             // later ones, kept and inert
```

A stamp is refused, as the reference refuses it, with an `AnvilRefusal`: for a
block of a fence still streaming (`.streaming`, SPEC 5), for rows offered by
a function the block's `query=` does not call (`.notQueried`), for the same row
picked twice (`.pickedTwice`), and for a dial name the block lacks or a notch
off its track (`.notADial`, `.notANotch`, SPEC 8.1).

Tested against SPEC 6.2's own literals (`StampSerializerTests`). Derived ids
are the reference parser's, hash for hash (`DerivedIdTests`), because the id
is the `block=` another client's stamp will carry.

### What is not covered

The corpus's `html*` keys name substrings the reference renderer must emit.
They are a renderer's contract, not a parser's, and this package draws nothing.

Some `blocks` keys are NOT asserted yet: `taskMeta`, `taskDetails`,
`taskRollups`, `progress`, `meta`, `nodeIds`, `nodeStates`, `ranks` and
`backEdges` (AnvilKit has no flow layout to rank nodes with). The 101 / 101
above is 101 of the cases that pin a block model, judged on the keys listed in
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
