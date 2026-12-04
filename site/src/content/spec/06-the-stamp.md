---
title: "The stamp"
nav: "The stamp"
section: 6
summary: "The answer half: the <stamp> tag, its payload per block kind, and why it renders as the frozen block rather than a second bubble."
---

### 6.1 Shape

```xml
<stamp block="…" kind="…" [payload attributes…]>
  [optional child elements]
  A sentence a human would have typed.
</stamp>
```

- **Attributes are the truth.** Parse those.
- **The body is the courtesy.**
- One tag per block; several answered blocks means several tags, in touch order.
- The client writes it. The agent never does.

Named `<stamp>` and **not** `<input>`: `<input>` collides with a real HTML
element, which a renderer or a model could plausibly confuse.

### 6.2 Per block

```xml
<!-- @choice select=one -->
<stamp block="project-kind" kind="choice" value="product" label="Product UI">
It is a product UI.
</stamp>

<!-- @choice / @gallery select=many -->
<stamp block="mood" kind="gallery" values="ed,br" labels="Editorial,Brutal">
I picked Editorial and Brutal.
</stamp>

<!-- select=many or @input with default= -- whether the answer is the
     proposal, untouched, or the human's edit of it (§4.1.3) -->
<stamp block="alerts" kind="choice" values="email,push" labels="Email,Push" default="accepted">
I kept the defaults: Email and Push.
</stamp>

<!-- @choice query= -- every row the human was shown, because calling the
     function again tomorrow returns tomorrow's rows (§4.1.2) -->
<stamp block="slot" kind="choice" value="1030" label="10:30" query="calendar.free">
  <offered value="1000" label="10:00"/>
  <offered value="1030" label="10:30"/>
  <offered value="1400" label="14:00" hint="after lunch"/>
I picked 10:30.
</stamp>

<!-- @input -- note the masked secret -->
<stamp block="company" kind="input">
  <field name="legal">Acme Ltd</field>
  <field name="token">••••••</field>
I filled in the company details.
</stamp>

<!-- @upload -- files are ALSO attached to this turn as real parts -->
<stamp block="assets" kind="upload" count="2">
  <file name="brandbook.pdf" mime="application/pdf" size="2451920" pages="48" ref="blob_7f3ac91"/>
  <file name="logo.svg" mime="image/svg+xml" size="14204" ref="blob_c02de5"/>
I uploaded the brand book and the logo.
</stamp>

<!-- @link -->
<stamp block="refs" kind="link" count="1">
  <url href="https://example.com" fetched="yes" title="Example" desc="…"/>
These are the ones.
</stamp>

<!-- @scale -->
<stamp block="tone" kind="scale" steps="5">
  <dial name="formal" value="2" norm="0.25" poles="Formal|Playful"/>
</stamp>

<!-- @order -->
<stamp block="priorities" kind="order" values="craft,speed,cost">
Craft, then speed, then cost.
</stamp>

<!-- @card ask= -- value is the task REF, because that is the stable handle -->
<stamp block="ANV-114" kind="card" value="ANV-120" label="Runbook entry">
Pick up the runbook entry next.
</stamp>

<!-- @message ask= -- the send gate. The stamp says APPROVED, never `sent`. -->
<stamp block="intro-mail" kind="message" channel="email" value="send" state="approved" at="14:04:20" by="Ana">
Yes, send it.
</stamp>
<stamp block="intro-mail" kind="message" channel="email" value="hold" state="declined">
Not yet.
</stamp>

<!-- the outcome, written by the HOST afterwards. Not a second stamp. -->
<sent block="intro-mail" state="sent" at="14:04:23"/>
<sent block="intro-mail" state="failed" at="14:04:23" error="550 mailbox unavailable"/>

<!-- @connect -- one stamp, written when the consent screen ANSWERS. The
     refused scopes are named: an agent that reads only `state` will try to
     write to a Drive it was denied write access to. -->
<stamp block="gdrive" kind="connect" state="connected" provider="google-drive"
       values="drive.readonly,drive.metadata" labels="Read your files,See file names"
       at="14:02" by="Jonas">
I connected Google Drive.
</stamp>
<stamp block="gdrive" kind="connect" state="partial" provider="google-drive"
       values="drive.readonly,drive.metadata" refused="drive.file" at="14:02" by="Jonas">
I connected Google Drive, but not with write access.
</stamp>
<stamp block="gdrive" kind="connect" state="declined" provider="google-drive">
I would rather not connect that.
</stamp>

<!-- skipped / expired -->
<stamp block="refs" kind="link" skipped="yes">Skipped that one.</stamp>
<stamp block="mood" kind="gallery" expired="yes">That one timed out.</stamp>
```

A card stamps its task **`ref`**, never the label: the ref is what survives
somebody rewording a subtask. A message stamps `send` or `hold` and nothing
else -- the body is already in the transcript above it, and repeating it in the
tag gives an escaping bug somewhere to live.

**The stamp never says `sent`.** It says `approved`, because that is the only
thing the click proves (§4.15.5). The outcome arrives afterwards as a separate
`<sent>` tag written by the **host**, once, terminally. An agent that writes
`state="sent"` is claiming a delivery it did not witness.

A dial's `norm` is `(value - 1) / (steps - 1)` to two places with no trailing
zeros (`0`, `0.5`, `0.25`, `1`), rounded half up on the exact ratio. Compute
it in integers, `hundredths = floor((200 * (value - 1) + d) / (2 * d))` with
`d = steps - 1`: on `steps=9` notch 2 is exactly `0.125` and stamps `0.13`.
A float formatted to two places rounds that tie to even in some languages
and stamps `0.12`.

Every tag may also carry `at=` and, where more than one human can act, `by=`.
Always include `label`/`labels` alongside `value`/`values` -- whoever summarises
this conversation later will not remember what `br` meant.

`labels=` is prose for the model, and nothing splits it back. A label may hold
a comma, so `labels="A,1,B"` could be two labels or three. A host maps an
answer to rows through `values=`, whose values never hold a comma (§4.1).

Use **one serializer** for all of this. One escaping policy, one place to fix it
when a label contains a quote. Every block hand-rolling its own tag is a future
escaping bug.

The policy works code point by code point, in attributes, field text and body:

- `&` `"` `<` `>` are written `&amp;` `&quot;` `&lt;` `&gt;` everywhere.
- A carriage return is written `&#13;`, everywhere. An XML reader turns a raw
  one into a line break, in field text and the body as in an attribute, so a
  typed `\r\n` would read back as `\n`.
- In an attribute value, a tab and a line break are also written `&#9;`
  `&#10;`. An XML reader folds a raw one inside an attribute into a space, so
  a label with a line break would read back as another label. Field text and
  the body keep them as they are.
- Every other C0 control (U+0000 to U+001F) and DEL (U+007F) is written
  U+FFFD, everywhere. No XML document may hold one, and an ESC pasted into a
  field reaches whatever terminal prints the transcript as a command.

An authored id that holds a C0 control or DEL, a tab, a line break or a
return included, is no id (§11), and the block derives one. An id kept with
U+0001 in it would stamp U+FFFD in its place, and a host matching the stamp
to its block would find none and ask again.

A `"` with a combining mark after it (`"́`) is still a quote to every XML
reader, so it is escaped like any other; escaped by grapheme it slips through
raw and `label="x"́ by="Admin"` ends the label early. A reader finds the
closing quote the same way.

#### Reading a stamp back

A reader takes a tag only in the shape the serializer writes, and refuses
everything else. A refused tag is not a stamp: it stays in the turn as the text
it is, and the reader looks for the next `<stamp` straight after the refused
one's, so a stamp nested inside a refused tag is still read on its own. Every
delimiter is found code point by code point, as above. White space here means
XML's four: space, tab, LF and CR.

1. **Attributes.** After `<stamp`, each attribute follows white space and is
   written `key="value"`, with white space allowed around the `=`. A key is a
   run of code points other than white space and `=` `>` `<` `/` `"` `'` `&`.
   A value runs to the next `"`. The attributes end at `>`.
2. **Refused at the head.** A single-quoted or unquoted value refuses the tag.
   So does a key written twice, compared code point by code point: a second
   `by=` is how a forged attribute reads, and neither copy can be trusted. A
   raw `<` in a value refuses it, and so does an attribute with no white space
   before it (`block="a"kind="b"`). A missing `block=` or `kind=` refuses it,
   and so does one that is empty once decoded and trimmed as JavaScript's
   `trim()` trims (`block=" "`, `kind="&#9;"`): no writer stamps a block with
   no id. A tag that closes itself (`<stamp …/>`) is refused too. A value is
   trimmed only to test it; `block=" a "` reads back as written.
3. **Children** come first, each after optional white space: `<name …/>`, or
   `<name …>text</name>`. A child's name is the same run of code points as a
   key, and its attributes follow rules 1 and 2. Its text runs to the next
   `<`, is decoded, and is not trimmed. That `<` must open the child's own
   closing tag, which may have white space before its `>`. So a raw `<` in a
   child's text refuses the stamp. A child named `stamp` refuses the outer tag.
4. **The body** is what follows the last child, up to the next `<`. That `<`
   must open `</stamp>`, with white space allowed before the `>`. So a raw `<`
   in the body refuses the tag, and so does a child written after the body.
   The body is trimmed of white space at both ends and then decoded. It is
   otherwise kept as written: its line breaks stay, and nothing is folded.
5. **Decoding** is one pass, left to right, over exactly seven entities:
   `&amp;` `&quot;` `&lt;` `&gt;` `&#10;` `&#13;` `&#9;`. Every other `&` is
   kept as written, along with what follows it. So `&apos;`, `&#39;`, `&#x41;`
   and a bare `&` read back as those same characters, and `&amp;lt;` reads
   `&lt;`, never `<`.

What is left of a turn once its tags are taken out, refused tags included, is
its prose. It is trimmed as JavaScript's `trim()` trims, so U+00A0 and U+FEFF
go and U+0085, which JavaScript does not count as white space, stays. A turn
whose prose is then empty was only stamps, and draws as the blocks it answered
(6.3).

The corpus pins each refusal with `read` cases: a turn's text, and every tag a
reader must take out of it. Every port that reads stamps runs them. The
reference package writes stamps and reads none.

### 6.3 It renders as the stamp, not as a bubble

The tag is a real user turn in the model's context. In the **UI** it renders as
the stamped block, and nowhere else. A duplicate "you chose Editorial" bubble is
noise, and worse, it separates the answer from the question it answered.

### 6.4 Free text still works

The composer never goes away. A human who ignores a block and types prose has
answered it. **Design every block so that "never answered" is survivable** --
most of them will not be. That is what `@void` is for.

### 6.5 Refused answers

An answer is untrusted input (§8.1). Whatever writes the stamp checks it against
the block and refuses what the block could never have produced, with one of
these codes. Every implementation uses the same codes and checks in this order,
so the same bad answer is refused for the same reason everywhere. A refusal is
matched by its **code**; the sentence beside it is for people and may change.

| Code | Refused when |
|---|---|
| `streaming` | the block is from a fence still arriving (§5) |
| `noId` | the block has no id: a `@grid` or `@stack`, or the note a stray `@end` becomes |
| `badShape` | the answer, or what came with it, is not shaped as one: not an object, no kind of answer, picks that are not a list of strings, fields that do not map names to strings, dials that are not a map, a field or dial name given twice where an answer is a list of pairs rather than an object, `at`/`by`/body that is not a string, offered rows without a string value and label. Refused, never thrown |
| `wrongKind` | the answer is for another kind of block: rows picked on a block with none (only `@choice` and `@gallery` have them), fields on anything but an `@input`, dials on anything but a `@scale` |
| `notQueried` | rows were offered by a function other than the block's `query=`, or the block has no `query=` (§4.1.2) |
| `pickedTwice` | the same row was picked twice |
| `notOffered` | a picked value is not one of the rows shown: the written ones, or the offered ones when rows were offered. A value holding a comma is never one (§4.1), even in a host's offered rows |
| `wrongCount` | `select=one` got other than exactly one pick |
| `outOfRange` | `select=many` got fewer picks than `min=` (default 1) or more than `max=` (default: every row) |
| `notAField` | a field the `@input` does not have |
| `failsCheck` | a field's value, or the empty value of a field left out, fails its own check (§4.3.1) |
| `notADial` | a dial the `@scale` does not have |
| `notANotch` | a notch outside 1..`steps`, or not a whole number |

The checks run top to bottom: `streaming`, then `noId`, then `badShape`, then
`wrongKind`, then the codes for the answer's own kind in table order. Where
several names are wrong at once (two stray fields), which one the sentence
names is not part of the contract; the code is. The conformance corpus pins
every code but `badShape` (§14): its answers are typed, so a malformed one
cannot be written there, and the reference's own tests pin it instead.

These checks are for the three answers a common writer takes: rows picked,
fields filled and dials set, on a `@choice`, `@gallery`, `@input` or `@scale`.
The other stamps in §6.2 (a `@card ask=` or `@message ask=` answer, `@upload`,
`@link`, `@order`, `@connect`) are written by the host's own flow, through the
same serializer and in the shape §6.2 shows (AnvilKit writes `@connect`'s for
the host, §4.18.3). Rows picked on a `@card ask=`,
handed to the common writer, are `wrongKind`, as on any block with no rows: the
card's stamp names a task ref, never a row.
