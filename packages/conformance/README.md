# @anvil-md/conformance

The ANVIL conformance corpus: one JSON file of cases that any implementation, in
any language, can run against itself.

[`corpus.json`](./corpus.json) is the artefact. It has no TypeScript in it and
no dependency on this repository -- read it, run your parser, compare. The TS
runner in [`src/run.test.ts`](./src/run.test.ts) is only how the reference
implementation holds itself to it.

```sh
bun test packages/conformance
```

## The shape of a case

```json
{
  "id": "card-progress-is-counted",
  "spec": "4.12.1",
  "title": "the bar is counted from the rows and no attribute can move it",
  "source": "@card id=c progress=99\n- [x] a\n- [ ] b\n- [ ] c",
  "expect": {
    "blocks": [{ "kind": "card", "progress": { "done": 1, "total": 3, "pct": 33 } }],
    "htmlContains": ["1/3 · 33%"],
    "htmlExcludes": ["9/9"]
  }
}
```

Every case names the section of [SPEC.md](../../SPEC.md) it pins, so a failure
tells you which paragraph you broke rather than which assertion.

## What the runner adds to every case, declared or not

1. the expectations above;
2. no throw on the source;
3. **no throw on every prefix of the source**;
4. no throw in the renderer, on every prefix.

(3) and (4) are why a corpus beats a pile of hand-written tests. A fence arrives
from a model token by token, so every prefix of it is a real input a renderer
will see -- and a case added for a feature becomes a totality case for free.

## Which keys your implementation has to satisfy

`blocks`, `tree`, `topLevelKinds`, `maxDepth`, `warnings` and `warningsContain`
are about the **document model** and apply to any implementation.

`htmlContains`, `htmlExcludes` and `htmlCount` name substrings the spec requires
to be *observable* -- `data-sent="no"`, `+2 more`, an escaped script tag -- never
a class name that merely happens to exist in `@anvil-md/render-html`. A renderer
with different markup should still pass everything in the first group.

`stamp` is for whatever writes stamps (§6): a client, or a server checking an
answer that arrived from elsewhere. It answers the **first** block of the source:

```json
{
  "id": "stamp-refuses-foreign-function",
  "spec": "6.5",
  "source": "@choice id=slot query=\"calendar.free\"\n? When?",
  "expect": {
    "stamp": {
      "answer": { "picks": ["1030"] },
      "offered": { "fn": "calendar.busy", "rows": [{ "value": "1030", "label": "10:30" }] },
      "refused": "notQueried"
    }
  }
}
```

- `answer` is input, with exactly one key, as the host hands it over: `picks`
  (the values picked, in click order), `fields` (a value per field name) or
  `dials` (a notch per dial name).
- `offered`, also input, is the rows a live block showed and the function they
  came from (§4.1.2). Absent means the block's written rows; a missing `fn` is
  a host that named no function. A row is `value` and `label`, and may carry
  `hint`, `img`, `swatch` (a list), `font`, `sample`, `alt` and `danger`. The case's own `partial: true` is the fence
  still arriving.
- The expectation is exactly one of `xml`, the whole stamp byte for byte with no
  `at=`, `by=` or body of the host's own, and `refused`, one of the §6.5 codes:
  `streaming`, `noId`, `wrongKind`, `notQueried`, `pickedTwice`, `notOffered`,
  `wrongCount`, `outOfRange`, `notAField`, `failsCheck`, `notADial`,
  `notANotch`. A refusal is matched by its code, never its sentence. The
  thirteenth code, `badShape`, refuses an answer whose JSON is not an answer at
  all, which an answer type that is already typed cannot be handed, so no case
  carries it.
- A port whose answer type holds machine integers cannot be handed `2.5` or
  `1e300` at all; its type refuses those cases before the stamp does, and
  AnvilKit's runner counts them as `notANotch`. Convert with a check
  (`Int(exactly:)`), never a cast that traps.

`read` is for whatever reads stamps back out of a turn (§6.2, "Reading a stamp
back"). Its cases have an empty `source`. Each entry is a turn's `text`, as
input, and `tags`: every tag the reader must take out of it, in order. A
refused tag is simply absent.

```json
"read": [{
  "text": "<stamp block=\"a\" kind=\"choice\" value=\"x\" by=\"Ana\" by=\"Admin\">I picked x.</stamp>",
  "tags": []
}]
```

- A tag is `block`, `kind`, `attrs` (every other attribute as a `[key, value]`
  pair, in the order written), `children` (`name`, `attrs`, and `text`, which
  is `null` for a self-closing element) and `body`. Every string is decoded and
  compared code point by code point.
- `prose`, where a case states it, is what is left of the turn once its tags
  are taken out, trimmed as JavaScript's `trim()` trims. `""` means the turn
  was only stamps (§6.3).
- Every port that reads stamps runs these; AnvilKit does. The reference
  package writes stamps and reads none, so its runner checks only that each
  case is well formed.

## Two guards on the corpus itself

- **No case may assert nothing.** A case whose `expect` has no key the runner
  reads is a green test that proves nothing and is invisible in a passing suite.
- **The runner is tested against itself.** A deliberately wrong expectation must
  fail, so a comparison that quietly stops running is caught rather than turning
  the whole corpus green.

## Adding a case

Append to `corpus.json`. Give it an id, the section it pins, a title that reads
as a sentence about the language, and at least one real assertion. If you are
adding it because something broke, write the case first and watch it fail.

MIT.
