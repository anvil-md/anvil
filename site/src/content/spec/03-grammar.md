---
title: "Grammar"
nav: "Grammar"
section: 3
summary: "Sigils, the line shapes, and why the in-block literal delimiter is ~~~ rather than a nested backtick fence."
---

Line-oriented, no lookahead. Leading whitespace is insignificant. Blocks are
flat; the only nesting is a layout container holding blocks, capped at two
deep (§4.14).

### 3.1 Sigils

| Sigil | Means | Appears in |
|---|---|---|
| `@` | block header: `@kind key=value key="quoted value"` | starts every block |
| `?` | the prompt, or a card's title, or a container's group label | all |
| `:` | subtext / help, rendered smaller under the prompt | all |
| `-` | an option row | `@choice` `@gallery` `@order` |
| `- [ ]` | a task row. The box is the state. | `@card` `@board` |
| `_` | a field row | `@input` |
| `%` | a scale row | `@scale` |
| `+` | the chip strip: `+ 5 pts \| high \| Sprint 24` | `@card` |
| `=` | a prefill row: `field=value` | `@example` |
| `>` | prose line (markdown), or the detail of the task row above it | `@note` `@card` |
| `#` | comment. Parsed, never rendered, never sent. | anywhere |
| `~~~` | literal fence, opens and closes a verbatim body | `@code` `@example` |

Two of those are the same sigil doing the same job in a second place, on
purpose. `-` is a row in a list either way, and the checkbox is what says the
row already has an answer. `>` is the sentence attached to the thing above it
either way. A second sigil for each would be two things to remember where the
language already had one.

A line beginning with none of the above is treated as prose and appended to the
current prompt. **This is deliberate**: an agent that forgets a sigil gets
slightly-wrong rendering, never a crash.

### 3.2 Shape

```ebnf
doc      = block+ ;
block    = header , line* ;
header   = "@" , kind , { ws , attr } , NL ;
attr     = key , [ "=" , ( bareword | quoted ) ] ;      (* bare attr = true *)
option   = "-" , [ "!" ] , value , { "|" , cell } , NL ;
cell     = label | hint | ( key , "=" , value ) ;       (* img= swatch= font= *)
field    = "_" , name , [ "*" ] , "|" , type , { "|" , cell } , NL ;
scale    = "%" , name , "|" , leftPole , "|" , rightPole , [ "|" , default ] , NL ;
task     = "-" , box , ref , [ "|" , label ] , [ "|" , meta ] , NL ;
box      = "[" , ( " " | "x" | "~" | "!" ) , "]" ;      (* "/" "-" alias "~"   *)
meta     = text | rollup ;
rollup   = digits , "/" , digits ;                      (* a child's own count *)
detail   = ">" , text , NL ;                            (* attaches to the task above *)
chips    = "+" , text , { "|" , text } , NL ;
layout   = ( "@grid" | "@stack" ) , { ws , attr } , NL , block* , [ "@end" , NL ] ;
literal  = "~~~" , NL , { any } , "~~~" , NL ;
```

The `kind` is the run of ASCII letters, digits and `_` straight after the `@`,
matched in any case: `@Choice` is a `@choice` and `@END` closes a layout. A
header with no such run (`@`, `@ choice`) names no kind (§11).

Attributes are read key by key, left to right. A key is an ASCII letter or `_`
followed by letters, digits, `_` and `-`. A value is `"double quoted"`,
`'single quoted'`, or the run of non-space after the `=`, so a tab separates
two attributes and `alt="a b"desc=c` is two. A quote that never closes quotes
nothing. `key=` with nothing after it is a bare `key`; only `key=""` is empty.
A key written twice keeps the later value.

A bare key is present and has no value. It is not the text `true`. An
attribute that takes text reads a bare key as no text: a bare `id` (or `id=`)
is no id, and neither is an id that is empty once trimmed (`id=" "`) or one
that holds a C0 control or DEL (§11), so the block derives its own and two of
them are two blocks; a
bare `default`, `query`, `alt` or `ask` names nothing. A switch such as
`decorative` reads a bare key as on. `query="true"` and `alt="true"` are the
text `true`. A warning that quotes a bare key quotes it as `true`
(`steps="true"`).

Pipes are the only column separator. Pad them for readability; the parser trims.
A literal pipe inside a label is `\|`. Trailing `key=value` cells are unordered,
so `| img=… | Editorial |` and `| Editorial | img=…` are equivalent. An empty
cell keeps its column: `- a | | a hint` has no label and a hint, never the hint
promoted to a label.

Every delimiter is one code point and is matched code point by code point. A
combining mark written after a sigil, `!`, `|`, `=`, `,`, a quote, a box's `]`
or an arrow's `>` belongs to the text that follows; it never hides the
delimiter. A source is cut into lines at `\n` alone (U+2028 and U+0085 break
no line), and "trim" and "whitespace" mean JavaScript's `\s`: U+FEFF is
whitespace and U+0085 is not.

Ids, row values, and field and dial names are compared the same way: code
point by code point, never normalised. `é` written as one code point and `e`
followed by U+0301 are two ids, two rows and two fields, and an answer names
exactly the one it spells.

### 3.3 Why `~~~` and not backticks

An ANVIL fence is itself delimited by ` ``` `. **A backtick fence cannot nest
inside a backtick fence** without asking the model to count backticks correctly,
which is exactly the sort of thing that breaks mid-stream.

`~~~` is the in-block literal delimiter for that reason, and it is why `@code`
is a necessary block rather than sugar: a code sample that belongs *inside* a
block has no other way in, and content outside the fence is not part of the
block -- so it is not part of the frozen record either.
