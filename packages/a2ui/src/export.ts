/**
 * ANVIL to A2UI v1.0 (basic catalog).
 *
 * One SURFACE per top-level block, because a stamp is keyed by block and a
 * surface is what an A2UI renderer creates, updates and deletes as a unit. A
 * `@grid` or `@stack` keeps its children on its own surface.
 *
 * What maps, and how:
 *
 *   @choice / @gallery select=one   one Button per row; the click stamps (§9.12)
 *   @choice / @gallery select=many  ChoicePicker + a submit Button
 *   @input                          TextField / CheckBox / DateTimeInput, with
 *                                   the field's checks as `@checks` (checks.ts)
 *   @scale                          one Slider per dial + a submit Button
 *   @note                           Text, markdown body
 *   @grid / @stack                  Column
 *   everything else                 Text, and a warning naming what was lost
 *
 * Every control dispatches ONE event, `anvil.stamp`, whose context names the
 * block. The bridge (bridge.ts) turns that into a stamp and refuses the second
 * one. Nothing here is parsed and then dropped in silence (§11): anything the
 * basic catalog cannot draw is said in `warnings`.
 */
import {
  type AnvilBlock,
  type AnvilOption,
  answerable,
  attrString,
  blockA11y,
  defaulted,
  DIAL_KINDS,
  FIELD_KINDS,
  firstOfEach,
  galleryRender,
  isContainer,
  isMulti,
  liveSource,
  onlyTheFirst,
  optionAlt,
  parseAnvil,
  PICK_KINDS,
  recommended,
  safeUrl,
  scaleSteps,
  STAMP_KINDS,
} from '@anvil-md/parser'
import { fieldChecks } from './checks'
import { md, ptr } from './text'
import { type A11yAttributes, type A2UIMessage, BASIC_CATALOG, type CheckRule, type Component, STAMP_EVENT } from './types'

/** §4.1.2: the rows a host function returned for a block, before export. */
export interface Offer {
  fn: string
  rows: AnvilOption[]
}

export interface ExportOptions {
  /** Surface ids must be unique for the renderer's lifetime; a message id is a good prefix. */
  surfacePrefix?: string
  /** Live rows, keyed by block id. A block with `query=` and no offer shows its written rows. */
  offered?: Record<string, Offer>
}

/** One answerable block on a surface, and everything the bridge needs to stamp and freeze it. */
export interface Slot {
  block: AnvilBlock
  scope: string
  /** The rows the human is shown: the offer's, else the written ones. */
  rows: AnvilOption[]
  offer?: Offer
  bodyId: string
  /** Prompt and subtext ids, kept when the block freezes. */
  head: string[]
  /** The control ids that freeze in place. */
  controls: string[]
}

export interface Surface {
  surfaceId: string
  slots: Slot[]
  message: A2UIMessage
}

export interface ExportResult {
  surfaces: Surface[]
  warnings: string[]
}

export function toA2UI(source: string, opts: ExportOptions = {}): ExportResult {
  const doc = parseAnvil(source)
  const warnings: string[] = []
  const surfaces: Surface[] = []
  const used = new Set<string>()
  const owners = answerable(doc)
  for (const block of doc.blocks) {
    const base = `${opts.surfacePrefix ?? 'anvil_'}${(block.id || 'layout').replace(/[^A-Za-z0-9_]/g, '_')}`
    let surfaceId = base
    for (let n = 2; used.has(surfaceId); n++) surfaceId = `${base}_${n}`
    used.add(surfaceId)
    const build = new Build(warnings, opts, owners)
    build.block(block, 'root')
    surfaces.push({
      surfaceId,
      slots: build.slots,
      message: {
        version: '1.0',
        createSurface: { surfaceId, catalogId: BASIC_CATALOG, components: build.components, dataModel: build.data },
      },
    })
  }
  return { surfaces, warnings }
}

class Build {
  readonly components: Component[] = []
  readonly data: Record<string, unknown> = {}
  readonly slots: Slot[] = []
  private scopes = 0

  constructor(
    private readonly warnings: string[],
    private readonly opts: ExportOptions,
    /** The first block with each id (§11): only these get a slot. */
    private readonly owners: ReadonlySet<AnvilBlock>,
  ) {}

  /** Draws `b` and returns the id of its outermost component. */
  block(b: AnvilBlock, id: string): string {
    const s = `b${this.scopes++}`
    const outer = id === 'root' ? 'root' : `${s}_card`
    if (isContainer(b.kind)) {
      if (b.kind === 'grid') this.warn(b, 'a @grid is drawn as a column; the basic catalog has no row that wraps')
      const children = b.children.map(child => this.block(child, ''))
      this.add({ id: outer, component: 'Column', children })
      return outer
    }
    const head = this.head(b, s)
    let controls: string[]
    let tail: string[] = []
    if (STAMP_KINDS.has(b.kind) && !this.owners.has(b)) controls = this.taken(b, s)
    else if (PICK_KINDS.has(b.kind)) [controls, tail] = this.pick(b, s, head)
    else if (FIELD_KINDS.has(b.kind)) [controls, tail] = this.input(b, s, head)
    else if (DIAL_KINDS.has(b.kind)) [controls, tail] = this.scale(b, s, head)
    else controls = this.show(b, s)
    const bodyId = `${s}_body`
    this.add({ id: bodyId, component: 'Column', children: [...head, ...controls, ...tail] })
    this.add({ id: outer, component: 'Card', child: bodyId, ...a11y(b) })
    return outer
  }

  private head(b: AnvilBlock, s: string): string[] {
    const ids: string[] = []
    if (b.prompt) ids.push(this.text(`${s}_prompt`, `**${md(b.prompt)}**`))
    if (b.subtext) ids.push(this.text(`${s}_sub`, md(b.subtext), 'caption'))
    return ids
  }

  /** @choice and @gallery: the rows shown, then a button each or a picker. Returns [controls, tail]. */
  private pick(b: AnvilBlock, s: string, head: string[]): [string[], string[]] {
    const offer = this.offer(b)
    const rows = this.rows(b, offer)
    const slot: Slot = { block: b, scope: s, rows, bodyId: `${s}_body`, head, controls: [] }
    if (offer) slot.offer = { fn: offer.fn, rows }
    this.slots.push(slot)
    const images = b.kind === 'gallery' && galleryRender(b) === 'image'
    if (b.kind === 'gallery' && !images) this.warn(b, `render=${galleryRender(b)} is drawn as labels; the basic catalog has no swatch or type specimen`)
    if (!isMulti(b)) {
      slot.controls = [this.buttons(b, s, rows, images)]
      return [slot.controls, []]
    }
    if (images && rows.some(r => r.img)) this.warn(b, 'select=many shows labels only; the ChoicePicker draws no images')
    const [picker, submit] = this.picker(b, s, rows)
    slot.controls = [picker]
    return [slot.controls, [submit]]
  }

  /**
   * The host's rows for `b`, or none, said: then the written rows are drawn.
   * Only query='s own function can offer rows: the stamp refuses any other's,
   * so drawing them would be buttons no press could ever stamp.
   */
  private offer(b: AnvilBlock): Offer | undefined {
    const source = liveSource(b)
    // An OWN key only: the id is the agent's, and `offered.constructor` is
    // Object itself, which skipped the warning below and threw in the stamp.
    const offers = this.opts.offered
    const given = source && offers && Object.hasOwn(offers, b.id) ? offers[b.id] : undefined
    const offer = given && given.fn === source?.fn ? given : undefined
    if (given && !offer) this.warn(b, `rows were offered by ${given.fn}, not query=${source?.fn}; the written rows are offered`)
    else if (source && !offer) this.warn(b, `query=${source.fn} was not resolved; the written rows are offered`)
    return offer
  }

  /**
   * One row per value, the first winning, as the parser holds written rows and
   * the stamp holds offered ones: drawn raw, a second `a` was a button whose
   * press stamped the first one's label.
   */
  private rows(b: AnvilBlock, offer: Offer | undefined): AnvilOption[] {
    const { kept, repeated } = firstOfEach(offer?.rows ?? b.options, r => r.value)
    for (const value of repeated) this.warn(b, onlyTheFirst('row', value))
    return kept
  }

  /** select=one: a button per row, whose press is the stamp. Returns the column's id. */
  private buttons(b: AnvilBlock, s: string, rows: AnvilOption[], images: boolean): string {
    const mark = recommended(b)
    const marked = mark && rows.some(r => r.value === mark) ? mark : undefined
    const buttons = rows.map((row, i) => {
      const id = `${s}_r${i}`
      const parts: string[] = []
      const url = images && row.img ? safeUrl(row.img) : null
      if (url) parts.push(this.add({ id: `${id}_img`, component: 'Image', url, description: optionAlt(row) }))
      parts.push(this.text(`${id}_l`, md(row.label)))
      if (row.hint) parts.push(this.text(`${id}_h`, md(row.hint), 'caption'))
      if (row.value === marked) parts.push(this.text(`${id}_rec`, 'recommended', 'caption'))
      this.add({ id: `${id}_c`, component: 'Column', children: parts })
      const button: Component = {
        id,
        component: 'Button',
        child: `${id}_c`,
        action: { event: { name: STAMP_EVENT, context: { block: b.id, value: row.value } } },
      }
      if (row.alt) button['@accessibility'] = { label: row.alt }
      return this.add(button)
    })
    return this.add({ id: `${s}_rows`, component: 'Column', children: buttons })
  }

  /** select=many: a picker and its submit. Returns [picker, submit]. */
  private picker(b: AnvilBlock, s: string, rows: AnvilOption[]): [string, string] {
    const path = `/${s}/picked`
    // §4.1.3: the picker starts from what arrived checked, matched against the
    // rows actually offered, exactly as the stamp will compare them. One index,
    // not a scan of the rows per default: both lists are the agent's length.
    const offered = new Set(rows.map(r => r.value))
    this.data[s] = { picked: defaulted(b).filter(v => offered.has(v)) }
    const picker = this.add({
      id: `${s}_pick`,
      component: 'ChoicePicker',
      variant: 'multipleSelection',
      options: rows.map(r => ({ label: r.hint ? `${r.label} · ${r.hint}` : r.label, value: r.value })),
      value: { '@path': path },
    })
    const submit = this.submit(b, s, { values: { '@path': path } }, [{ condition: { '@call': 'required', args: { value: { '@path': path } } } }])
    return [picker, submit]
  }

  private input(b: AnvilBlock, s: string, head: string[]): [string[], string[]] {
    const preset = new Set(defaulted(b))
    // fromEntries DEFINES each key: assigned, a field the agent named
    // `__proto__` hit Object.prototype's setter and never reached the model.
    this.data[s] = { fields: Object.fromEntries(b.fields.map(f => [f.name, f.type === 'bool' ? preset.has(f.name) : ''])) }
    const all: CheckRule[] = []
    const controls = b.fields.map((f, i) => {
      const path = `/${s}/fields/${ptr(f.name)}`
      const checks = fieldChecks(f, path)
      all.push(...checks)
      const c: Component = { id: `${s}_f${i}`, component: 'TextField', label: f.label, value: { '@path': path } }
      if (f.type === 'bool') {
        c.component = 'CheckBox'
      } else if (f.type === 'date') {
        Object.assign(c, { component: 'DateTimeInput', enableDate: true, enableTime: false })
        if (f.checks.min) c.min = f.checks.min
        if (f.checks.max) c.max = f.checks.max
      } else {
        c.variant = f.type === 'longtext' ? 'longText' : f.type === 'number' ? 'number' : f.type === 'secret' ? 'obscured' : 'shortText'
        if (f.placeholder) c.placeholder = f.placeholder
      }
      if (checks.length) c['@checks'] = checks
      return this.add(c)
    })
    this.slots.push({ block: b, scope: s, rows: [], bodyId: `${s}_body`, head, controls })
    const gate: CheckRule[] =
      all.length > 1 ? [{ condition: { '@call': 'and', args: { values: all.map(r => r.condition) } } }] : all
    return [controls, [this.submit(b, s, { fields: { '@path': `/${s}/fields` } }, gate)]]
  }

  private scale(b: AnvilBlock, s: string, head: string[]): [string[], string[]] {
    const steps = scaleSteps(b)
    this.data[s] = { dials: Object.fromEntries(b.dials.map(d => [d.name, d.value])) }
    const controls = b.dials.map((d, i) => {
      return this.add({
        id: `${s}_d${i}`,
        component: 'Slider',
        label: `${d.name}: ${d.left} to ${d.right}`,
        min: 1,
        max: steps,
        steps: steps - 1,
        value: { '@path': `/${s}/dials/${ptr(d.name)}` },
      })
    })
    this.slots.push({ block: b, scope: s, rows: [], bodyId: `${s}_body`, head, controls })
    return [controls, [this.submit(b, s, { dials: { '@path': `/${s}/dials` } }, [])]]
  }

  /**
   * A block that asks nothing the basic catalog can ask: drawn as its words.
   * Not its `-` option rows: the kinds that reach here draw none, render-html
   * draws none, and the parser has already warned they are not drawn (§11).
   */
  private show(b: AnvilBlock, s: string): string[] {
    if (b.kind === 'note') return b.prose ? [this.text(`${s}_text`, b.prose)] : []
    const lines = [
      ...b.tasks.map(t => `- [${t.state === 'done' ? 'x' : ' '}] ${md(t.label)}`),
      ...b.data.map(d => `- ${md(d.label)}: ${md(d.raw)}`),
    ]
    if (b.prose) lines.push(md(b.prose))
    const asks = attrString(b, 'ask') !== ''
    this.warn(b, `@${b.kind} has no basic-catalog equivalent; it is drawn as text${asks ? ' and cannot be answered through A2UI' : ''}`)
    return lines.length ? [this.text(`${s}_text`, lines.join('\n'))] : []
  }

  /**
   * A block whose id an earlier block already answers to (§11): a host keeps
   * the first answer to an id, so this one is its words, with no slot and
   * nothing to press.
   */
  private taken(b: AnvilBlock, s: string): string[] {
    const lines = PICK_KINDS.has(b.kind)
      ? b.options.map(r => `- ${md(r.label)}${r.hint ? ` · ${md(r.hint)}` : ''}`)
      : FIELD_KINDS.has(b.kind)
        ? b.fields.map(f => `- ${md(f.label)}`)
        : b.dials.map(d => `- ${md(d.name)}: ${md(d.left)} to ${md(d.right)}`)
    this.warn(b, 'an earlier block has this id, and an id takes one answer (§11); drawn as text, it cannot be answered')
    return lines.length ? [this.text(`${s}_text`, lines.join('\n'))] : []
  }

  private submit(b: AnvilBlock, s: string, context: Record<string, unknown>, checks: CheckRule[]): string {
    const label = this.text(`${s}_submit_l`, md(attrString(b, 'submit') || 'Submit'))
    const button: Component = {
      id: `${s}_submit`,
      component: 'Button',
      variant: 'primary',
      child: label,
      action: { event: { name: STAMP_EVENT, context: { block: b.id, ...context } } },
    }
    if (checks.length) button['@checks'] = checks
    return this.add(button)
  }

  private text(id: string, text: string, variant?: 'caption'): string {
    return this.add(variant ? { id, component: 'Text', text, variant } : { id, component: 'Text', text })
  }

  private add(c: Component): string {
    this.components.push(c)
    return c.id
  }

  private warn(b: AnvilBlock, what: string): void {
    this.warnings.push(`${b.id || `@${b.kind}`}: ${what}`)
  }
}

/** §9.13 to A2UI `@accessibility`: only what was authored or is not the default. */
function a11y(b: AnvilBlock): { '@accessibility'?: A11yAttributes } {
  const a = blockA11y(b)
  const out: A11yAttributes = {}
  if (attrString(b, 'alt').trim()) out.label = a.label
  if (attrString(b, 'desc').trim()) out.description = a.description
  if (a.live !== 'off') out.live = a.live
  if (a.hidden) out.hidden = true
  return Object.keys(out).length ? { '@accessibility': out } : {}
}
