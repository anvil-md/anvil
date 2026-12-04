/**
 * The stamp (§6): what a client sends back when a human answers a block.
 *
 * ONE serializer and one escaping policy (§6.2), and the reference: AnvilKit
 * and the Rust crate are held to these bytes and refusals through the
 * conformance corpus, so a stamp written by the phone and one written by a
 * bridge on a server are the same bytes.
 *
 * An answer is untrusted input (§8.1), from this client's controls or from
 * another renderer (an A2UI action, §4.1.2's offered rows). So `stampAnswer`
 * checks it against the block and refuses, with a §6.5 code, what the block
 * could never have produced: a malformed answer, a value nobody was offered,
 * two picks on a select=one, a field that fails its own check (§4.3.1), a
 * notch off the end of the track. It never throws.
 */
import { checkField } from './checks'
import { type FirstOfEach, firstOfEach } from './first'
import { liveSource } from './live'
import type { AnvilBlock, AnvilOption } from './types'
import { attrNumber, DIAL_KINDS, defaulted, FIELD_KINDS, isMulti, PICK_KINDS, pickableValue, scaleSteps } from './types'

export type StampAttr = readonly [key: string, value: string]

export interface StampChild {
  name: string
  attrs: StampAttr[]
  /** Text content. Absent writes a self-closing element. */
  text?: string
}

export interface AnvilStamp {
  block: string
  kind: string
  /** The payload, in wire order, `at` and `by` included. */
  attrs: StampAttr[]
  children: StampChild[]
  /** The sentence a human would have typed. Empty writes no body line. */
  body: string
}

/** What a human did to a block. */
export type AnvilAnswer =
  /** @choice / @gallery: one value on select=one, any number on select=many. */
  | { kind: 'pick'; values: string[] }
  /** @input: a value per field name. Secrets are masked HERE, not by the caller. */
  | { kind: 'input'; fields: Record<string, string> }
  /** @scale: a 1-based notch per dial name. A dial left alone keeps its default. */
  | { kind: 'scale'; values: Record<string, number> }

export interface StampOptions {
  /** When the human answered, ISO 8601. */
  at?: string
  /** Who answered, where more than one human can act. */
  by?: string
  /** The courtesy sentence. Absent writes the default one. */
  body?: string
  /** §4.1.2: the rows a live block showed. Absent means the written rows. */
  offered?: { fn: string; rows: AnvilOption[] }
}

/**
 * Why an answer was refused, as a stable code (§6.5). Every port refuses with
 * the same codes in the same order, and the corpus matches on the code: the
 * `refused` sentence beside it is for people and may be reworded.
 */
export const STAMP_REFUSALS = [
  'streaming',
  'noId',
  'badShape',
  'wrongKind',
  'notQueried',
  'pickedTwice',
  'notOffered',
  'wrongCount',
  'outOfRange',
  'notAField',
  'failsCheck',
  'notADial',
  'notANotch',
] as const

export type StampRefusal = (typeof STAMP_REFUSALS)[number]

export type StampResult = { ok: true; stamp: AnvilStamp } | { ok: false; refused: string; code: StampRefusal }

/** §7.6: a secret is replaced in the record, the receipt and the tag. */
export const STAMP_MASK = '••••••'

/** The stamp for `answer` on `block`, or the reason the block refuses it. */
export function stampAnswer(block: AnvilBlock, answer: AnvilAnswer, opts: StampOptions = {}): StampResult {
  // §5, §14.4: a block answered before its last row arrived is a question
  // nobody finished reading.
  if (block.partial) return { ok: false, ...refuse('streaming', 'the fence is still streaming; nothing can be answered yet') }
  const made = payload(block, answer, opts)
  if ('refused' in made) return { ok: false, ...made }
  const tail: StampAttr[] = []
  if (opts.at) tail.push(['at', opts.at])
  if (opts.by) tail.push(['by', opts.by])
  return {
    ok: true,
    stamp: { block: block.id, kind: block.kind, attrs: [...made.attrs, ...tail], children: made.children, body: opts.body ?? made.body },
  }
}

type Refused = { refused: string; code: StampRefusal }
type Made = { attrs: StampAttr[]; children: StampChild[]; body: string } | Refused

function refuse(code: StampRefusal, refused: string): Refused {
  return { refused, code }
}

function payload(block: AnvilBlock, answer: AnvilAnswer, opts: StampOptions): Made {
  if (!block.id) return refuse('noId', 'a block with no id cannot stamp')
  const shape = shapeProblem(answer, opts)
  if (shape) return refuse('badShape', shape)
  if (answer.kind === 'pick') return pick(block, answer.values, opts)
  if (answer.kind === 'input') return input(block, answer.fields)
  return scale(block, answer.values)
}

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v)
const isText = (v: unknown): boolean => typeof v === 'string'
const allText = (list: unknown[]): boolean => list.every(isText)

/**
 * §6.5 `badShape`: the answer and options arrive as JSON from a renderer the
 * server does not trust (§8.1), so their SHAPE is checked before anything
 * reads them. Unchecked, `values: 'a'` threw `values.find is not a function`
 * and `{ kind: 'input' }` threw on `Object.keys(undefined)`; a refusal is
 * the only answer the totality contract allows. A dial's notch is left to
 * `notANotch`, which already refuses anything but a whole number.
 */
function shapeProblem(answer: unknown, opts: unknown): string | null {
  if (!isRecord(answer)) return 'the answer is not an object'
  return answerShapeProblem(answer) ?? optionsShapeProblem(opts)
}

/** The answer's own keys, as its kind needs them. */
function answerShapeProblem(answer: Record<string, unknown>): string | null {
  switch (answer.kind) {
    case 'pick':
      return Array.isArray(answer.values) && allText(answer.values) ? null : "a pick's values must be a list of strings"
    case 'input':
      return isRecord(answer.fields) && allText(Object.values(answer.fields)) ? null : "an input's fields must map names to strings"
    case 'scale':
      return isRecord(answer.values) ? null : "a scale's values must map dial names to notches"
    default:
      return `"${typeof answer.kind === 'string' ? answer.kind : typeof answer.kind}" is not a kind of answer`
  }
}

/** `at`, `by` and `body` strings, and `offered` as a host hands it over. */
function optionsShapeProblem(opts: unknown): string | null {
  if (!isRecord(opts)) return 'the options are not an object'
  const loose = (['at', 'by', 'body'] as const).find(key => opts[key] !== undefined && !isText(opts[key]))
  if (loose) return `${loose} must be a string`
  if (opts.offered === undefined || offeredOk(opts.offered)) return null
  return 'offered must list rows with a string value and label, and name its function with a string'
}

/** An absent fn is a host that named no function: notQueried, later. */
function offeredOk(offered: unknown): boolean {
  if (!isRecord(offered) || (offered.fn !== undefined && !isText(offered.fn))) return false
  return Array.isArray(offered.rows) && offered.rows.every(offeredRowOk)
}

/** A row as `offeredChild` writes it: every face it carries a string, a swatch a list of them. */
function offeredRowOk(r: unknown): boolean {
  if (!isRecord(r) || !isText(r.value) || !isText(r.label)) return false
  for (const key of ['hint', ...FACE_KEYS] as const) {
    const v = r[key]
    if (v === undefined) continue
    if (key === 'swatch' ? !Array.isArray(v) || !allText(v) : !isText(v)) return false
  }
  return true
}

/** A pick, in §6.5's order: where the rows came from, which were picked, then the stamp. */
function pick(block: AnvilBlock, values: string[], opts: StampOptions): Made {
  const unasked = pickSourceRefusal(block, opts)
  if (unasked) return unasked
  // One row per value, the first winning, as the parser holds written rows to:
  // offered rows come from the host and are untrusted (§8.1), and two rows
  // answering to `a` stamped values="a,a" with two <offered value="a">.
  const shown = firstOfEach(opts.offered ? opts.offered.rows : block.options, r => r.value)
  const picked = pickedRows(block, values, shown)
  return 'refused' in picked ? picked : pickPayload(block, picked.rows, shown, opts)
}

/**
 * wrongKind, notQueried. The stamp writes query= as the rows' source: only the
 * function the agent asked for can have offered them, and a block with no
 * query= was offered none. Both halves said apart: an untyped host that names
 * no function matched a block that calls none (undefined === undefined) and
 * stamped.
 */
function pickSourceRefusal(block: AnvilBlock, opts: StampOptions): Refused | null {
  if (!PICK_KINDS.has(block.kind)) return refuse('wrongKind', `@${block.kind} has no rows to pick`)
  const source = liveSource(block)
  if (opts.offered && (!source || source.fn !== opts.offered.fn)) {
    return refuse('notQueried', `"${opts.offered.fn}" is not this block's query=`)
  }
  return null
}

/**
 * pickedTwice, notOffered, then the count; else the picked rows, in row order,
 * not click order: the same answer is the same stamp. Each value is looked up
 * in the index firstOfEach already built, not a `some` over the rows: the
 * answer is untrusted, and twenty thousand picks took 1.1 s.
 */
function pickedRows(block: AnvilBlock, values: string[], shown: FirstOfEach<AnvilOption>): { rows: AnvilOption[] } | Refused {
  const chosen = new Set(values)
  if (chosen.size !== values.length) return refuse('pickedTwice', 'the same row was picked twice')
  // §4.1: a value holding a comma is offered for nothing, even by a host that
  // skipped liveRows: values="a,b" for one row reads back as two.
  const unknown = values.find(v => !pickableValue(v) || !shown.byKey.has(v))
  if (unknown !== undefined) return refuse('notOffered', `"${unknown}" was not one of the rows offered`)
  const rows = shown.kept.filter(r => chosen.has(r.value))
  return countRefusal(block, rows.length, shown.kept.length) ?? { rows }
}

/** wrongCount on a select=one, outOfRange against min= and max= on a select=many. */
function countRefusal(block: AnvilBlock, picked: number, offered: number): Refused | null {
  if (!isMulti(block)) return picked === 1 ? null : refuse('wrongCount', 'select=one takes exactly one row')
  const min = attrNumber(block, 'min', 1)
  const max = attrNumber(block, 'max', offered)
  if (picked < min) return refuse('outOfRange', `at least ${min} rows must be picked`)
  if (picked > max) return refuse('outOfRange', `at most ${max} rows can be picked`)
  return null
}

/** The stamp for picks the block took: the rows, the default verdict, the offer. */
function pickPayload(block: AnvilBlock, picked: AnvilOption[], shown: FirstOfEach<AnvilOption>, opts: StampOptions): Made {
  const labels = picked.map(r => r.label)
  const attrs: StampAttr[] = isMulti(block)
    ? [
        ['values', picked.map(r => r.value).join(',')],
        ['labels', labels.join(',')],
      ]
    : [
        ['value', picked[0]?.value ?? ''],
        ['label', labels[0] ?? ''],
      ]
  // §4.1.3: only the defaults the human was actually SHOWN count, so a live
  // block whose function did not return a defaulted row arrived with nothing
  // checked and carries no marker.
  const preset = defaulted(block).filter(v => shown.byKey.has(v))
  const verdict = preset.length ? defaultVerdict(preset, picked.map(r => r.value)) : null
  if (verdict) attrs.push(['default', verdict])
  const children: StampChild[] = []
  if (opts.offered) {
    attrs.push(['query', opts.offered.fn])
    children.push(...shown.kept.map(offeredChild))
  }
  // The courtesy line must not say "I picked" over an answer the human only
  // accepted: that is the record claiming a choice nobody made (§4.1.1).
  const body = verdict === 'accepted' ? `I kept the defaults: ${list(labels)}.` : `I picked ${list(labels)}.`
  return { attrs, children, body }
}

/**
 * `accepted` when the human submitted exactly what arrived checked, `changed`
 * otherwise (§4.1.3). DERIVED from the answer and the block, never sent by the
 * client: a server holding the block recomputes it from an untrusted answer,
 * so no renderer can claim the human accepted something they edited.
 *
 * Compared as SETS. Both sides are "which values are checked", so a list that
 * repeats one (two written rows answering to `a`) must not turn an untouched
 * answer into `changed`.
 */
function defaultVerdict(preset: readonly string[], submitted: readonly string[]): 'accepted' | 'changed' {
  const want = new Set(preset)
  const got = new Set(submitted)
  return want.size === got.size && [...want].every(v => got.has(v)) ? 'accepted' : 'changed'
}

/** What a row looks like beyond its words, written in this order. */
const FACE_KEYS = ['img', 'swatch', 'font', 'sample', 'alt'] as const

function offeredChild(row: AnvilOption): StampChild {
  const attrs: StampAttr[] = [
    ['value', row.value],
    ['label', row.label],
  ]
  if (row.hint) attrs.push(['hint', row.hint])
  for (const key of FACE_KEYS) {
    const v = key === 'swatch' ? row.swatch?.join(',') : row[key]
    if (v) attrs.push([key, v])
  }
  if (row.danger) attrs.push(['danger', 'true'])
  return { name: 'offered', attrs }
}

function input(block: AnvilBlock, fields: Record<string, string>): Made {
  if (!FIELD_KINDS.has(block.kind)) return refuse('wrongKind', `@${block.kind} has no fields`)
  const names = new Set(block.fields.map(f => f.name))
  const stray = Object.keys(fields).find(name => !names.has(name))
  if (stray !== undefined) return refuse('notAField', `"${stray}" is not a field of this block`)
  const preset = new Set(defaulted(block))
  const children: StampChild[] = []
  const on: string[] = []
  for (const f of block.fields) {
    // A pre-set switch the answer leaves out keeps its default, exactly as a
    // dial left alone keeps its notch: the client did not move it.
    const given = Object.hasOwn(fields, f.name)
    const value = given ? String(fields[f.name] ?? '') : preset.has(f.name) ? 'true' : ''
    const verdict = checkField(f, value)
    if (!verdict.ok) return refuse('failsCheck', `${f.name}: ${verdict.error ?? verdict.reason}`)
    if (f.type === 'bool' && value === 'true') on.push(f.name)
    // Block order, and an empty field is not part of the answer.
    if (value === '') continue
    children.push({ name: 'field', attrs: [['name', f.name]], text: f.type === 'secret' ? STAMP_MASK : value })
  }
  // The switches are the only thing default= can set, so they are the only
  // thing compared: typing a name is never "changing a default".
  const attrs: StampAttr[] = preset.size ? [['default', defaultVerdict([...preset], on)]] : []
  return { attrs, children, body: 'I filled it in.' }
}

function scale(block: AnvilBlock, values: Record<string, number>): Made {
  if (!DIAL_KINDS.has(block.kind)) return refuse('wrongKind', `@${block.kind} has no dials`)
  const names = new Set(block.dials.map(d => d.name))
  const stray = Object.keys(values).find(name => !names.has(name))
  if (stray !== undefined) return refuse('notADial', `"${stray}" is not a dial of this block`)
  const steps = scaleSteps(block)
  const children: StampChild[] = []
  const said: string[] = []
  for (const d of block.dials) {
    const notch = Object.hasOwn(values, d.name) ? values[d.name] : d.value
    if (!Number.isInteger(notch) || (notch as number) < 1 || (notch as number) > steps) {
      return refuse('notANotch', `${d.name}: ${notch} is not a notch from 1 to ${steps}`)
    }
    const n = notch as number
    children.push({
      name: 'dial',
      attrs: [
        ['name', d.name],
        ['value', String(n)],
        ['norm', norm(n, steps)],
        ['poles', `${d.left}|${d.right}`],
      ],
    })
    said.push(`${d.name} to ${n} of ${steps}`)
  }
  return { attrs: [['steps', String(steps)]], children, body: `I set ${list(said)}.` }
}

/**
 * The notch as 0..1, two places at most, no trailing zeros: `0.25`, `0.5`, `1`.
 * Half up on the exact ratio, in integers (§6.2). toFixed on the float agreed
 * only because every tie on 2..11 steps is exact in binary; Swift's `%.2f`
 * rounded the same ties to even.
 */
function norm(notch: number, steps: number): string {
  const d = Math.max(steps - 1, 1)
  const hundredths = Math.floor((200 * (notch - 1) + d) / (2 * d))
  const whole = Math.floor(hundredths / 100)
  const cents = hundredths % 100
  if (cents === 0) return String(whole)
  return `${whole}.${String(cents).padStart(2, '0').replace(/0$/, '')}`
}

function list(items: string[]): string {
  if (items.length === 0) return 'nothing'
  if (items.length === 1) return items[0] ?? ''
  return `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`
}

/** The wire form, exactly as §6.1 specifies it. */
export function stampXml(s: AnvilStamp): string {
  const lines = [`<stamp${write([['block', s.block], ['kind', s.kind], ...s.attrs])}>`]
  for (const c of s.children) {
    const head = `  <${c.name}${write(c.attrs)}`
    lines.push(c.text === undefined ? `${head}/>` : `${head}>${escapeXml(c.text, 'text')}</${c.name}>`)
  }
  if (s.body) lines.push(escapeXml(s.body, 'text'))
  lines.push('</stamp>')
  return lines.join('\n')
}

function write(attrs: readonly StampAttr[]): string {
  return attrs.map(([k, v]) => ` ${k}="${escapeXml(v, 'attr')}"`).join('')
}

const ENTITY: Readonly<Record<string, string>> = { '&': '&amp;', '"': '&quot;', '<': '&lt;', '>': '&gt;', '\r': '&#13;' }
const BREAK: Readonly<Record<string, string>> = { '\t': '&#9;', '\n': '&#10;' }

/**
 * The one escaping policy (§6.2), code point by code point. `&` `"` `<` `>`
 * and a carriage return everywhere, the CR as `&#13;`: an XML reader turns a
 * raw one into a line break, in text as in an attribute. In an attribute value
 * also a tab and a line break, as `&#9;` `&#10;`: a reader folds a raw one
 * there into a space. Every other C0 control, and DEL, is written U+FFFD
 * everywhere: no XML document may hold one, and an ESC pasted into a field
 * reaches a terminal as a command.
 */
function escapeXml(s: string, within: 'attr' | 'text'): string {
  return s.replace(/[&"<>\u0000-\u001f\u007f]/g, c => {
    const entity = ENTITY[c]
    if (entity) return entity
    const brk = BREAK[c]
    if (brk) return within === 'attr' ? brk : c
    return '\uFFFD'
  })
}
