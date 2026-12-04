/**
 * The ANVIL parser. Line-oriented, no lookahead.
 *
 * TOTAL BY CONTRACT: this function has no throw path. It parses agent-authored
 * text that arrives token by token, so every malformed shape degrades to
 * something renderable plus a warning. A throw here white-screens the whole
 * transcript, which is why parse.test.ts fuzzes every truncation of every
 * fixture.
 *
 * Row parsing lives in rows.ts; this file is the line dispatch and the block
 * assembly, nothing else.
 */
import { a11yProblems } from './a11y'
import { firstOfEach, onlyTheFirst } from './first'
import { liveProblems } from './live'
import {
  parseDatum,
  parseDial,
  parseField,
  parseFlowRow,
  parseMeta,
  parseOption,
  parseTask,
  TASK_BOX,
  taskState,
} from './rows'
import {
  ANVIL_KINDS,
  type AnvilBlock,
  type AnvilDoc,
  type AnvilKind,
  type AnvilOption,
  chartBetter,
  chartClip,
  chartNumber,
  chartRender,
  DEFAULT_STEPS,
  DIAL_KINDS,
  defaultProblems,
  FIELD_KINDS,
  isContainer,
  MAX_FLOW_EDGES,
  MAX_FLOW_NODES,
  MAX_LAYOUT_DEPTH,
  PICK_KINDS,
  pickableValue,
  recommendProblem,
  statusConflict,
  wholeNumber,
} from './types'

const KIND_SET = new Set<string>(ANVIL_KINDS)
const MIN_STEPS = 2
const MAX_STEPS = 11
const HEADER = /^@(\w+)\s*(.*)$/
const ATTR = /([A-Za-z_][\w-]*)(?:=(?:"([^"]*)"|'([^']*)'|(\S+)))?/g

/** A sigil-less line that opens with `key=` -- almost always a wrapped header. */
const WRAPPED_HEADER = /^[A-Za-z_][\w-]*=/

/** The kinds whose `-` rows are tasks rather than options. */
const TASK_KINDS = new Set<AnvilKind>(['card', 'board'])

/** The kinds that draw a `+` row. Everywhere else it would be parsed and dropped. */
const META_KINDS = new Set<AnvilKind>(['card', 'board', 'message', 'chart', 'flow'])

/**
 * `key=value`, `key="quoted value"`, or a bare `key` meaning true.
 *
 * defineProperty, not assignment, for the same reason as liveSource's
 * arguments: `__proto__=y` assigned hit Object.prototype's setter, which
 * ignores a string, and the attribute vanished without a word (§11).
 */
function parseAttrs(s: string): Record<string, string | boolean> {
  const attrs: Record<string, string | boolean> = {}
  for (const m of s.matchAll(ATTR)) {
    const key = m[1]
    if (!key) continue
    const val = m[2] ?? m[3] ?? m[4]
    Object.defineProperty(attrs, key, { value: val ?? true, enumerable: true, writable: true, configurable: true })
  }
  return attrs
}

/** Stable, content-derived id. Must not depend on position: streaming reorders. */
function deriveId(kind: string, body: string): string {
  const norm = `${kind}\n${body.replace(/\s+/g, ' ').trim()}`
  let h = 0x811c9dc5
  for (let i = 0; i < norm.length; i++) {
    h ^= norm.charCodeAt(i)
    h = Math.imul(h, 0x01000193)
  }
  return `a${(h >>> 0).toString(16).padStart(8, '0')}`
}

function blank(kind: AnvilKind): AnvilBlock {
  return {
    kind,
    id: '',
    derivedId: true,
    prompt: '',
    subtext: '',
    attrs: {},
    options: [],
    fields: [],
    dials: [],
    tasks: [],
    data: [],
    nodes: [],
    edges: [],
    meta: [],
    children: [],
    prose: '',
    warnings: [],
  }
}

function join(prev: string, next: string, sep: string): string {
  return prev ? `${prev}${sep}${next}` : next
}

interface Cursor {
  block: AnvilBlock
  steps: number
  /** The field and dial names so far, so what a repeat gets wrong is not said (rowSays). */
  fields: Set<string>
  dials: Set<string>
  /** Containers are placed in the tree the moment they open, so close() must
   *  not place them a second time. */
  attached: boolean
}

/**
 * A `-` row means different things in different blocks, and the difference is
 * whether the row already has an answer. Rather than a second sigil, the
 * checkbox decides.
 */
function dashRow(rest: string, block: AnvilBlock): void {
  const wantsTasks = TASK_KINDS.has(block.kind)
  const boxed = TASK_BOX.exec(rest)
  const state = boxed ? taskState(boxed[1] ?? '') : null

  // A chart row is a magnitude, and a magnitude has no todo/done. A checkbox
  // here is an agent reaching for @card; the row still draws.
  if (block.kind === 'chart') {
    if (boxed) block.warnings.push(`[${boxed[1]}] state ignored: a @chart row is a value, not a task`)
    parseDatum(boxed ? (boxed[2] ?? '') : rest, block)
    return
  }

  // A flow row is a node or an edge, and the arrow decides which. The checkbox
  // means on a node exactly what it means on a card: this step has an answer.
  if (block.kind === 'flow') {
    if (boxed && !state) block.warnings.push(`unknown task state "[${boxed[1]}]", using todo`)
    parseFlowRow(state ?? 'todo', boxed !== null, boxed ? (boxed[2] ?? '') : rest, block)
    return
  }

  if (boxed && state) {
    if (wantsTasks) {
      parseTask(state, boxed[2] ?? '', block)
      return
    }
    // Visible, not silent: a checkbox on a @choice row is almost always an
    // agent reaching for @card, and the option still renders.
    block.warnings.push(`[${boxed[1]}] state ignored: only @card and @board have task rows`)
    parseOption(boxed[2] ?? '', block)
    return
  }

  if (boxed && !state) {
    block.warnings.push(`unknown task state "[${boxed[1]}]", using todo`)
    if (wantsTasks) {
      parseTask('todo', boxed[2] ?? '', block)
      return
    }
  }

  if (wantsTasks) {
    if (!boxed) block.warnings.push('task row with no [ ] state, using todo')
    parseTask('todo', boxed ? (boxed[2] ?? '') : rest, block)
    return
  }
  parseOption(rest, block)
}

/**
 * `>` is a note's prose everywhere except under a task row, where it is that
 * row's detail. Not a new sigil, because it is the same idea in both places:
 * the sentence attached to the thing above it.
 */
function proseRow(rest: string, block: AnvilBlock): void {
  const last = block.tasks[block.tasks.length - 1]
  if (last && TASK_KINDS.has(block.kind)) {
    last.detail = join(last.detail, rest, '\n')
    return
  }
  block.prose = join(block.prose, rest, '\n')
}

/**
 * Strategy map, not an if-else chain: one entry per sigil. A line whose first
 * character is not a key here folds into the prompt (see the fallback in run),
 * so a forgotten sigil renders slightly wrong instead of vanishing.
 */
const LINES: Record<string, (rest: string, cur: Cursor) => void> = {
  '?': (rest, { block }) => {
    block.prompt = join(block.prompt, rest, '\n')
  },
  ':': (rest, { block }) => {
    block.subtext = join(block.subtext, rest, ' ')
  },
  '>': (rest, { block }) => proseRow(rest, block),
  '-': (rest, { block }) => dashRow(rest, block),
  '+': (rest, { block }) => parseMeta(rest, block),
  _: (rest, cur) => parseField(rest, cur.block, cur.fields),
  '%': (rest, cur) => parseDial(rest, cur.block, cur.steps, cur.dials),
}

/**
 * Reads `steps=` off a freshly opened block (§11): a whole number outside
 * 2..11 is clamped to the nearer bound, anything else is 5, and both say so.
 *
 * The resolved value is written BACK onto the attribute. A renderer that
 * re-derives it from the raw string reaches a different number -- clamping
 * `steps=1` to 2 where the parser defaulted it to 5 -- and then places a knob
 * at `left: 300%`. One number, resolved once, in the file that owns it.
 */
function readSteps(block: AnvilBlock): number {
  const raw = block.attrs.steps
  if (raw === undefined) return DEFAULT_STEPS
  const said = String(raw)
  const n = wholeNumber(said)
  const steps = n === null ? DEFAULT_STEPS : Math.min(MAX_STEPS, Math.max(MIN_STEPS, n))
  if (n === null) block.warnings.push(`steps="${said}" is not a whole number, using ${steps}`)
  else if (n !== steps) block.warnings.push(`steps="${said}" is out of range ${MIN_STEPS}..${MAX_STEPS}, using ${steps}`)
  block.attrs.steps = String(steps)
  return steps
}

/** A C0 control or DEL: what §6.2's writer never puts in an attribute as is. */
const CONTROL = /[\u0000-\u001f\u007f]/

/**
 * The id an author wrote, or `''` for none (§11). `id=`, a bare `id` and an id
 * that is empty once trimmed (`id=" "`) name nothing: `block=" "` was a stamp
 * no reader could tell from one with no id at all. Nor does an id holding a C0
 * control or DEL, a tab included: the stamp writes most of them U+FFFD (§6.2),
 * so `id=a\u0001b` stamped `block="a�b"`, and a host matching answered
 * ids never found the block and asked it again.
 */
function authoredId(v: string | boolean | undefined): string {
  return typeof v === 'string' && v.trim() && !CONTROL.test(v) ? v : ''
}

/**
 * `min=` and `max=` on a @choice or @gallery (§11). The stamp and the default=
 * check read them as whole numbers, so one that is not is not used, and that
 * is said, as `steps=` says it.
 */
function readBounds(block: AnvilBlock): void {
  for (const [key, using] of [['min', '1'], ['max', 'every row']] as const) {
    const said = block.attrs[key]
    if (typeof said === 'string' && wholeNumber(said) === null) {
      block.warnings.push(`${key}="${said}" is not a whole number, using ${using}`)
    }
  }
}

function unknownBlock(line: string, what: string): AnvilBlock {
  const block = blank('note')
  block.attrs.tone = 'warn'
  block.prose = line
  block.warnings.push(what)
  return block
}

function openBlock(line: string): Cursor {
  const m = HEADER.exec(line)
  const rawKind = (m?.[1] ?? '').toLowerCase()
  const known = KIND_SET.has(rawKind)
  const block = known ? blank(rawKind as AnvilKind) : unknownBlock(line, `unknown block "@${rawKind || '?'}"`)
  if (known) block.attrs = parseAttrs(m?.[2] ?? '')
  if (PICK_KINDS.has(block.kind)) readBounds(block)
  // steps= is a @scale's (§4.8): read, clamped and warned about there only.
  return { block, steps: DIAL_KINDS.has(block.kind) ? readSteps(block) : DEFAULT_STEPS, fields: new Set(), dials: new Set(), attached: false }
}

/**
 * The first item of each key, and one warning per key that repeated (§11).
 *
 * A field is answered by its name and a row by its value: the stamp writes
 * `<field name="x">` and `values="a"`, and an answer carries one value per
 * name. Two fields called `x`, or two rows answering to `a`, are two controls
 * whose answers cannot be told apart; the stamp wrote `values="a,a"`, and the
 * default= verdict counted one switch twice. The first wins, the way a live
 * row's repeated value does (live.ts). A Set, not a scan per item: an
 * agent-sized block must stay linear.
 */
function keepFirst<T>(block: AnvilBlock, items: T[], key: (item: T) => string, what: 'row' | 'field' | 'dial'): T[] {
  const { kept, repeated } = firstOfEach(items, key)
  for (const k of repeated) block.warnings.push(onlyTheFirst(what, k))
  return kept
}

/**
 * The rows a stamp can name (§4.1), each refused value said once. Before the
 * repeat check: "only the first is drawn" over a row none of whose copies is
 * drawn would be false.
 */
function pickableRows(block: AnvilBlock): AnvilOption[] {
  const said = new Set<string>()
  return block.options.filter(o => {
    if (pickableValue(o.value)) return true
    if (!said.has(o.value)) block.warnings.push(`option "${o.value}" is not drawn: a comma in a value reads as two picks`)
    said.add(o.value)
    return false
  })
}

function finish(block: AnvilBlock, body: string[]): AnvilBlock {
  // Only where the rows are drawn: a warning about a repeat nobody sees is
  // noise, and "only the first is drawn" over rows none of which is drawn is
  // false. Elsewhere they are said once, below.
  const fields = FIELD_KINDS.has(block.kind)
  const dials = DIAL_KINDS.has(block.kind)
  // Card, board, chart and flow read their `-` rows as tasks, data and
  // nodes; only the pick kinds draw one as an option.
  const options = PICK_KINDS.has(block.kind)
  if (fields) block.fields = keepFirst(block, block.fields, f => f.name, 'field')
  if (dials) block.dials = keepFirst(block, block.dials, d => d.name, 'dial')
  if (options) block.options = keepFirst(block, pickableRows(block), o => o.value, 'row')

  // `subject=` is an alias for the `?` line on a @message, because that is what
  // everyone reaches for first. The `?` line wins when both are present: it is
  // the one that is part of the language rather than a convenience.
  if (block.kind === 'message' && !block.prompt && typeof block.attrs.subject === 'string') {
    block.prompt = block.attrs.subject
  }

  // `values=3,5,4,9` is the one-line sparkline: a series with no labels, which
  // is what a trend actually is. Rows are the real grammar and win outright --
  // an agent that wrote both meant the rows, and the attribute is the shorthand
  // it forgot to delete.
  if (block.kind === 'chart' && typeof block.attrs.values === 'string') {
    if (block.data.length) {
      block.warnings.push('values= is ignored when the block has - rows; the rows are the data')
    } else {
      for (const raw of block.attrs.values.split(',')) {
        const cell = raw.trim()
        if (!cell) continue
        const n = chartNumber(cell)
        if (n === null) block.warnings.push(`values= entry "${cell}" is not a number; skipped`)
        else block.data.push({ label: '', value: n, note: '', raw: cell })
      }
    }
  }

  // An authored ceiling that would draw a bar shorter than its own printed
  // number is the chart version of a hand-typed progress count (§4.12.1).
  // A stat has no scale to clip, so it gets the louder complaint below instead.
  if (block.kind === 'chart') {
    const stat = chartRender(block) === 'stat'
    if (!stat) block.warnings.push(...chartClip(block))

    // Parsed and then not drawn is the silent drop §11 forbids, in both
    // directions: a stat has no range for min/max/goal to move, and every
    // other mode has nowhere to print a change.
    if (stat) {
      const inert = ['min', 'max', 'goal'].filter(k => block.attrs[k] !== undefined)
      if (inert.length) {
        block.warnings.push(`${inert.map(k => `${k}=`).join(', ')} draw nothing on render=stat; a number has no scale`)
      }
    } else if (block.data.some(d => d.was !== undefined) || block.attrs.better !== undefined) {
      block.warnings.push('was= and better= are only drawn by render=stat')
    }
    if (block.attrs.better !== undefined && !chartBetter(block.attrs.better)) {
      block.warnings.push(`better="${String(block.attrs.better)}" is not up or down; changes are drawn without a verdict`)
    }
  }

  if (block.kind === 'flow') {
    const named = new Set<string>()
    for (const n of block.nodes) named.add(n.id)
    for (const e of block.edges) named.add(e.from), named.add(e.to)
    if (named.size > MAX_FLOW_NODES) {
      block.warnings.push(`${named.size} nodes is past the ${MAX_FLOW_NODES} a flow draws; the rest are not shown`)
    }
    if (block.edges.length > MAX_FLOW_EDGES) {
      block.warnings.push(`${block.edges.length} edges is past the ${MAX_FLOW_EDGES} a flow draws; the rest are not shown`)
    }
  }

  const authored = authoredId(block.attrs.id)
  if (authored) {
    block.id = authored
    block.derivedId = false
  } else {
    block.id = deriveId(block.kind, body.join('\n'))
  }
  if (options && block.options.length > 12) {
    block.warnings.push(`${block.options.length} options is past the point a human scans; use @input`)
  }
  // An authored status that argues with the rows loses to them, loudly.
  if (block.kind === 'card') {
    const conflict = statusConflict(block)
    if (conflict) block.warnings.push(conflict)
  }
  const rec = recommendProblem(block)
  if (rec) block.warnings.push(rec)
  block.warnings.push(...defaultProblems(block))
  // Parsed-but-never-drawn is the silent drop §11 forbids.
  if (block.options.length && !options) block.warnings.push(`- rows are not drawn on @${block.kind}`)
  if (block.fields.length && !fields) block.warnings.push(`_ rows are not drawn on @${block.kind}`)
  if (block.dials.length && !dials) block.warnings.push(`% rows are not drawn on @${block.kind}`)
  if (block.meta.length && !META_KINDS.has(block.kind)) {
    block.warnings.push(`+ rows are only drawn on @card, @board and @message, not @${block.kind}`)
  }
  if (block.prose && block.kind === 'board') {
    block.warnings.push('@board has no prose body; use a @note beside it')
  }
  block.warnings.push(...a11yProblems(block))
  block.warnings.push(...liveProblems(block))
  return block
}

export function parseAnvil(source: string, opts: { partial?: boolean } = {}): AnvilDoc {
  const doc: AnvilDoc = { blocks: [], partial: opts.partial === true }

  /**
   * The open containers, innermost last. Never longer than MAX_LAYOUT_DEPTH.
   *
   * Containers opened past the cap are counted in `ghosts` instead of pushed.
   * They are provably always a suffix -- a real frame can never open above a
   * flattened one -- so an integer holds all the information a stack would, and
   * `@end` stays balanced by draining ghosts first. The array version made
   * `parseAnvil` quadratic: 60k `@grid` lines took 5.7 seconds and hung 60k
   * warning strings off one block, which white-screens a transcript just as
   * effectively as the throw the totality contract forbids.
   */
  const open: AnvilBlock[] = []
  let ghosts = 0
  /** One flatten warning per parent, however many containers it swallowed. */
  let warnedFlat = false

  let cur: Cursor | null = null
  let body: string[] = []

  /** Where a finished block goes: the innermost open container, else the doc. */
  const sink = (): AnvilBlock[] => open[open.length - 1]?.children ?? doc.blocks

  const close = (): void => {
    if (cur && !cur.attached) sink().push(finish(cur.block, body))
    cur = null
    body = []
  }

  const openContainer = (line: string): void => {
    const opened = openBlock(line)
    if (open.length >= MAX_LAYOUT_DEPTH) {
      // Flattened, not dropped: its children still render, one level shallower.
      ghosts++
      const parent = open[open.length - 1]
      if (parent && !warnedFlat) {
        parent.warnings.push(`layout nests ${MAX_LAYOUT_DEPTH} deep at most; deeper containers are flattened`)
        warnedFlat = true
      }
      return
    }
    if (opened.block.attrs.id === true || authoredId(opened.block.attrs.id)) {
      opened.block.warnings.push('layout has no id: a @grid or @stack is never stamped, voided or targeted')
    }
    // A container is placed at open time and never passes through finish().
    opened.block.warnings.push(...a11yProblems(opened.block))
    // A container has no identity: it is never stamped, never voided, never
    // referenced by a `for=`. An id here would imply it could be.
    opened.block.id = ''
    opened.block.derivedId = false
    opened.attached = true
    sink().push(opened.block)
    open.push(opened.block)
    // Stays the cursor so `? Title` on the next line titles the container
    // rather than opening an implicit note beside it.
    cur = opened
  }

  const closeContainer = (line: string): void => {
    close()
    if (ghosts > 0) {
      ghosts--
      return
    }
    if (open.length) {
      open.pop()
      warnedFlat = false
      return
    }
    sink().push(unknownBlock(line, 'stray @end with no open @grid or @stack'))
  }

  for (const rawLine of String(source ?? '').split('\n')) {
    const line = rawLine.trim()
    if (!line || line.startsWith('#')) continue

    if (line.startsWith('@')) {
      const kind = (HEADER.exec(line)?.[1] ?? '').toLowerCase()
      if (kind === 'end') {
        closeContainer(line)
        continue
      }
      close()
      if (isContainer(kind)) openContainer(line)
      else cur = openBlock(line)
      continue
    }

    // Content before any @ header is an implicit note.
    if (!cur) cur = { block: blank('note'), steps: DEFAULT_STEPS, fields: new Set(), dials: new Set(), attached: false }
    body.push(line)

    // The first code point, not charAt(0): an emoji is two UTF-16 units, and
    // the container warning below quoted half of one, a lone surrogate.
    const sigil = String.fromCodePoint(line.codePointAt(0) ?? 0)
    const handler = Object.hasOwn(LINES, sigil) ? LINES[sigil] : undefined

    // A container holds blocks and a `?` title, nothing else. Without this the
    // row is parsed into a field layoutShell never reads and disappears without
    // a trace -- the silent drop §11 forbids, in the same package whose board
    // renderer goes out of its way to print "+N more".
    if (isContainer(cur.block.kind) && sigil !== '?') {
      cur.block.warnings.push(`@${cur.block.kind} holds blocks, not "${sigil}" rows; this line is not drawn`)
      continue
    }

    if (handler) {
      handler(line.slice(1).trim(), cur)
      continue
    }

    // A block header is ONE LINE (§3.2). An agent with a long attribute list
    // will wrap it anyway, and the sigil-less fallback below then folds
    // `from="…" ask="…"` into the prompt -- so the block loses its attributes,
    // gains a line of machine text as its title, and says nothing about either.
    if (WRAPPED_HEADER.test(line)) {
      cur.block.warnings.push(`"${line.split(/\s+/)[0]}" looks like a wrapped @ header; keep attributes on one line`)
    }
    cur.block.prompt = join(cur.block.prompt, line, '\n')
  }

  // An unclosed container is not an error. A fence truncated mid-grid must
  // render what arrived, the same way an unclosed ~~~ closes at the fence.
  close()
  // §5: while the fence streams every block is inert, and the mark travels
  // with the block so a stamp taken from it is refused wherever it is taken.
  if (doc.partial) markPartial(doc.blocks)
  return doc
}

function markPartial(blocks: AnvilBlock[]): void {
  for (const b of blocks) {
    b.partial = true
    markPartial(b.children)
  }
}
