/**
 * The answer half of a block, as far as a RENDERER goes (§6, §7).
 *
 * This package still never stores, sends or decides a stamp. §7.1 law II puts
 * the stamp on the server, and idempotency (§7.3) and the permission gate (§8.2)
 * live there with it. What a renderer does own is drawing every state the server
 * reports, because every host would otherwise redraw them differently: an open
 * block that can be answered, a pending one, and a stamped one that keeps its
 * rejected rows (law IV).
 *
 * A host that passes no `stamping` gets exactly the old display-only output,
 * every control `disabled`.
 */
import {
  type AnvilAnswer,
  type AnvilBlock,
  type AnvilStamp,
  defaulted,
  isMulti,
  PICK_KINDS,
  STAMP_KINDS,
  type StampChild,
} from '@anvil-md/parser'

/** What the server says happened to one block. */
export type BlockState =
  /** Answerable. `error` is the last refusal (§7.2: back to open, with an error strip). */
  | { state: 'open'; error?: string }
  /** Sent, not yet acknowledged. Never draw `stamped` optimistically (§7.2). */
  | { state: 'pending'; answer: AnvilAnswer }
  /** The record. Absorbing: nothing leaves it. */
  | { state: 'stamped'; stamp: AnvilStamp }

export interface AnvilStamping {
  /**
   * The state of a block, by id. `undefined` means the host does not know YET,
   * and the block renders inert rather than clickable (§7.6): a block that
   * flashes clickable-then-stamped on every reload trains people to click fast.
   */
  resolve: (blockId: string) => BlockState | undefined
  /** May this viewer stamp at all? The server enforces it; this only draws it (§8.2). */
  canStamp: boolean
  /** §8.2.1: the host-written line for a viewer who cannot answer. Never agent text. */
  waitingOn?: string
  /** How a stamp's `at=` reads. Default: the ISO minute, in UTC, said so. */
  formatAt?: (iso: string) => string
}

export type AskMode = 'display' | 'open' | 'pending' | 'stamped'

/** Everything one block's drawing depends on, decided once per block. */
export interface Ask {
  mode: AskMode
  /** The pending answer, or the stamp read back into an answer. Null when nothing was answered. */
  answer: AnvilAnswer | null
  /** A refusal to show above the submit button. */
  error: string
  /** The footer line. */
  foot: string
}

const DISPLAY: Ask = { mode: 'display', answer: null, error: '', foot: '' }

/**
 * One block's state. `partial` wins over everything: a streaming block is never
 * answerable (§5). `owner` is false for a block an earlier one with the same id
 * answers for (§11, `answerable`): it shows that answer and never takes one.
 */
export function askFor(block: AnvilBlock, partial: boolean, stamping: AnvilStamping | undefined, owner = true): Ask {
  if (!stamping || partial || !STAMP_KINDS.has(block.kind) || !block.id) return DISPLAY
  const s = stamping.resolve(block.id)
  if (!s) return DISPLAY
  if (s.state === 'stamped') return { mode: 'stamped', answer: answerOf(s.stamp), error: '', foot: receipt(s.stamp, stamping) }
  if (s.state === 'pending') return { mode: 'pending', answer: s.answer, error: '', foot: 'sending' }
  if (!owner) return { ...DISPLAY, foot: 'answered by the block above with this id' }
  if (!stamping.canStamp) return { ...DISPLAY, foot: stamping.waitingOn ?? '' }
  return { mode: 'open', answer: null, error: s.error ?? '', foot: 'open' }
}

/**
 * A stamp read back into the answer that produced it, so a stamped block draws
 * the same picks, values and notches the human chose. Attributes are the truth
 * (§6.1); the body sentence is never read.
 */
export function answerOf(stamp: AnvilStamp): AnvilAnswer {
  const attr = (k: string): string => stamp.attrs.find(([key]) => key === k)?.[1] ?? ''
  // fromEntries DEFINES each key. Assigned, a field or dial the agent named
  // `__proto__` hit Object.prototype's setter, and the stamped block redrew
  // the default instead of what the stamp said.
  const named = (child: string, value: (c: StampChild) => string | number) =>
    Object.fromEntries(stamp.children.filter(c => c.name === child).map(c => [childAttr(c.attrs, 'name'), value(c)]))
  if (stamp.kind === 'input') return { kind: 'input', fields: named('field', c => c.text ?? '') as Record<string, string> }
  if (stamp.kind === 'scale') {
    return { kind: 'scale', values: named('dial', c => Number(childAttr(c.attrs, 'value'))) as Record<string, number> }
  }
  const many = attr('values')
  return { kind: 'pick', values: many ? many.split(',') : [attr('value')].filter(Boolean) }
}

function childAttr(attrs: readonly (readonly [string, string])[], key: string): string {
  return attrs.find(([k]) => k === key)?.[1] ?? ''
}

/** `2026-11-23T14:04:51.120Z` -> `2026-11-23 14:04 UTC`. Says its zone rather than pretending to be local. */
function utcMinute(iso: string): string {
  const m = /^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2})/.exec(iso)
  return m ? `${m[1]} ${m[2]} UTC` : iso
}

/**
 * §4.1.3: whether the human took the agent's pre-checked answer or edited it.
 * Words only for the two values the stamp can carry; a stamp is untrusted
 * input (§8.1), so anything else says nothing rather than being echoed.
 */
const DEFAULT_WORDS: Record<string, string> = { accepted: 'defaults accepted', changed: 'defaults changed' }

function receipt(stamp: AnvilStamp, stamping: AnvilStamping): string {
  const attr = (k: string): string => stamp.attrs.find(([key]) => key === k)?.[1] ?? ''
  const by = attr('by')
  const at = attr('at')
  const verdict = attr('default')
  const preset = Object.hasOwn(DEFAULT_WORDS, verdict) ? DEFAULT_WORDS[verdict] : ''
  const when = at ? (stamping.formatAt ?? utcMinute)(at) : ''
  return ['answered', preset, by ? `by ${by}` : '', when].filter(Boolean).join(' · ')
}

/**
 * The footer's word for boxes the human did not tick (§4.1.3), while nothing is
 * answered yet. Without it an open block with rows already filled in reads as
 * one somebody answered; once there is an answer, the receipt says what became
 * of the defaults instead.
 */
export function presetNote(block: AnvilBlock, ask: Ask): string {
  if (ask.answer) return ''
  const n = defaulted(block).length
  return n ? `${n} pre-checked` : ''
}

/** A control is live only while the block is open for this viewer. */
export function inert(ask: Ask | undefined): string {
  return ask?.mode === 'open' ? '' : ' disabled'
}

/** Was this row picked, in the pending answer or the stamp? */
export function isPicked(ask: Ask | undefined, value: string): boolean {
  return ask?.answer?.kind === 'pick' && ask.answer.values.includes(value)
}

/** The value an input field shows: what was sent or stamped, else nothing. */
export function fieldValue(ask: Ask | undefined, name: string): string | undefined {
  return ask?.answer?.kind === 'input' && Object.hasOwn(ask.answer.fields, name) ? ask.answer.fields[name] : undefined
}

/** The notch a dial sits at: the answered one, else the authored default. */
export function dialNotch(ask: Ask | undefined, name: string, fallback: number): number {
  if (ask?.answer?.kind !== 'scale' || !Object.hasOwn(ask.answer.values, name)) return fallback
  const n = ask.answer.values[name]
  return typeof n === 'number' && Number.isFinite(n) ? n : fallback
}

/** Where a notch sits on its track, as a percentage. Shared with the hydrator, which moves the knob. */
export function notchPct(notch: number, steps: number): string {
  const raw = ((notch - 1) / Math.max(1, steps - 1)) * 100
  return Math.min(100, Math.max(0, raw)).toFixed(1)
}

/** The section's state attributes. `data-anvil-interactive` is what the hydrator listens for. */
export function stateAttrs(block: AnvilBlock, ask: Ask): string {
  if (ask.mode === 'display') return ''
  const select = PICK_KINDS.has(block.kind) ? ` data-select="${isMulti(block) ? 'many' : 'one'}"` : ''
  return ` data-stamp-state="${ask.mode}"${select}${ask.mode === 'open' ? ' data-anvil-interactive' : ''}`
}
