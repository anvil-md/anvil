# Changelog

Every release of the `anvil-md` crate. It follows Semantic Versioning, and a
release is tagged `rust-v<version>`.

## 0.1.1 - unreleased

### Fixed

- An `id=` that holds a C0 control character (U+0000 to U+001F, a tab
  included) or DEL is no id: the block derives its id, as it does for
  `id=" "` (SPEC §11). Kept, it was the block's id while `Stamp::to_xml`
  wrote the character U+FFFD (§6.2), so `parse("@choice id=a\u{1}b\n- x | X",
  Fence::Complete)` gave the id `"a\u{1}b"` and `read_turn` read its stamp
  back as `block="a\u{fffd}b"`. A host that matches stamps to blocks by id
  found no answer and asked the block again after a resume or a compaction.
  A tab did round-trip (`&#9;`), so a stamp 0.1.0 wrote for an id holding a
  tab no longer names its block; every other such id never matched.

## 0.1.0 - 2026-12-04

The first release: the ANVIL parser and the stamp, a port of the reference
`@anvil-md/parser`, held to the conformance corpus.

### Added

- `parse`: a fence into a `Doc`. Total, never panics, on any input and every
  prefix of one; `Fence::Partial` marks a doc nobody may answer yet.
- `Block::stamp` and `Stamp::to_xml`: an answer checked against its block and
  written as SPEC §6's `<stamp>`, or a `Refusal` with SPEC §6.5's stable
  `RefusalCode`.
- `read_turn`: the stamps in a turn, read back with exactly the escaping
  the stamp writes, and the turn's prose, what is left once they are taken
  out (SPEC §6.2), and whether the turn was only stamps (§6.3).
- What a renderer derives from a block: progress, chart domain and deltas,
  flow layout, accessibility, live sources, `recommend=` and `default=`.
- The SPEC §8.3 allowlists: `safe_color`, `safe_font`, `safe_url`.
- `FromStr` on every closed set (`Kind`, `FieldType`, `TaskState`, `Shape`,
  `Better`, `Live`, `RefusalCode`), each the inverse of its `as_str`, failing
  with `UnknownName`.

### Not a stable interface

- `Block::warnings` is a `Vec<String>` of free text for people. Its wording
  may change in any release and carries no codes; match a refusal's
  `RefusalCode`, never a warning's words.
