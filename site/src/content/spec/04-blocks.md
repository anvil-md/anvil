---
title: "Blocks"
nav: "Blocks"
section: 4
summary: "Every block in turn: attributes, the rows it accepts, and what it renders as, open and stamped. Including @card, @board, @message and the two layout containers."
---

Every ASK block shares these attributes:

| Attribute | Default | Meaning |
|---|---|---|
| `id` | derived (§8.2) | stable identity, and the `block=` in the stamp |
| `select` | `one` | `one` stamps on click. `many` gives checkboxes plus a submit. |
| `submit` | `"Confirm"` | button label |
| `icon` | per kind | override the block's icon |
| `min` `max` | -- | with `select=many`, bounds enforced before submit arms |
| `expires` | none | `30s` `15m` `2h`. Server-enforced (§7.5). |
| `optional` | off | a Skip affordance that still emits a stamp |
| `danger` | off | destructive framing plus a deliberate second click |
| `phrase` | -- | with `danger`: type this exact string to arm the button |
| `recommend` | -- | the one row the agent would pick. `@choice`, `@gallery`, an asking `@card`. Marked, never preselected (§4.1.1) |
| `default` | -- | rows that arrive checked, `default=a,b`. `select=many` only, or `bool` fields on `@input`; never a single-select. The stamp says `accepted` or `changed` (§4.1.3) |

### 4.1 `@choice`

```anvil
@choice id=project-kind
? What are we actually building?
: If it is more than one, pick the one that pays for the others.
- site    | Marketing site     | pages, no login
- product | Product UI         | accounts, state, real users
- !scrap  | Start from scratch | we bin the existing brand
```

Prefix a value with `!` to mark that single row destructive.

A value never holds a comma. A stamp lists picks with commas (`values="a,b"`),
so `- a,b` picked would read back as `a` and `b` picked. Such a row is not
drawn and is warned about (§11), a function's row with one is skipped
(§4.1.2), and a stamp refuses to pick one (`notOffered`, §6.5).

```
   ╭─ ? What are we actually building? ─────────────────────────╮
   │  If it is more than one, pick the one that pays for the    │
   │  others.                                                   │
   │                                                            │
   │    [1]  Marketing site      pages, no login                │
   │    [2]  Product UI          accounts, state, real users    │
   │    [3]  Start from scratch  we bin the existing brand      │
   ╰────────────────────────────────────────────────────────────╯
```

Stamped, at **exactly the same height** (§9.2):

```
   ╭─ ? What are we actually building? ─────────────────────────╮
   │  If it is more than one, pick the one that pays for the    │
   │  others.                                                   │
   │                                                            │
   │         Marketing site      pages, no login                │
   │    ✓    Product UI          accounts, state, real users    │
   │         Start from scratch  we bin the existing brand      │
   ╰──────────────────────── stamped · Ana · 14:02:11 ──────────╯
```

**Never collapse a stamped choice to one line.** The rejected rows are part of
the record: they show what the human was choosing *between*.

**4.1.1 `recommend=` marks a row. It never picks one.**

An agent that has an opinion should say which option it would take, because a
human asked to choose between three things they half understand deserves to
know which one the thing that wrote them believes in.

```anvil
@choice id=plan recommend=pro
? Which plan?
: Pro is the one with the shared inbox you asked about.
- basic | Basic | one seat, no inbox
- pro   | Pro   | adds the shared inbox
- team  | Team  | Pro plus SSO
```

```
   ╭─ ? Which plan? ─────────────────────────────────────────╮
   │  Pro is the one with the shared inbox you asked about.  │
   │                                                         │
   │    [1]  Basic   one seat, no inbox                      │
   │    [2]  Pro     adds the shared inbox     RECOMMENDED   │
   │    [3]  Team    Pro plus SSO                            │
   ╰─────────────────────────────────────────────────────────╯
```

It is an attribute rather than `(recommended)` typed into the label, and the
reason is the stamp. The label is what a stamp's `labels=` carries back to the
model, so `Pro (recommended)` in the row puts the agent's advice into the
human's answer. The record would then say the human picked the recommended plan,
and a human never said that.

Three rules hold it in its place:

- **It is one value.** `recommend=` names one row by its value -- a card row by
  its ref. An agent that recommends everything has recommended nothing.
- **It names a row the human can pick, or it marks nothing.** A value that
  matches no option is dropped whole and warned about, never matched to the
  nearest row. On an asking `@card` that means an **open** row (§4.12.4); a done
  or blocked row is refused. On a record, or on a block with no rows, it means
  nothing and says so.
- **It is marked, never selected.** No preselection, no focus, no fill, and it
  is not the only row that looks pressable. A single-select stamps on the click
  (§9.12), so a row that arrives already chosen is one keystroke from the agent
  answering its own question. The mark is a word, `recommended`, because a
  border colour alone says nothing to a screen reader.

The stamp does not repeat it. The fence that carried the recommendation is in
the same transcript as the answer, and the model reading the stamp wrote both.

**4.1.2 `query=` fills the rows from the host. The stamp keeps what was offered.**

Some answers only exist at answer time. The free slots on Friday, the contacts
that match a name, the builds that finished since lunch: an agent that writes
them into the fence is guessing, and a guess is stale by the time the human
reads it.

```anvil
@choice id=slot query="calendar.free date=2026-11-20 minutes=30"
? When on Friday?
: Both calendars are free at these times.
- morning   | Friday morning
- afternoon | Friday afternoon
```

```
   ╭─ ? When on Friday? ─────────────────────────────────────╮
   │  Both calendars are free at these times.                │
   │                                                         │
   │    [1]  10:00                                           │
   │    [2]  10:30                                           │
   │    [3]  14:00    after lunch                            │
   ╰─────────────────────────────────────────────────────────╯
```

`query=` names a function the **host** owns, `calendar.free`, and its
arguments as `key=value` words. Quote a value with `'…'` when it holds a space:
`query="contacts.find name='Ana B'"`. The host calls it once, when the fence
has closed and the block becomes answerable (§5), and the rows it returns
replace the written ones.

Five rules keep it inside the axiom:

- **It is a query.** A function a host exposes here reads availability,
  contacts, slots. It never books, sends, buys or writes. The only thing that
  happens in ANVIL is a stamp, and the attribute is called `query=` so nobody
  forgets that.
- **The model is not in the loop.** The host answers the call from its own
  registry. The agent never sees the call and is never asked to run anything,
  so §0 still holds: nothing reaches into the agent loop. A block cannot be used
  to run a tool behind the human's back, and a slow model cannot make a picker
  hang.
- **The written rows are the fallback.** A host without the function, a call
  that fails or takes too long, and a renderer that never heard of `query=` all
  show the `-` rows. A `query=` with no written rows is legal and warned about:
  on every other host it is a question with no answers.
- **What comes back is data, read field by field.** A JSON list of rows with
  `value`, `label`, `hint`, `img`, `swatch`, `font`, `sample`, `alt` and
  `danger`. Each is a string or a whole number, `swatch` a list of strings and
  `danger` a boolean. Every string is trimmed as JavaScript's `trim()` trims
  (§3.2): U+FEFF, U+2028 and U+3000 come off, U+0085 stays. A row with no
  value is skipped, a row whose value holds a
  comma is skipped (§4.1), a second row with the same
  value is skipped, and the allowlists of §8.3 apply as they do to written
  rows. Past twelve rows the host warns, like it would for written ones.
  `recommend=` is matched against the rows actually shown; when the function's
  rows do not hold that value, nothing is marked (§4.1.1).
- **The stamp records the offer.** Calling `calendar.free` tomorrow returns
  tomorrow's slots. A stamped block that called it again would show options the
  human never saw, and law IV (§7.1) says the rejected rows are part of the
  record. So the stamp carries every row the human was shown (§6.2), and a
  stamped block draws from those, never from a fresh call. A stamp with no
  `<offered>` rows means the written rows were shown.

A host that serves the call should keep what it returned, keyed by block id,
and refuse a stamp whose value was not among those rows (law II). Offered rows
are this block's own: a stamp is refused when its rows came from a function
other than the block's `query=`, or when the block has no `query=` at all
(`notQueried`, §6.5). Without that check, rows fetched for one block could be
stamped onto another.

Only `@choice` and `@gallery` take `query=`: they are the blocks whose rows are
picked. Anywhere else it is ignored and warned about.

**4.1.3 `default=` arrives checked. The stamp says whether it was taken.**

Some questions come with an answer the human only needs to confirm or adjust:
which alerts to keep, which files go in the release, which of the usual checks
to run. Making a human tick the same four boxes every time is friction, and an
agent that knows the usual answer should be able to propose it.

```anvil
@choice id=alerts select=many default=email,push submit="Keep these"
? Where should build alerts go?
: Email and push are what you used last time.
- email | Email | one per failed build
- push  | Push  | to your phone
- sms   | SMS   | costs a cent each
```

```
   ╭─ ? Where should build alerts go? ─────────────────────────╮
   │  Email and push are what you used last time.              │
   │                                                           │
   │    [x]  Email   one per failed build                      │
   │    [x]  Push    to your phone                             │
   │    [ ]  SMS     costs a cent each                         │
   │                                                           │
   │                                           [ Keep these ]  │
   ╰────────────────────────────────── open · 2 pre-checked ───╯
```

On an `@input` the same attribute names `bool` fields, which arrive switched on:
`@input id=prefs default=digest`.

Five rules hold it in its place:

- **Only where a submit button stands between the default and the stamp.**
  That means `select=many` rows on `@choice` and `@gallery`, and `bool` fields
  on `@input`. A single-select stamps on the click (§9.12), so a row that
  arrives picked is one keystroke from the agent answering its own question --
  the reason §4.1.1 marks a recommendation and never selects it, unchanged. On
  a single-select, on an asking `@card` and on every other block, `default=` is
  dropped and warned about. An agent with an opinion about a single choice
  says so with `recommend=`.
- **It names rows, or it checks nothing.** A comma list of row values, or of
  field names on an `@input`. Each one is checked the way `recommend=` is: a
  name that matches no row is dropped and warned about, never matched to the
  nearest, and the names that do match stay checked.
- **Two boxes are never pre-checked.** A `!` destructive row, because
  destruction has to be a deliberate pick and a ticked one goes out on an
  absent-minded Enter. And a required switch, because that is the consent box
  (§4.3.1): a consent box that arrives ticked is the agent consenting on the
  human's behalf. Both are dropped and warned about.
- **The defaults must be an answer the block takes.** A default set that breaks
  the block's own `min=` or `max=` cannot be submitted untouched, so it cannot
  be accepted either. The whole set is dropped, with a warning.
- **It is the starting state, and the footer says whose it is.** The rows are
  toggled on and the switches are on, exactly as if the human had set them, and
  unticking one is one click. An open block with boxes already filled in reads
  as one somebody answered, so the footer counts them: `open · 2 pre-checked`.

`values=` on its own would lie about the answer. A human who presses Confirm on
two boxes they never touched has accepted a proposal; the same two values from a
human who ticked each one are a choice. §4.1.1 will not let the record say a
human picked the recommended plan when a human never said that, and the same
reasoning rules here. So whenever a block arrived with anything checked, its
stamp carries one more attribute:

```xml
<stamp block="alerts" kind="choice" values="email,push" labels="Email,Push" default="accepted">
I kept the defaults: Email and Push.
</stamp>
<stamp block="alerts" kind="choice" values="email" labels="Email" default="changed">
I picked Email.
</stamp>
```

- `default="accepted"` -- the submitted rows, or switches, are exactly the ones
  that arrived checked. Read it as consent to a proposal. It makes no claim
  about what the human looked at on the way; it says the answer is the agent's
  suggestion, confirmed, and the courtesy sentence says the same.
- `default="changed"` -- a row was added or removed, or a switch flipped.
  `values=` is the answer, and the human's own.
- no `default=` -- nothing arrived checked, and the stamp is the ordinary one.

On an `@input` only the switches are compared, because typing a name is never
changing a default. A pre-set switch an answer leaves out keeps its default,
the way a dial left alone keeps its notch (§4.8).

**The marker is derived, never sent.** The server computes it from the block
and the submitted values, the same way it re-runs `checkField` (§4.3.1), so a
client cannot claim the human accepted something they edited (§8.1). Like
`recommend=`, the stamp does not repeat which rows were the defaults: the fence
that set them is in the same transcript, and the model reading the stamp wrote
both. What the fence cannot tell that model is whether the human touched them,
and that is the one thing the stamp adds.

With `query=` (§4.1.2) the defaults are matched against the rows actually
shown, as `recommend=` is. A default the function did not return arrives
unchecked, and when none of them arrive the stamp carries no marker.

### 4.2 `@gallery`

Same semantics as `@choice`, different renderer. `render=` picks the card body:

| `render` | Cell attribute | Card shows |
|---|---|---|
| `image` (default) | `img=<url>` | the image, 4:3, object-fit cover |
| `swatch` | `swatch=#a,#b,#c` | a colour strip |
| `type` | `font=<family>` `sample="Aa"` | the sample set in that family |
| `card` | -- | label and hint in a grid, no media |

```anvil
@gallery id=palette render=swatch select=one
? Which palette?
- ink  | Ink and paper | warm, printed | swatch=#111111,#f5f2ea,#c8452d
- volt | Volt          | loud, black   | swatch=#0a0a0a,#e6ff00,#8a8a8a
```

`img`, `swatch` and `font` land in `src` and `style` attributes, so they are
**allowlisted, not escaped** (§8.3). Fonts must be loaded before the card paints,
or the human judges the fallback face three times.

### 4.3 `@input`

```anvil
@input id=company submit="That's us"
? Tell me who you are
_ legal*  | text     | Legal name      | Acme Ltd
_ site    | url      | Current website | https://…
_ token   | secret   | API key
_ context | longtext | Anything I should know
```

Field row: `_ name[*] | type | Label | placeholder`. A trailing `*` on the name
means required. Label defaults to the name, title-cased.

| Type | Control |
|---|---|
| `text` | single-line input |
| `longtext` | textarea |
| `number` | numeric input |
| `bool` | a switch, off unless the block's `default=` names it (§4.1.3) |
| `secret` | **masked**; the value never reaches the transcript (§7.6) |
| `path` | monospace text input |
| `url` | url input; `http(s)://` and no whitespace |
| `date` | native date picker; `YYYY-MM-DD`, a day the calendar has |
| `email` | email keyboard; one `@`, a dot in the domain, no whitespace |

#### 4.3.1 Checks

A field row may say what its value has to look like before the block stamps:

```anvil
@input id=booking submit="Book it"
? Who is coming?
_ phone* | text   | Mobile | 0701234567 | pattern=\d{10} | error=Ten digits, no spaces
_ seats* | number | Seats  |            | min=1 | max=40
_ day    | date   | Day    |            | min=2026-11-01 | max=2026-11-30
_ mail   | email  | Email for the receipt
_ agree* | bool   | I accept the cancellation terms
```

Four trailing cells, unordered, like an option row's `img=`:

| Cell | On | Means |
|---|---|---|
| `min=` `max=` | text, longtext, path, secret, email, url | length, counted in **characters** (code points, so `😀` is one) |
| `min=` `max=` | number | the range, inclusive |
| `min=` `max=` | date | the range, as `YYYY-MM-DD` |
| `pattern=` | text, longtext, path, secret, email, url | the shape of the **whole** value |
| `error=` | any field with a check | what the human is told when a check fails |

On top of those, every type checks its own shape: a `number` is a plain
decimal (no exponent, no thousands separator), and `url`, `email` and `date`
are as in the table above. `*` keeps its meaning, except on a `bool`: a switch
always has a value, so a required one has to be switched **on**. That is the
consent box, and it is the only reason a required switch exists.

An empty optional field passes without running anything else. Holding a human
to the pattern of a field they were told they could skip is how a form tells
them they could not.

A check that cannot be satisfied is dropped, with a warning. `min=5 max=2` would
leave the submit button dead forever and the human unable to answer a question
the agent is waiting on. A missing check costs one bad value the server can
still refuse; an impossible one costs the conversation.

`pattern=` is a small regular expression dialect that runs the same way on every
host:

- literals, `.`, classes with ranges and negation, `\d \D \w \W \s \S` (ASCII
  `\d` and `\w`, as JavaScript means them), `\t \n \v \f \r \0`, `\xHH`,
  `\uHHHH`, `\u{H…}`, and a backslash before any syntax character;
- groups `( )` and `(?: )`, alternation, `* + ? {n} {n,} {n,m}` with bounds up to
  100, and `^` `$`, which change nothing because the match is anchored anyway;
- **not** lookaround, backreferences, named groups, `\b`, `\p{…}` or inline flags.
  A pattern that uses one is dropped with a warning that names it.

A pipe inside a pattern is written `\|`, as in a label, because the cell split
runs first: `pattern=yes\|no`. Every other backslash is the author's.

Matching must take time linear in the value. The pattern is agent-authored and
runs on the human's device and again on the server, and a backtracking engine
handed `(a+)+$` and sixty `a`s followed by a `b` does not come back. A
conformant implementation answers at once (corpus: `input-pattern-is-linear`).
The reference compiles the pattern to an NFA and simulates it, and so does the
Swift port. Handing `pattern=` to the platform's `RegExp` or
`NSRegularExpression` fails conformance twice over, because those two also
disagree with each other about what `\d` and `$` mean. A value longer than 4096
characters never matches.

The checks run twice. The host runs them to decide whether the submit button is
live, and the server runs the same function on the stamp before it accepts it,
because a stamp is untrusted input (§8.1) and a client that skipped its checks
is one HTTP request away. `checkField` in `@anvil-md/parser` is that function.

### 4.4 `@code`

The only way to put a verbatim literal *inside* a block.

```anvil
@code lang=ts label="The handler"
~~~
export function handle(x: string) {
  return x.trim()
}
~~~
```

`lang=` drives highlighting; unknown or absent renders plain, never throws. No
sigil parsing happens inside the literal. An unclosed `~~~` closes at end of
fence, so the parser stays total.

### 4.5 `@note`

```anvil
@note tone=warn
> Staging shares the production database. **Migrations you run there are real.**
```

`tone` is `info` (default), `warn`, `danger`. No id, no interaction, no stamp.

The body is **markdown**, with one carve-out: a `#` at the start of a line is a
comment (§3.1) and never reaches the body, so an ATX heading cannot be written
inside a note. Use `**bold**` for a lead-in, or a second note. The sigil is
older than the block and stripping it is the one thing that keeps `#` usable as
a comment anywhere in the language.

Two more constraints come with markdown: reuse a configuration that escapes raw
HTML (this is agent-authored text), and add a recursion depth guard, because a
note containing an ` ```anvil ` fence would otherwise re-enter the renderer
forever.

A note also carries its own parse warnings **inside** its tinted box. It has no
frame to hang them off, so a sibling warning would float naked in the page.

### 4.6 `@upload`

The one block that carries bytes.

```anvil
@upload id=assets accept="pdf,png,svg,zip" max=25mb multiple
? Send me anything you already have
: Logo files, a brand guide, screenshots. Ugly is fine.
```

**The rule that makes this useful instead of decorative:** an uploaded file must
be attached to the synthesised turn as a real attachment, in whatever form the
model transport already accepts. The stamp *names* it; the attachment *carries*
it. If a PDF arrives and the model cannot read it, the upload block is a lie.

Stamps on **submit**, not on drop (§7.4).

### 4.7 `@link`

```anvil
@link id=refs multiple submit="These are the ones"
? Anything out there you want this to feel like?
```

The host fetches a preview per URL and folds title and description into the
stamp, so the model gets the metadata **without spending a tool call**. A failed
fetch carries the bare URL and `fetched="no"` -- never block the human on someone
else's slow server. The fetcher takes arbitrary user URLs, so it needs the same
SSRF egress rules as any other server-side fetch.

### 4.8 `@scale`

```anvil
@scale id=tone steps=5
? Set the dials
% formal | Formal | Playful | 2
% dense  | Dense  | Airy    | 3
```

`% name | leftPole | rightPole | default`. `steps` (default 5, range 2-11) is the
notch count; the stamp reports both the notch and a normalised `0..1`, rounded
half up to two places (§6.2). `default`
is a whole number from 1 to `steps`; without one a dial starts at the middle
notch, `ceil(steps / 2)`. A whole number out of range is clamped and anything
else falls back, both with a warning (§11).

The poles are what the human reads; `name` is the machine key. Reads well when
poles differ, ambiguously when they repeat.

### 4.9 `@order`

```anvil
@order id=priorities
? Drag these into the order you would actually defend
- speed | Ship fast
- craft | Get it exactly right
```

Up/down buttons alongside the drag, always. **Drag-only ranking is an
accessibility failure** and is unusable on touch.

### 4.10 `@example`

A loaded gun for an ASK block.

```anvil
@example id=ex-typical for=company label="Roughly this much detail"
= legal=Northbound Tooling Ltd
= site=https://northbound.example
```

- `Use this` fills the target and **nothing else**. No submit, no stamp, no tag.
  The human still presses the target's own button.
- Targeting a `@choice`/`@gallery` pre-selects rows without stamping them.
- **An example dies with its target.** The moment the target stamps, every
  example pointing at it goes read-only and the button disappears. A live "Use
  this" next to a frozen block is a lie about what is possible.
- A `for=` matching nothing renders read-only with a parse warning, never
  silently dropped.

### 4.11 `@void`

```anvil
@void id=mood reason="you described it in words instead"
```

Renders the target struck-through and inert. **This is not an unstamp** -- a
voided block can never be answered, it just stops pretending it can be.

Emit it the moment the conversation overtakes an unanswered block. A stale live
widget three screens up is the single most annoying failure mode of inline UI.

### 4.12 `@card`

A work item: a story, an epic, a bug, a ticket. The single most common thing an
agent has to show a human while doing work, and the thing every chat surface
currently fakes with a bulleted list and a hand-typed percentage.

```anvil
@card id=ANV-114 type=story status=flight as=14:02
? Payment retry ladder
: Three attempts, 1m / 10m / 2h, then dead-letter.
+ 5 pts | high | Sprint 24 | epic ANV-100
- [x] ANV-115 | Retry scheduler      | Ana
- [x] ANV-116 | Backoff policy table | Ana
- [~] ANV-117 | Dead-letter queue    | Kit
> Kit · 2d in flight · 3 of 5 checks green. Needs the SQS policy
> from infra before this can merge. PR 482.
- [!] ANV-118 | Alerting hook        | blocked · ANV-117
- [ ] ANV-119 | Metrics
- [ ] ANV-120 | Runbook entry
- [ ] ANV-121 | Load test at 10x
```

```
   ╭─ ANV-114 · story ────────────────────────── ◐ in flight ──╮
   │  Payment retry ladder                                     │
   │  Three attempts, 1m / 10m / 2h, then dead-letter.         │
   │                                                           │
   │  ▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░░░░░░░░░░░░░░  2/7 · 29%        │
   │                                                           │
   │  ✓  ANV-115  Retry scheduler                        Ana   │
   │  ✓  ANV-116  Backoff policy table                   Ana   │
   │  ◐  ANV-117  Dead-letter queue                      Kit   │
   │  ✕  ANV-118  Alerting hook             blocked · ANV-117  │
   │  ○  ANV-119  Metrics                                      │
   │  ○  ANV-120  Runbook entry                                │
   │  ○  ANV-121  Load test at 10x                             │
   │                                                           │
   │  5 pts · high · Sprint 24 · epic ANV-100                  │
   ╰──────────────────────────── as of 14:02 · snapshot ───────╯
```

Every number in that picture is produced by the rows above it, and a test in
this repo re-derives them from `SPEC.md` on every run. The first draft of this
section printed `3/7 · 43%` over five rows with two done, which is exactly the
failure §4.12.1 goes on to argue is worth a whole block to prevent.

| Attribute | Meaning |
|---|---|
| `type` | free text, shown as a chip. `epic`, `bug` and `spike` also pick the icon. A host may give a type its own face (§4.12.5). |
| `status` | `todo` `flight` `done` `blocked`. Counted from the rows, and **the count wins** (§4.12.1). A card with no rows and no `status=` shows no state at all. |
| `href` | a link to the real ticket. The card's only outbound affordance. |
| `as` | the timestamp the data was read. The renderer supplies no clock of its own. |
| `ask` | turns the card into a question (§4.12.4) |

`?` is the title. `:` is one line of subtext. `>` written **before the first
task row** is card-level prose; the same sigil after a row is that row's detail
(§4.12.3), and the ordering is the only thing that distinguishes them. `+` is
the chip strip, one chip per cell; a leading `!` marks one urgent.

`href` is allowlisted to `http(s)` like every other agent-authored URL (§8.3),
and it does **not** make the card interactive: a link is navigation, not an
answer.

**4.12.1 The bar is counted, never authored.**

There is no `progress=`. There is no `done=`. The bar, the `3/7` and the `43%`
are all computed from the rows on screen, and that is the whole reason `@card`
is an ANVIL block rather than an HTML embed: an agent that writes `3/7` above
nine subtasks is lying, and a format should not hand it the vocabulary.

A row may carry its own `n/m` in the meta cell -- an epic listing stories, each
with a count of its own. When any row does, every row contributes a pair and a
bare row counts as one of one, so the sum stays exact:

```anvil
@card id=ANV-100 type=epic as=14:02
? Billing that survives a bad night
- [~] ANV-114 | Payment retry ladder | 3/7
- [x] ANV-130 | Idempotency keys     | 6/6
- [ ] ANV-141 | Dunning emails       | 0/9
```

```
   ╭─ ANV-100 · epic ─────────────────────────── ◐ in flight ──╮
   │  Billing that survives a bad night                        │
   │                                                           │
   │  ▓▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░░░░░░░░░░░  9/22 · 41%        │
   │  ✓ done 1      ◐ flight 1      ○ todo 1                   │
   │                                                           │
   │  ◐  ANV-114  Payment retry ladder                         │
   │     ▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░  3/7                         │
   │  ✓  ANV-130  Idempotency keys                             │
   │     ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓  6/6                         │
   │  ○  ANV-141  Dunning emails                               │
   │     ░░░░░░░░░░░░░░░░░░░░░░░░  0/9                         │
   ╰──────────────────────────── as of 14:02 · snapshot ───────╯
```

A child claiming more done than total is clamped where it is parsed, so one bad
row cannot poison every ancestor's bar. A count is read from the **end** of the
meta cell, so `Kit · 6/6` is both an assignee and a rollup; an `n/m` sitting
mid-cell is refused with a warning rather than guessed at, because `PR 3/7
checks` is not a progress count.

**And `status=` loses to the rows.** It exists because a card can be `blocked`
at any progress, which is a fact the rows cannot know, and because a card may
be written before it has any rows. But `status=done` above two open subtasks is
the same hand-typed claim this section bans, so the count wins and the
contradiction is a parse warning:

```
   status="done" contradicts 0/2; using "todo"
```

**4.12.2 A card is a snapshot, not a view.**

The footer says `snapshot`, always: no polling, no live subscription, no
refresh. When the ticket moves, emit a new card further down the conversation,
exactly as you would say the new thing out loud. `as=` is the agent's own
timestamp, and a renderer must **not** substitute its clock -- it cannot know
whether the data is fresh, and printing a time would claim that it does.

The rule is aimed at hosts, not at the grammar: a card carries no ticket handle
and nothing refetchable, so it *cannot* go stale on its own. Two blocks that
can, and until now did not say so:

> **A stamp cannot freeze bytes ANVIL does not own.** A `@gallery` renders
> `img=` from someone else's server and then stamps; that image can change, or
> 404, and the frozen record afterwards shows something other than what the
> human clicked. `@link` folds host-fetched metadata into a stamp the same way.
> A host that wants a record it can defend snapshots or proxies those bytes at
> stamp time, and stores the copy. Otherwise the stamp is honest about the
> click and silent about the thing clicked.

**4.12.3 Subtask detail is a disclosure, never a hover.**

A `>` line under a task row is that row's detail. It must be reachable by
pointer, by keyboard **and** by touch, and it must be in the document with an
`aria-describedby` from its row whether or not it is currently painted.

Hover-only detail is the same accessibility failure as drag-only ranking in
§4.9: it does not exist on a keyboard, and it does not exist on a phone.

**4.12.4 `ask=` is what makes a card a question.**

Without it, a card is a record and never stamps. With it, the card grows a
prompt and its `[ ]` rows become selectable -- and *only* its `[ ]` rows.
Offering a done or blocked subtask as "what next" is a lie about what the human
can choose.

```anvil
@card id=ANV-114 type=story ask="Which one do you want me to pick up next?"
- [!] ANV-118 | Alerting hook  | blocked · ANV-117
- [ ] ANV-119 | Metrics
- [ ] ANV-120 | Runbook entry
```

Everything in §6 and §7 then applies unchanged: it stamps once, it freezes, and
the rejected rows stay on screen because they are part of the record. A card
inherits `select`, `submit`, `min`, `max`, `optional` and `expires` from the
ASK table **only** while `ask=` is set; on a record they are meaningless and
warn.

**The pick marker must not be one of the four state glyphs.** A tick meaning
"you chose this" next to a circle meaning "this is not done" puts two different
questions in one row wearing the same vocabulary, and an agent re-reading its
own fence cannot tell them apart.

**4.12.5 A host may give a `type=` its own face.**

Every product that runs an agent has records it draws a lot: a lead, a contact,
an invoice, a deploy. The temptation is a block per record -- `@lead`, `@invoice`
-- and it is wrong for the reason §2 closes the set. A transcript written for one
host is read by others, and on every host that has never heard of `@lead` the
record degrades to a warned note with the facts folded into its prompt.

So the record is a `@card`, and the host draws it:

```anvil
@card id=demo.bakery type=lead as=09:00
? @demo.bakery
: Demo Bakery · Stockholm
+ score 82 | Local food | 205 posts
> Posts daily, answers comments, sells online.
```

```
   ╭─ demo.bakery · lead ─────────────────────────────────────╮
   │  @demo.bakery                                            │
   │  Demo Bakery · Stockholm                                 │
   │  ┌────────────────────────────────────────────────────┐  │
   │  │  DB   score 82 · Local food · 205 posts            │  │
   │  │       Posts daily, answers comments, sells online. │  │
   │  └────────────────────────────────────────────────────┘  │
   ╰──────────────────────────────── as of 09:00 · snapshot ──╯
```

The boxed part is the host's: initials from the name, the chips run together on
one line, the prose tucked under them. A host registers a **face** keyed by `type=`,
matched case-insensitively, and the face draws the card's body from the parsed
block. A host with no face for `lead` draws the stock card: the same title, the
same three chips, the same sentence. Nothing in the transcript changed, so
nothing is lost moving it between hosts. `type=` was free text already, and it
still is.

A face owns the body and nothing else, and five rules hold it there:

1. **The frame is the language's.** The ref, the type chip, the counted status,
   the title, the subtext, the warnings and the `snapshot` footer are drawn
   around the face, never by it. Those are the parts that make a card honest
   (§4.12.1, §4.12.2), so they are not the host's to redesign.
2. **Every fact the parser read is drawn, or the frame says which one was not.**
   A task row, its meta and detail, a chip, a line of prose: a face that leaves
   one out gets a warning naming it. This is §11's "parsed and then not drawn",
   arriving at host code, which is where it is most likely to happen.
3. **A face never draws a question.** With `ask=` set the stock body draws,
   because the rows a card offers and the stamp it writes (§4.12.4) must mean
   the same thing on every host.
4. **A face that fails falls back.** It is host code, and host code breaks. The
   card draws the stock body and says the face failed; the totality rule does not
   stop at the package boundary.
5. **A face invents nothing.** It may arrange what the rows say and compute what
   they add up to. It may not introduce a number the fence did not contain, for
   the reason there is no `progress=`. And the text it draws is agent text, so
   §8.3 applies inside a face exactly as it does outside one.

A card with no rows and no `status=` shows **no state**. The count has nothing
to count and nobody asserted one, so a `Todo` pill on a lead would be a claim
nobody made.

### 4.13 `@board`

The same task rows, grouped by the state they already carry.

```anvil
@board id=sprint-24 max=2 as=14:02
? Sprint 24
- [ ] ANV-119 | Metrics
- [ ] ANV-120 | Runbook entry
- [ ] ANV-121 | Load test at 10x
- [~] ANV-117 | Dead-letter queue
- [~] ANV-142 | Webhook replay
- [~] ANV-143 | Retry budget
- [x] ANV-115 | Retry scheduler
- [x] ANV-116 | Backoff policy table
```

```
   ╭─ Sprint 24 ───────────────────────────── 2/8 · 25% done ──╮
   │                                                           │
   │  ○ TODO 3          ◐ IN FLIGHT 3       ✓ DONE 2           │
   │  ▓▓▓▓░░░░░░        ▓▓▓▓░░░░░░          ▓▓▓░░░░░░░         │
   │                                                           │
   │  ANV-119           ANV-117             ANV-115            │
   │  Metrics           Dead-letter queue   Retry scheduler    │
   │                                                           │
   │  ANV-120           ANV-142             ANV-116            │
   │  Runbook entry     Webhook replay      Backoff table      │
   │                                                           │
   │  +1 more           +1 more                                │
   ╰──────────────────────────── as of 14:02 · snapshot ───────╯
```

Lanes are **derived**, so a board cannot claim a lane count that disagrees with
the cards in it, and an empty lane does not render at all. A board never
stamps: it is a record of many things, and there is no single question in it.

Two rules that are easy to get wrong:

- **`+N more` is mandatory.** `max` bounds a lane for readability; a board that
  truncates silently reads as a complete board, which is the same lie as an
  authored progress number.
- **A lane bar is a share of the board, not progress.** Announce it as
  `3 of 5 cards todo`. Announcing a todo lane as "3 of 5 done" is a
  straightforward lie to anyone who cannot see the colour.

### 4.14 `@grid` and `@stack`

Two containers. `@grid` flows its children into at most `cols` columns;
`@stack` is one column with a controlled gap. Both close at `@end`, or at the
end of the fence.

```anvil
@grid cols=3 min=16rem gap=normal
@card id=ANV-114 type=story status=flight
? Payment retry ladder
- [x] ANV-115 | Retry scheduler
- [~] ANV-117 | Dead-letter queue
@card id=ANV-130 type=story status=done
? Idempotency keys
- [x] ANV-131 | Key derivation
@end
```

| Attribute | Default | Meaning |
|---|---|---|
| `cols` | `2` | **maximum** columns, clamped 1-6. Not a count. |
| `min` | `14rem` | narrowest a column may get before the grid drops one |
| `gap` | `normal` | `tight` `normal` `loose`. A keyword, never a length. |
| `frame` | off | draw a border around the group |

Five rules, and the first is the one that matters:

**L1. No breakpoints. Ever.** The agent writing the fence cannot see the
screen, so it must not be allowed to guess at one. The surface rendering it is
as likely to be a 380px chat column on a 5K display as a full page, which means
a viewport media query is measuring the wrong box regardless. Collapse is
computed against the **container**:

```css
.anvil-auto {
  --anvil-cols: 2;      /* from cols=  */
  --anvil-min: 14rem;   /* from min=   */
  --anvil-lgap: 0.6rem; /* from gap=   */

  display: grid;
  gap: var(--anvil-lgap);
  grid-template-columns: repeat(auto-fit, minmax(
    min(100%, max(var(--anvil-min),
      calc((100% - (var(--anvil-cols) - 1) * var(--anvil-lgap)) / var(--anvil-cols))))
  , 1fr));
}
```

Every track is at least `--anvil-min`, so a column never gets unreadable. Every
track is also at least its exact share **once the gutters are subtracted** --
`(100% - (n-1)·gap) / n` -- so `n` tracks plus `n-1` gaps consume exactly 100%
and an `n+1`th cannot fit. That is what makes `cols` a maximum. The outer
`min(100%, …)` caps the track when the container is narrower than the minimum,
so a narrow panel collapses instead of overflowing. No media query, no
container query.

**The gap subtraction is not decoration.** A plain `100%/n` leaves
`n·(100%/n) + (n-1)·gap > 100%`, which caps the grid at `n-1` columns for any
non-zero gap. Anyone simplifying this expression should read that sentence
first.

Two more things the arithmetic depends on: `--anvil-lgap` must be the
container's actual `gap`, or the track width is computed against a gutter that
is not there; and grid items need `min-width: 0`, or one long unbroken ref
pushes a track past its share and quietly breaks the column count.

One case the formula does not cover: a grid whose own inline size is
**indefinite** (inside `width: fit-content`, or a float). CSS Grid resolves an
`auto-fit` track list against an indefinite size by repeating once, so it draws
one column whatever `cols` says. Give the container a definite width.

**L2. No coordinates.** No `span`, no `areas`, no `row-start`, no `order`. One
block per cell, in source order. A layout that needs a coordinate is a document,
not a sentence in a conversation, and this is the boundary that stops ANVIL
growing into a worse HTML.

**L3. Two containers deep, enforced by the parser.** Any container may hold any
other -- what is capped is the DEPTH, not the pairing, and two is the ceiling. A
third level is flattened with a warning rather than dropped, and it still
consumes its matching `@end` so everything below it stays balanced. `@grid`
holding a `@stack` is the case worth having; `@stack` inside `@stack` is a
no-op the parser permits rather than a shape anyone should write.

**L4. An unclosed container is not an error.** It closes at the end of the
fence, the same way an unclosed `~~~` does (§4.4), because a fence truncated
mid-grid must still render what arrived (§5).

**L5. Layout has no identity.** No `id`, no stamp, no `for=` target, no `@void`.
Layout is the one thing in ANVIL that cannot be answered, so it must not carry a
single pixel that suggests otherwise. An `id=` on a container is a warning and
is ignored; so is a bare `id`. `id=""`, an id that is empty once trimmed
(`id=" "`) and one that holds a C0 control or DEL (§11) name nothing and are
ignored without one.

### 4.15 `@message`

A message an agent is *proposing* to send: an email, a WhatsApp, an iMessage, an
SMS, a Slack post. Rendered with the chrome of the thing it will become, so the
human reads it the way the recipient will.

```anvil
@message channel=email to="j@duplo.org" cc="ana@x.dev" from="bot@frst.dev" ask="Send it?"
? Re: the retry ladder
> Hey Jonas,
>
> The retry ladder is in. Three attempts, then dead-letter.
+ patch.diff | 4 KB
```

**A header is one line.** It gets long, and wrapping it is the obvious thing to
reach for -- but §3.2's grammar ends the header at the newline, so a wrapped
attribute list is parsed as prompt text and the block silently loses every
attribute after the break. The parser warns when a sigil-less line opens with
`key=`, because the failure is otherwise invisible: the block renders, with a
line of machine text where its title should be.

```
   ╭─ EMAIL ───────────────────────────────── draft · not sent ──╮
   │  Re: the retry ladder                                       │
   │  ─────────────────────────────────────────────────────────  │
   │  FROM  bot@frst.dev                                         │
   │  TO    j@duplo.org                                          │
   │  CC    ana@x.dev  kit@x.dev                                 │
   │                                                             │
   │  Hey Jonas,                                                 │
   │                                                             │
   │  The retry ladder is in. Three attempts, then dead-letter.  │
   │                                                             │
   │  ⊕ patch.diff · 4 KB                                        │
   │                                                             │
   │  › Send it?                                        [ Send ] │
   ╰──────────────────────────────────── draft ──────────────────╯
```

| Attribute | Meaning |
|---|---|
| `channel` | `email` `whatsapp` `imessage` `sms` `signal` `telegram` `slack` `discord` `memo` |
| `to` `cc` `bcc` `from` | the envelope. Comma **or** semicolon separated. |
| `subject` | alias for the `?` line. `?` wins when both are given. |
| `state` | `draft` (default) `approved` `sent` `failed` `declined`. See §4.15.5. |
| `at` | when it reached that state. `by` names who. |
| `error` | with `failed`, what went wrong. Implies `state=failed`. |
| `sent` | sugar for `state=sent at=…`. **Must be asserted.** |
| `ask` | the send gate. Without it the block is a record and never stamps. |
| `danger` `phrase` | as §4, for a send that cannot be taken back |

`?` is the subject or headline. `>` is the body; a blank `>` is a paragraph
break. Each `+` line is one attachment: `name | size | mime`.

**4.15.1 Draft is the default, and that is a safety property.**

`sent` has to be **asserted**. Every message renders as `draft · not sent`
until an attribute says otherwise, and the state sits on the frame -- a tinted
pill and a dashed border -- rather than in the footer where nobody reads it.

The failure this prevents is specific and expensive: a human scrolls back three
screens, sees something that looks exactly like an email, and concludes it went
out. It never did. A block that renders a proposal identically to a record is
the same lie as a card that re-renders live state (§4.12.2), except the cost is
a message that never arrived.

**4.15.2 Nothing in a draft is a live affordance.**

Addresses render as **text, never as links**. A `mailto:` inside a draft is one
mis-click from a composer pre-filled with agent-authored text, and the whole
point of the block is that it is the place a human *reads* what is about to be
sent. The only thing on it that should do anything is the button that says yes.

For the same reason the button says what the click does. `Send`, not
`Confirm` -- the one moment a label matters is the one where the action leaves
the building.

**4.15.3 The send gate is an ordinary stamp.**

With `ask=`, everything in §6 and §7 applies unchanged: one click, one stamp,
frozen. That is the correct shape for an outbound message, because "did the
human approve this" is exactly the question a transcript should still be able to
answer six months later.

Pair it with `danger phrase="SEND"` when the send cannot be recalled.

**4.15.4 Unknown channels do not borrow chrome.**

A channel nobody has written chrome for renders as a plain memo plus a warning.
Drawing an unrecognised channel as a WhatsApp bubble tells the human this is
going somewhere it is not.

### 4.15.5 The lifecycle

```
   draft ──stamp──► approved ──host──► sent
     │                  │
     │                  └──host──► failed
     └──stamp──► declined
```

**The click is approval, not delivery.** This is the whole reason there are
five states rather than two. A stamp records that a human said yes at 14:04;
whether the SMTP handoff succeeded is a different fact, arriving three seconds
later, from a different actor, and it can be *no*. A block that flipped
straight to `sent` on the click would be telling exactly the lie §4.15.1 exists
to prevent, just further along the wire.

So the stamp moves the block to **`approved`**, and the host writes the outcome
afterwards:

| State | Means | Written by |
|---|---|---|
| `draft` | nobody has approved it | the agent (default) |
| `approved` | the human said yes; the wire has not answered | the **stamp** |
| `declined` | the human said no | the **stamp** |
| `sent` | delivery succeeded | the **host**, after the fact |
| `failed` | delivery was attempted and did not succeed | the **host**, with `error=` |

`sent`, `failed` and `declined` are **absorbing**, exactly like the stamp states
in §7.2. Nothing leaves them.

**4.15.5.1 This is the only post-stamp mutation in the language.**

§1 says a stamped block is frozen, and everywhere else that is absolute. The
`approved → sent | failed` edge is the one exception, and it is narrow enough to
defend: it is written **once**, by the **host**, it is **terminal**, and it
records an outcome *of* the stamp rather than editing the answer inside it. The
human's decision never changes. What changes is what the world did with it.

A host that cannot observe delivery must leave the block at `approved`. That is
an honest state, and it is a better one than a `sent` nobody witnessed.

**4.15.5.2 The gate becomes the receipt. It does not disappear.**

§9.2 requires a stamped block to occupy exactly the height it did while open,
and on a message the send gate is the tallest thing on the block -- so removing
it would jump every pixel below it up the page at the exact moment the human is
looking for confirmation.

It transforms instead. The question stays on screen and the button is replaced
by the answer:

```
   ╭─ EMAIL ───────────────────────────────── draft · not sent ──╮      ╭─ EMAIL ─────────────────────────────────────────── sent ──╮
   │  Re: the retry ladder                                       │      │  Re: the retry ladder                                     │
   │  ─────────────────────────────────────────────────────────  │      │  ───────────────────────────────────────────────────────  │
   │  TO    j@duplo.org                                          │  ►   │  TO    j@duplo.org                                        │
   │                                                             │      │                                                           │
   │  Hey Jonas, the retry ladder is in.                         │      │  Hey Jonas, the retry ladder is in.                       │
   │  ─────────────────────────────────────────────────────────  │      │  ───────────────────────────────────────────────────────  │
   │  › Send it?                                        [ Send ] │      │  ✓ Send it?              SENT · by Ana · at 14:07         │
   ╰──────────────────────────────────── draft ──────────────────╯      ╰────────────────────────────────── sent · at 14:07 ────────╯
```

Keeping the question is the §4.1 rule in a second place. A stamped choice keeps
its rejected rows because they show what the human was choosing between; a sent
message keeps its gate because **"what exactly did the human approve"** is the
thing a transcript exists to answer.

**4.15.5.3 The transition is one attribute.**

The state lives in `data-state` on the frame, and every visual difference --
accent, border, pill, receipt -- hangs off it. A host stamps by swapping that
one attribute on the live element, and the animation follows from CSS
transitions with no scripting and no re-render. A host that re-renders the
whole string instead gets a one-shot entry animation on the pill.

Two constraints on that animation, and they are not stylistic:

- **Opacity and transform only.** Anything that animates a box model reflows
  the block mid-transition, and §9.2 has just finished promising it will not
  move.
- **`prefers-reduced-motion` removes the motion, never the information.** The
  state must still be legible with every animation switched off, which it is,
  because the state is carried by colour, glyph and words -- not by the
  movement between them.

### 4.16 `@chart`

Numbers, as a shape. The block an agent reaches for when it has just measured
something and the interesting part is the *outline* rather than any one value.

```anvil
@chart id=signups render=bar unit=k as=14:02
? Signups by week
: Week 22 is the launch.
- W21 | 3.2
- W22 | 4.8 | launch
- W23 | 4.1
- W24 | 4.4
```

```
   ╭─ Signups by week ───────────────────── signups · 4 values ──╮
   │  Week 22 is the launch.                                     │
   │                                                             │
   │  W21   ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░        3.2k              │
   │  W22   ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓        4.8k   launch     │
   │  W23   ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░░░        4.1k              │
   │  W24   ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░        4.4k              │
   ╰───────────────────────────── as of 14:02 · snapshot ────────╯
```

Row: `- Label | value | note`. The value cell must be a number; the note is free
text shown beside it.

| Attribute | Default | Meaning |
|---|---|---|
| `render` | `bar` | `bar` `column` `line` `spark` `dot` `stat` |
| `unit` | -- | suffix printed after every value. `ms`, `%`, `GB` |
| `max` `min` | derived | move the range. **Neither may exclude a value** (§4.16.2). |
| `goal` | -- | a reference marker, and it extends the range so it is on screen |
| `values` | -- | `3,5,4,9` -- a series with no labels, for the one-line case |
| `better` | -- | `up` or `down`: which way a `stat` change is good news (§4.16.5) |
| `as` | -- | the timestamp the data was read, exactly as on a `@card` |

**4.16.1 The number is never only in the pixels.**

Every mode prints its values as text, the bars carry `aria-hidden`, and a mode
that cannot print every number (a line of thirty points) carries the full series
in a visually hidden list and prints the four numbers a trend is read for:
first, last, lowest, highest.

A chart nobody can read the values off is a picture of data. This is the same
rule §4.12.3 applies to subtask detail, and it fails the same way: on a
screen reader the block is simply empty.

The printed value is **what the agent typed**. `4.8k` renders as `4.8k`, not as
`4800`, because the row is the record and rounding it into a canonical form
edits the record.

**4.16.2 The renderer never invents a scale.**

One rule, applied three times: **the range must contain every value it draws.**

- **The floor defaults to zero**, so a bar's length is its magnitude. A chart
  that quietly floors at its smallest value makes 98 look twice 96. Negative
  data lowers the floor to *reach* the data, never to flatter it, and a negative
  bar grows the other way from the same baseline so its length is still its
  magnitude.

- **`min=` may lift the floor, and the block must then say so.** Four uptimes
  between 99.2 and 99.99 are four identical full-height bars against a zero
  floor -- a chart that has told the reader nothing. Truncating an axis is
  legitimate. Truncating it *silently* is the oldest deception in the subject,
  so the announcement is not optional and it happens twice: in words, in the
  scale line, which survives being read aloud -- and in the drawing, as a notch
  at the origin end of every bar, for anyone skimming the shape.

```
   scale from 99%, not zero · to 100% · goal 99.9%
```

- **Neither bound may exclude a value.** `max=100` over a 99.4 is real context
  and nothing in the rows knows it. `max=50` over a 90 could only be drawn by
  clipping the bar -- which prints a number at the end of a bar too short to be
  that number. That is the §4.12.1 lie with nobody's fingerprints on it, so the
  data wins and the parser says so:

```
   max="50" is below the largest value (90); using 90 so nothing is clipped
   min="99.5" is above the smallest value (99.21); using 99.21 so nothing is clipped
```

  When both bounds exclude data, both are said, `max=` first, each quoted as
  written.

- **A row whose value cell is not a number is refused, loudly, and not drawn.**
  Drawing it at zero would be worse: zero is a claim, and a bar of length
  nothing under `Mon` says Monday was nought rather than unreadable. A number
  is an optional sign, ASCII digits either plain or grouped in threes by
  commas (`1,234`), an optional fraction with a digit on both sides of the
  point, an optional `k`, `m` or `b` in either case and an optional trailing
  `%`, trimmed as JavaScript trims. `1e5`, `inf`, `0x10`, `.5`, `5.` and
  `1,2,3` are not numbers. The same reading applies to `values=`, `was=`,
  `min=`, `max=` and `goal=`.

There is no `sort=`. The rows are already in the order the agent chose, and a
chart that reorders a time series is lying about sequence.

**4.16.3 No axes, no gridlines, no legend, no tooltips.**

A chart in a transcript is read in one glance, next to the sentence that
explains it, in a column that may be 380px wide. Axis furniture costs most of
that width to restate numbers that are already printed on the rows, and a
tooltip is §4.12.3's hover failure again: it does not exist on a keyboard and it
does not exist on a phone.

One series per block, for the same reason. Two series need a legend, a legend
needs colour to carry meaning, and colour carrying meaning alone is where
accessibility goes to die. Put two charts side by side in a `@grid`.

**4.16.4 `render=spark` is the one-line case.**

```anvil
@chart render=spark values=12,14,11,19,24,22,31 unit=ms goal=20
? p95 latency, 7d
```

```
   ╭─ p95 latency, 7d ──────────────────────────────  7 values ──╮
   │                                        ╭╮                   │
   │  ┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈╭─╮┈┈┈┈┈╭──╯╰──● 31 ms                 │
   │  ╰─╮ ╭──╯ ╰──────────╯  ╰─────╯                             │
   │                                                             │
   ╰───────────────────────────────────────────  snapshot ───────╯
```

`values=` is sugar and the rows are the grammar: a block with both keeps the
rows and warns, because an agent that wrote both meant the rows and forgot to
delete the shorthand. The dashed rule is `goal=`.

**4.16.5 `render=stat` is a number that knows what it was.**

The dashboard tile: one figure, big, and how it moved. The most common chart
an agent has any business drawing, because "signups this week" is usually one
number and the only question anyone asks about it is "compared to what".

```anvil
@chart id=outreach render=stat better=up as=14:02
? Outreach today
- Read   | 40 | was=34
- Leads  | 12 | was=9
- Sent   | 9
- Failed | 2  | was=0 | better=down
```

```
   ╭─ Outreach today ─────────────────────────────── 4 values ──╮
   │                                                            │
   │  Read          Leads         Sent          Failed          │
   │  40            12            9             2               │
   │  ↗ +6 · +18%   ↗ +3 · +33%                 ↗ +2            │
   │  from 34       from 9                      from 0          │
   │                                                            │
   ╰──────────────────────────────── as of 14:02 · snapshot ────╯
```

`was=` is a trailing cell on the row, unordered like an option's `img=`. **There
is no `delta=`**, for the reason there is no `progress=` (§4.12.1). The agent
supplies the two numbers it actually read, and the change, the percentage and
the direction are arithmetic. An agent that types `+18%` beside a 40 that was a
34 is right today and wrong the day it edits one number and not the other.

The change is printed **in the units the agent wrote**. Two values written in
thousands differ in thousands, so `4.8k` from `4.1k` is `+0.7k`, never `+700`
and never the `0.6999999` a float subtraction produces. A value that is already
a percentage changes in **points** and gets no ratio on top: `99.2%` from
`99.9%` is `-0.7 pts`, because `-0.7% (-0.7%)` is the sentence that makes people
stop reading. A `was=` of zero has no base, so it gets the difference and no
percentage. The base is printed too, `from 34`, so every figure on the tile can
be checked against another one on the same tile.

**The verdict is only ever the author's.** `Failed +2` goes up and is bad news;
`Leads +3` goes up and is good. The arithmetic knows the direction and nothing
else, so the tone comes from `better=up|down` on the block, overridden per row,
and without it the change is drawn **neutral**. Colouring a rise green because
rises are usually good is the chart guessing what the agent meant, and it is
wrong on every error rate, every cost and every latency. The tone is also said
in words to a screen reader, `better` or `worse`, because otherwise it is only a
colour.

A stat has **no scale**. Nothing is drawn against a range, so `min=`, `max=` and
`goal=` have nowhere to go and warn rather than being parsed and dropped. And
`was=` on any other mode warns the same way: a bar has nowhere to print a
change. Rows past 24 are counted, exactly as in `bar`.

### 4.17 `@flow`

A process, drawn. Pipelines, retry ladders, state machines, approval chains --
the shape an agent otherwise renders as five lines of arrows in a code fence.

```anvil
@flow id=retry dir=right as=14:02
? Payment retry ladder
- [x] charge | Charge      | 1st attempt
- [~] retry1 | Retry 1     | 1m backoff
- [!] dlq    | Dead letter | shape=round
- charge -> retry1 | fails
- retry1 -> dlq    | 2h
- retry1 -> charge | recovered
```

```
   ╭─ Payment retry ladder ─────────────────── retry · 3 steps ──╮
   │                                                             │
   │   ╭────────────╮  fails   ╭────────────╮  2h  ╭───────────╮ │
   │   │ Charge     │ ───────► │ Retry 1    │ ───► │Dead letter│ │
   │   │ 1st attempt│          │ 1m backoff │      ╰───────────╯ │
   │   ╰────────────╯          ╰────────────╯                    │
   │         ▲                        ┊                          │
   │         └┈┈┈┈┈┈┈ recovered ┈┈┈┈┈┈┘                          │
   ╰───────────────────────────── as of 14:02 · snapshot ────────╯
```

**One sigil, and the arrow decides what the row is.** A row with an arrow is an
edge; a row without one declares a node. This is §3.1's `-` trick a third time:
in a `@choice` a dash is an option, in a `@card` the checkbox makes it a task,
and here the arrow makes it a connection.

```
   node  - [state] id | Label | note | shape=box|round|diamond
   edge  - from -> to | label            (also --> => →)
         - a -> b -> c                   a chain is one row, two edges
         - a -- b                        undirected. Spaces required, because
                                         `--` is one hyphen from `dead-letter`.
```

| Attribute | Default | Meaning |
|---|---|---|
| `dir` | `right` | `right` or `down`. A long chain reads better `down` in a chat column. |
| `as` | -- | the timestamp, as everywhere else |

**4.17.1 The checkbox means what it means everywhere else.**

`[ ]` `[~]` `[x]` `[!]` on a node are the four `@card` states, wearing the four
`@card` accents. A deploy pipeline with two green stages and one blocked one is
the single most useful diagram an agent can put in a transcript, and it costs no
new vocabulary to say so.

There is no progress bar on a flow, and no `n/m`. A graph is not a checklist:
its steps are not equal, several may be optional, and only one path through it
will actually be taken. Counting them would produce exactly the number §4.12.1
exists to ban. If you want the count, the block for it is `@card`.

**4.17.2 An edge may name a node nobody declared.**

`- build -> test` on its own is a complete diagram, and it draws two boxes. The
implied node takes its id as its label and `todo` as its state. Forcing two
declaration rows first would make the common case the verbose one.

The cost is that a typo in an id silently grows a box instead of failing, so
`anvil-lint` reports a *declared* node no arrow touches -- `retry-1` declared
and `retry1` wired up is the shape of that mistake.

**4.17.3 Cycles are legitimate, and they are drawn as returns.**

A retry ladder is a cycle. So is every state machine worth drawing. The layout
lifts the back edges out before ranking, draws them dashed in a lane outside the
body, and ranks everything else by longest path -- so a step that waits on two
things is drawn after both of them.

A renderer that dropped the back edge would be hiding the loop that is the whole
point of the diagram, and one that fed it to the ranker would not terminate.
Neither is acceptable in a total pipeline.

**4.17.4 The layout is computed, never measured.**

This renders to a string in a pipeline that has no DOM and no layout pass, so
box widths come from a **character count against a monospace advance** -- what
an ASCII diagram has always done, and exact for the font the stylesheet pins.
Labels past the cap are cut with an ellipsis and carried in full in a `title`.
The gutter between ranks is sized from the widest edge label in the graph, or a
label longer than the gap lies across the boxes it describes.

Past forty nodes a flow stops being a sentence and becomes a document, which is
the line §4.14 L2 already drew for layout. Nodes past the cap are not drawn and
the count is printed, exactly like a `@board` lane's `+N more`.

### 4.18 `@connect`

An agent asking for a key to somewhere it cannot reach on its own: a Drive, a
mailbox, a Stripe account, a repo. The moment where an assistant stops being a
conversation and starts being something with hands, and the moment a human most
deserves to know exactly what they are handing over.

```anvil
@connect id=gdrive provider=google-drive submit=Connect
? Connect Google Drive
: So I can read Products and Brand
- drive.readonly | Read your files       | never write, never delete
- drive.metadata | See file names
- !drive.file    | Create and edit files | I can overwrite what I make
```

```
   ╭─ GOOGLE DRIVE ───────────────────────── not connected ─╮
   │  Connect Google Drive                                  │
   │  So I can read Products and Brand                      │
   │  ────────────────────────────────────────────────────  │
   │  ○ Read your files        never write, never delete    │
   │  ○ See file names                                      │
   │  ! Create and edit files  I can overwrite what I make  │
   │                                                        │
   │                                           [ Connect ]  │
   ╰──────────────── 3 scopes · not connected ──────────────╯
```

| Attribute | Meaning |
|---|---|
| `provider` | which service. Closed per host; an unknown one draws no logo (§4.18.5). |
| `account` | which identity, when the human has more than one. Text, never a link. |
| `state` | `disconnected` (default) `connected` `partial` `declined` `failed` `abandoned` |
| `granted` | with `partial`, the scope rows that survived. The count is read off them. |
| `at` `by` | when the grant resolved, and under whose account |
| `error` | with `failed`, what the provider said. Implies `state=failed`. |
| `submit` | the button label. Defaults to `Connect`, and should say the verb. |
| `expires` | as §4. A consent window left open all afternoon is the §4.11 problem with a key attached. |
| `danger` `phrase` | as §4, for a grant that hands over destructive scopes |

`?` is the headline, `:` the reason in the agent's own voice. Each `-` row is one
scope: `scope | Label | why`. A `!` prefix marks a scope that can destroy
something, exactly as it marks a destructive option in §4.1.

**There is no `ask=`.** `@card` and `@message` take one because a card and a
memo are useful things to show with no question attached, and §2 is emphatic
that those two are the only blocks that change category on an attribute. A
`@connect` is asking by construction. The block that looks like a record is the
same block in a terminal state: `state=connected` is absorbing, so it renders
the grant and no button, and nothing had to switch category to get there.

**4.18.1 The scopes are rows, because they are the thing being consented to.**

The obvious header is `scopes=drive.readonly,drive.file`, and it is wrong twice.
It introduces a second list syntax next to `|`, in a language that has exactly
one. And it puts the only content that matters into attribute position, where a
renderer either prints `drive.readonly,drive.file` at a human or hides it.

As rows, each scope carries the machine string, the human label, and the sentence
that makes it agreeable. Those are three different readers: the API, the person,
and the person's suspicion. §4.12.1's argument arrives here intact -- the block
prints `3 scopes` because there are three rows, and there is no `count=` to
disagree with them.

**4.18.2 `disconnected` is the default, and that is a safety property.**

Every state past `disconnected` has to be **asserted**, for the same reason a
`@message` renders `draft · not sent` until something says otherwise (§4.15.1).
A human who scrolls back two screens, sees a Connect card, and concludes their
Drive is wired up will not check again.

`connected=true` is the shape to avoid. It is one boolean over six states, and
the `sent=No` scar says what happens next: a model writes `connected=No`, one
capital letter defeats the comparison, and the safe default was not a default.

**4.18.3 The click is consent, and the stamp waits for the answer.**

```
   disconnected ──click──► authorising ──stamp──► connected
                           (§7.2 pending)         │
                                                  ├─► partial
                                                  ├─► declined
                                                  └─► failed
```

The click opens someone else's consent screen. Nothing is known yet, so nothing
is stamped yet: the block sits in `authorising`, which is **§7.2's `pending`**
wearing a longer coat. Thirty seconds is a long spinner and a legitimate one,
because the human is off reading Google's checkboxes.

The stamp is written when the flow **returns**, and it carries the outcome. A
human who closes the popup and never comes back trips `expires` and the block
falls back to `disconnected` with an error strip, exactly as §7.2 already
specifies for a nak.

This is deliberately **not** `@message`'s shape, and the difference is worth
stating: an email's fate arrives seconds later from a different actor, so
§4.15.5.1 has to permit one post-stamp mutation. An OAuth flow answers **in the
same round trip the human is standing in**. So `@connect` needs no exception,
and §4.15.5.1's claim to be the only one in the language survives.

**4.18.4 A grant comes back partial, and the rows record which.**

This is the reason `@connect` is a block rather than a `@choice` with a link on
it. An email is sent or it is not. A grant is a **negotiation**: every serious
provider's consent screen has per-scope checkboxes, and people uncheck the one
that scares them.

So the outcome is written **per row**, and the block keeps every row it asked
for:

```
   ╭─ GOOGLE DRIVE ─────────────────────────────── partial ─╮
   │  Connect Google Drive                                  │
   │  So I can read Products and Brand                      │
   │  ────────────────────────────────────────────────────  │
   │  ✓ Read your files                      granted        │
   │  ✓ See file names                       granted        │
   │  ✗ Create and edit files                refused        │
   │                                                        │
   │                                     Jonas · 14:02      │
   ╰───────────────── 2 of 3 granted · 14:02 ───────────────╯
```

The refused row stays on screen for the §4.1 reason, arriving in a third place:
a stamped `@choice` keeps its rejected options because they show what the human
was choosing between, and a refused scope shows what the agent **asked for and
did not get**. An agent that reads only `state=partial` will try to write to
Drive and fail; an agent that reads the rows knows not to.

Which makes the delivery rule sharp: the granted scopes are the stamp's
`values=`, and the refused ones are named too. A partial grant the model never
learns about is a block that has recorded a decision and told nobody.

```xml
<stamp block="gdrive" kind="connect" state="partial"
       values="drive.readonly,drive.metadata"
       labels="Read your files,See file names"
       refused="drive.file" at="14:02" by="Jonas">
  I connected Google Drive, but not with write access.
</stamp>
```

**4.18.5 The provider's logo is a phishing primitive.**

An agent-supplied `img=` sitting beside the words "Connect Google" and a button
is a credential-harvest card, rendered by a trusted surface, inside a transcript
the human already trusts. §8.3 allowlists `img=` to `http(s)` because the risk
there is a stylesheet escape. Here the URL can be perfectly well-formed and the
card is still an attack.

So `@connect` **takes no `img=` at all.** The mark comes from a host allowlist
keyed by `provider=`, and a provider the host has no entry for renders with a
neutral mark plus a warning, in the shape §4.15.4 already established for an
unknown channel. Drawing an unrecognised provider in a familiar logo tells the
human this goes somewhere it does not.

**4.18.6 A connect block is a receipt, not a status light.**

The grant will be revoked, or the refresh token will die in six weeks. The block
must not notice. It records that at 14:02 a human granted two scopes, and that
stays true forever, which is §4.12.2's rule about live state arriving at the
block with the strongest temptation to break it.

A connection that has since lapsed is a **new block**, in the turn where the
agent discovered it. Nothing re-renders in place.

For the same reason there is no Disconnect button. Revoking is not un-answering
a question (§7.1, law I), it is a different action with a different blast radius,
and it belongs in the provider's own settings or in a `@choice` with `danger` on
it. A block that could both grant and revoke would be a widget that can be
re-answered, which §1 spent the whole document ruling out.
