---
title: "Parser contract"
nav: "Parser contract"
section: 11
summary: "The parser is total. What every malformed input degrades to, and why derived ids must come from content."
---

The parser is **total**: it has no throw path. An LLM will eventually emit a
half-finished fence mid-stream, and a thrown parse error inside a page renderer
takes down far more than the block.

| Malformed input | Behaviour |
|---|---|
| unknown `@kind` | render as a warned `@note` (`tone=warn`) whose text starts with the header line as written, and read none of its attributes: an `id=` there is no id, so the id is derived. Warn naming the kind lowercased, `unknown block "@wormhole"`, or `unknown block "@?"` for a header that names none |
| unknown leading sigil | treat as prose, append to the prompt |
| a line with no block open (before any `@`, after an `@end`, under a flattened container) | implicit `@note`, placed where the next block lands |
| duplicate `id` in one doc | kept as written: the parser reads each block alone and never renames an id. `anvil-lint` reports it as an error (`no-duplicate-id`). A host keeps the first answer to an id (§7.3), so a later block reusing it shows that answer and cannot be answered |
| two `@input` fields with one name | the first is kept and every later one dropped, with one warning naming it: `more than one field is named "x"; only the first is drawn` |
| two `@scale` dials with one name | the first is kept and every later one dropped, with one warning naming it: `more than one dial is named "x"; only the first is drawn` |
| two `@choice`/`@gallery` rows with one value, written or returned by a `query=` function | the first is kept and every later one dropped, with one warning naming it: `more than one row answers to "a"; only the first is drawn` |
| a `@choice`/`@gallery` row whose value holds a comma (§4.1) | dropped before the repeat check, one warning per value: `option "a,b" is not drawn: a comma in a value reads as two picks`; returned by a `query=` function, `a row valued "a,b" was skipped: a comma in a value reads as two picks` |
| `-` option rows on a block that draws none (`@note`, `@input`, `@scale`, `@message`) | parsed, not drawn, warn once per block |
| `_` field rows on a block other than `@input`, `%` dial rows on a block other than `@scale` | parsed, not drawn, never checked for repeats, warn once per block: `_ rows are not drawn on @card`, `% rows are not drawn on @choice` |
| missing `id`, a bare `id`, `id=`, an id that is empty once trimmed (`id=" "`, trimmed as JavaScript's `trim()` trims), or an id that holds a C0 control (U+0000 to U+001F, a tab, a line break and a return included) or DEL (U+007F) anywhere | derive from content (see below). The block is stamped, and lint judges it, as one with no id. Most C0 controls stamp as U+FFFD (§6.2), so such an id would name no block. A C1 control (U+0080 to U+009F) is kept |
| unknown field type | fall back to `text`, warn |
| unclosed `~~~` | close at end of fence |
| unclosed fence (streaming) | render what parsed, mark `partial`, suppress interaction |
| `@gallery` row with no `img=` | placeholder for that row only |
| `> 12` options on a `@choice` or `@gallery` | render all of them plus a warning. **Never truncate.** |
| `steps=` on a `@scale`, a whole number outside 2-11 | clamp to the nearer bound (`steps=20` is 11; `steps=1`, `0` and `-3` are 2), write the resolved value back onto the attribute, and warn quoting what was written: `steps="20" is out of range 2..11, using 11` |
| `steps=` on a `@scale`, not a whole number (`2.5`, `lots`, a bare `steps`) | 5, written back, warn: `steps="2.5" is not a whole number, using 5` (a bare `steps` reads as `"true"`). On any other block `steps=` is neither resolved, written back nor warned about |
| `min=` or `max=` on a `@choice` or `@gallery` that is not a whole number (`2.5`, `lots`) | not used: the least is 1 and the most is every row shown. Warn: `min="2.5" is not a whole number, using 1`, `max="x" is not a whole number, using every row`. A whole number is an optional sign and ASCII digits, as `steps=` reads one |
| a dial default that is a whole number outside 1..steps | clamp to the nearer bound, warn naming the dial and both numbers: `dial "a" default 9 is out of range 1..5, using 5` |
| a dial default that is not a whole number | the middle notch, `ceil(steps / 2)`, warn: `dial "a" default "3.5" is not a whole number, using 3`. A dial with no default starts at the middle notch without a warning |
| non-string input | coerce, never throw |

Warnings are **surfaced in the rendered block**, not swallowed. An agent that
writes something the parser did not like should be able to see that.

### Derived ids

A block with no `id=` gets one derived from a hash of its kind and normalised
body. This must be **stable across re-renders and reloads**, so it can only
depend on content -- **never on array position**, in a list that streaming might
reorder. A positional id lands the stamp on the wrong block.

So two blocks with the same kind and body derive the same id. For two notes
that costs nothing. For two blocks that take an answer (`@choice`, `@gallery`,
`@input`, `@scale`) the second loses its answer, as it would to a repeated
authored id (§7.3), so `anvil-lint` reports it as `no-duplicate-id`. The fix
is an `id=` on each.
