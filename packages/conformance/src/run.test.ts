/**
 * The reference implementation, run against the corpus.
 *
 * Every case gets four things whether it asks for them or not:
 *   1. the declared expectations;
 *   2. no throw, on the whole source;
 *   3. no throw, on EVERY PREFIX of the source (§5 -- a fence arrives token by
 *      token, so every prefix is a real input a renderer will see);
 *   4. no throw in the renderer, on every prefix, for the same reason.
 *
 * (3) and (4) are the reason a corpus beats a pile of hand-written tests: every
 * case added for a feature also becomes a totality case, for free.
 */
import { describe, expect, test } from 'bun:test'
import {
  type AnvilAnswer,
  type AnvilBlock,
  type AnvilDoc,
  type AnvilField,
  attrNumber,
  blockA11y,
  checkField,
  optionAlt,
  chartDelta,
  chartDomain,
  defaulted,
  flowGraph,
  liveRows,
  liveSource,
  parseAnvil,
  recommended,
  STAMP_REFUSALS,
  stampAnswer,
  stampXml,
  taskProgress,
} from '@anvil-md/parser'
import { renderAnvilFence } from '@anvil-md/render-html'
import { type BlockExpectation, cases, coveredSections, CORPUS, type StampExpectation } from './index'

function flatten(doc: AnvilDoc): AnvilBlock[] {
  const out: AnvilBlock[] = []
  const walk = (bs: AnvilBlock[]): void => {
    for (const b of bs) {
      out.push(b)
      walk(b.children)
    }
  }
  walk(doc.blocks)
  return out
}

function depth(blocks: AnvilBlock[], at = 0): number {
  let deepest = at
  for (const b of blocks) {
    if (!b.children.length) continue
    deepest = Math.max(deepest, depth(b.children, at + 1))
  }
  return deepest
}

function checkBlock(actual: AnvilBlock, want: BlockExpectation, where: string): void {
  const at = (what: string) => `${where} ${what}`

  // The corpus is plain JSON, so every expectation is a widened `string`. The
  // actual side is narrowed to unions; compare as strings on purpose, or an
  // implementation that adds a kind cannot express it in the corpus.
  if (want.kind !== undefined) expect(String(actual.kind), at('kind')).toBe(want.kind)
  if (want.id !== undefined) expect(actual.id, at('id')).toBe(want.id)
  if (want.derivedId !== undefined) expect(actual.derivedId, at('derivedId')).toBe(want.derivedId)
  if (want.prompt !== undefined) expect(actual.prompt, at('prompt')).toBe(want.prompt)
  if (want.subtext !== undefined) expect(actual.subtext, at('subtext')).toBe(want.subtext)

  if (want.optionValues) expect(actual.options.map(o => o.value), at('option values')).toEqual(want.optionValues)
  if (want.optionLabels) expect(actual.options.map(o => o.label), at('option labels')).toEqual(want.optionLabels)
  if (want.optionDanger) expect(actual.options.map(o => o.danger === true), at('option danger')).toEqual(want.optionDanger)
  if (want.recommended !== undefined) expect(recommended(actual) ?? '', at('recommended')).toBe(want.recommended)
  if (want.defaults) expect(defaulted(actual), at('defaults')).toEqual(want.defaults)

  if (want.taskStates) expect(actual.tasks.map(t => String(t.state)), at('task states')).toEqual(want.taskStates)
  if (want.taskRefs) expect(actual.tasks.map(t => t.ref), at('task refs')).toEqual(want.taskRefs)
  if (want.taskLabels) expect(actual.tasks.map(t => t.label), at('task labels')).toEqual(want.taskLabels)
  if (want.taskMeta) expect(actual.tasks.map(t => t.meta), at('task meta')).toEqual(want.taskMeta)
  if (want.taskDetails) expect(actual.tasks.map(t => t.detail), at('task details')).toEqual(want.taskDetails)
  if (want.taskRollups) {
    const got = actual.tasks.map(t => (t.total === undefined ? null : `${t.done}/${t.total}`))
    expect(got, at('task rollups')).toEqual(want.taskRollups)
  }
  if (want.meta) expect(actual.meta, at('meta rows')).toEqual(want.meta)

  if (want.progress) {
    const p = taskProgress(actual)
    for (const [k, v] of Object.entries(want.progress)) {
      expect(p[k as keyof typeof p], at(`progress.${k}`)).toBe(v as never)
    }
  }

  if (want.dataLabels) expect(actual.data.map(d => d.label), at('data labels')).toEqual(want.dataLabels)
  if (want.dataValues) expect(actual.data.map(d => d.value), at('data values')).toEqual(want.dataValues)
  if (want.dataRaw) expect(actual.data.map(d => d.raw), at('data raw')).toEqual(want.dataRaw)
  if (want.dataDeltas) {
    const got = actual.data.map(d => {
      const x = chartDelta(actual, d)
      return x ? { diff: x.diff, pct: x.pct, tone: String(x.tone) } : null
    })
    expect(got, at('data deltas')).toEqual(want.dataDeltas)
  }
  if (want.domain) {
    const d = chartDomain(actual)
    for (const [k, v] of Object.entries(want.domain)) {
      expect(d[k as keyof typeof d], at(`domain.${k}`)).toBe(v as never)
    }
  }

  // The flow expectations read the RESOLVED graph, not the raw rows: implied
  // nodes, ranking and cycle-breaking are all things §4.17 requires of an
  // implementation, and none of them are visible in the parsed edge list.
  if (want.nodeIds || want.nodeStates || want.ranks || want.backEdges) {
    const g = flowGraph(actual)
    if (want.nodeIds) expect(g.nodes.map(n => n.id), at('node ids')).toEqual(want.nodeIds)
    if (want.nodeStates) expect(g.nodes.map(n => String(n.state)), at('node states')).toEqual(want.nodeStates)
    if (want.ranks) expect(g.ranks.map(r => r.map(n => n.id)), at('ranks')).toEqual(want.ranks)
    if (want.backEdges) {
      expect(g.edges.filter(e => e.back).map(e => `${e.from}>${e.to}`), at('back edges')).toEqual(want.backEdges)
    }
  }
  if (want.edges) expect(actual.edges.map(e => `${e.from}>${e.to}`), at('edges')).toEqual(want.edges)

  if (want.a11y) {
    const a = blockA11y(actual)
    for (const [k, v] of Object.entries(want.a11y)) {
      expect(a[k as keyof typeof a], at(`a11y.${k}`)).toBe(v as never)
    }
  }
  if (want.optionAlts) expect(actual.options.map(optionAlt), at('option alts')).toEqual(want.optionAlts)
  if (want.fieldTypes) expect(actual.fields.map(f => String(f.type)), at('field types')).toEqual(want.fieldTypes)
  if (want.dialNames) expect(actual.dials.map(d => d.name), at('dial names')).toEqual(want.dialNames)
  if (want.dialValues) expect(actual.dials.map(d => d.value), at('dial values')).toEqual(want.dialValues)
  if (want.steps !== undefined) expect(attrNumber(actual, 'steps', 5), at('steps')).toBe(want.steps)
  for (const v of want.verdicts ?? []) {
    const field = actual.fields.find(f => f.name === v.field)
    expect(field, at(`field ${v.field}`)).toBeDefined()
    const got = checkField(field as AnvilField, v.value)
    expect(got.ok, at(`verdict ${v.field}=${JSON.stringify(v.value)}`)).toBe(v.ok)
    if (v.reason !== undefined) {
      expect(got.ok ? '' : got.reason, at(`reason ${v.field}=${JSON.stringify(v.value)}`)).toBe(v.reason)
    }
  }
  if (want.liveFn !== undefined) expect(liveSource(actual)?.fn ?? '', at('live fn')).toBe(want.liveFn)
  if (want.liveArgs) {
    // Entries, not toEqual on the objects: an own `__proto__` key is the case
    // being pinned, and object equality is exactly where it would be lost.
    expect(Object.entries(liveSource(actual)?.args ?? {}), at('live args')).toEqual(Object.entries(want.liveArgs))
  }
  for (const [i, r] of (want.liveRows ?? []).entries()) {
    const read = liveRows(r.result)
    const got = read.options
    expect(got.map(o => o.value), at(`live rows ${i} values`)).toEqual(r.values)
    if (r.labels) expect(got.map(o => o.label), at(`live rows ${i} labels`)).toEqual(r.labels)
    if (r.alts) expect(got.map(optionAlt), at(`live rows ${i} alts`)).toEqual(r.alts)
    if (r.warnings) expect(read.warnings, at(`live rows ${i} warnings`)).toEqual(r.warnings)
  }
}

/** The host's answer, as `stampAnswer` takes it. */
function answerOf(a: StampExpectation['answer']): AnvilAnswer {
  if (a.picks) return { kind: 'pick', values: a.picks }
  if (a.fields) return { kind: 'input', fields: a.fields }
  return { kind: 'scale', values: a.dials ?? {} }
}

/** Stamps the first block and holds the result to `want` (§6, §6.5). */
function checkStamp(block: AnvilBlock | undefined, want: StampExpectation, where: string): void {
  expect(block, `${where}: no block to stamp`).toBeDefined()
  expect(Object.keys(want.answer).length, `${where}: an answer has exactly one key`).toBe(1)
  expect((want.xml === undefined) !== (want.refused === undefined), `${where}: exactly one of xml and refused`).toBe(true)
  // The offered rows arrive as a host hands them over: untyped JSON, `fn`
  // possibly missing. The runner passes them on as they are, past the type.
  const offered = want.offered && { fn: want.offered.fn as string, rows: want.offered.rows.map(r => ({ ...r })) }
  const got = stampAnswer(block as AnvilBlock, answerOf(want.answer), offered ? { offered } : {})
  if (want.refused !== undefined) {
    expect(STAMP_REFUSALS as readonly string[], `${where}: "${want.refused}" is no §6.5 code`).toContain(want.refused)
    expect(got.ok ? `stamped:\n${stampXml(got.stamp)}` : got.code, `${where} refusal`).toBe(want.refused)
  } else {
    expect(got.ok ? stampXml(got.stamp) : `refused, ${got.code}: ${got.refused}`, `${where} stamp`).toBe(want.xml as string)
  }
}

describe('conformance corpus', () => {
  test('the corpus is well formed and every case id is unique', () => {
    expect(CORPUS.version).toBe(1)
    const ids = cases().map(c => c.id)
    expect(new Set(ids).size, 'duplicate case id').toBe(ids.length)
    for (const c of cases()) {
      expect(c.spec, `${c.id} names no spec section`).toBeTruthy()
      expect(c.title.length, `${c.id} has no title`).toBeGreaterThan(0)
    }
  })

  test('no case asserts nothing', () => {
    // A case whose `expect` has no keys the runner reads is a green test that
    // proves nothing, and it is invisible in a passing suite.
    const vacuous: string[] = []
    for (const c of cases()) {
      const e = c.expect
      const asserts =
        (e.blocks?.length ?? 0) > 0 ||
        e.topLevelKinds !== undefined ||
        (e.tree?.length ?? 0) > 0 ||
        e.maxDepth !== undefined ||
        e.warnings !== undefined ||
        (e.warningsContain?.length ?? 0) > 0 ||
        (e.htmlContains?.length ?? 0) > 0 ||
        (e.htmlExcludes?.length ?? 0) > 0 ||
        Object.keys(e.htmlCount ?? {}).length > 0 ||
        e.stamp !== undefined ||
        (e.read?.length ?? 0) > 0 ||
        e.neverThrows === true
      if (!asserts) vacuous.push(c.id)
    }
    expect(vacuous).toEqual([])
  })

  test('the runner actually compares -- a wrong expectation fails', () => {
    // Guards the guard. If checkBlock ever stops reading a key, this catches it
    // rather than the whole corpus quietly going green.
    const doc = parseAnvil('@card id=c\n- [x] a\n- [ ] b')
    const block = doc.blocks[0] as AnvilBlock
    expect(() => checkBlock(block, { taskStates: ['done', 'todo'] }, 'self')).not.toThrow()
    expect(() => checkBlock(block, { taskStates: ['todo', 'todo'] }, 'self')).toThrow()
    expect(() => checkBlock(block, { progress: { done: 9 } }, 'self')).toThrow()
    expect(() => checkBlock(block, { taskRollups: ['1/2', null] }, 'self')).toThrow()

    const chart = parseAnvil('@chart id=c\n- a | 4\n- b | 9').blocks[0] as AnvilBlock
    expect(() => checkBlock(chart, { dataValues: [4, 9], domain: { top: 9 } }, 'self')).not.toThrow()
    expect(() => checkBlock(chart, { dataValues: [4, 8] }, 'self')).toThrow()
    expect(() => checkBlock(chart, { domain: { floor: 4 } }, 'self')).toThrow()

    const stat = parseAnvil('@chart id=s render=stat better=up\n- a | 12 | was=10').blocks[0] as AnvilBlock
    expect(() => checkBlock(stat, { dataDeltas: [{ diff: 2, pct: 20, tone: 'good' }] }, 'self')).not.toThrow()
    expect(() => checkBlock(stat, { dataDeltas: [{ diff: 2, pct: 20, tone: 'bad' }] }, 'self')).toThrow()

    const pick = parseAnvil('@choice id=p recommend=b\n- a | A\n- b | B').blocks[0] as AnvilBlock
    expect(() => checkBlock(pick, { recommended: 'b' }, 'self')).not.toThrow()
    expect(() => checkBlock(pick, { recommended: '' }, 'self')).toThrow()
    expect(() => checkBlock(pick, { optionDanger: [false, false] }, 'self')).not.toThrow()
    expect(() => checkBlock(pick, { optionDanger: [true, false] }, 'self')).toThrow()

    const preset = parseAnvil('@choice id=p select=many default=b\n- a | A\n- b | B').blocks[0] as AnvilBlock
    expect(() => checkBlock(preset, { defaults: ['b'] }, 'self')).not.toThrow()
    expect(() => checkBlock(preset, { defaults: [] }, 'self')).toThrow()

    const input = parseAnvil('@input id=i\n_ n* | number | N | max=9').blocks[0] as AnvilBlock
    expect(() => checkBlock(input, { verdicts: [{ field: 'n', value: '10', ok: false, reason: 'max' }] }, 'self')).not.toThrow()
    expect(() => checkBlock(input, { verdicts: [{ field: 'n', value: '10', ok: true }] }, 'self')).toThrow()
    expect(() => checkBlock(input, { verdicts: [{ field: 'n', value: '', ok: false, reason: 'max' }] }, 'self')).toThrow()

    const live = parseAnvil('@choice id=l query="a.b k=v"\n- x | X').blocks[0] as AnvilBlock
    expect(() => checkBlock(live, { liveFn: 'a.b', liveArgs: { k: 'v' } }, 'self')).not.toThrow()
    expect(() => checkBlock(live, { liveFn: '' }, 'self')).toThrow()
    expect(() => checkBlock(live, { liveArgs: { k: 'w' } }, 'self')).toThrow()
    expect(() => checkBlock(live, { liveRows: [{ result: [{ value: 'a' }], values: ['a'] }] }, 'self')).not.toThrow()
    expect(() => checkBlock(live, { liveRows: [{ result: [{ value: 'a' }], values: [] }] }, 'self')).toThrow()
    expect(() => checkBlock(live, { liveRows: [{ result: [{ value: 'a' }, { value: 'a' }], values: ['a'], warnings: [] }] }, 'self')).toThrow()

    const flow = parseAnvil('@flow id=f\n- a -> b\n- b -> a').blocks[0] as AnvilBlock
    expect(() => checkBlock(flow, { nodeIds: ['a', 'b'], backEdges: ['b>a'] }, 'self')).not.toThrow()
    expect(() => checkBlock(flow, { backEdges: [] }, 'self')).toThrow()
    expect(() => checkBlock(flow, { ranks: [['a', 'b']] }, 'self')).toThrow()

    const one = parseAnvil('@choice id=o\n- a | A\n- b | B').blocks[0]
    const xml = '<stamp block="o" kind="choice" value="a" label="A">\nI picked A.\n</stamp>'
    expect(() => checkStamp(one, { answer: { picks: ['a'] }, xml }, 'self')).not.toThrow()
    expect(() => checkStamp(one, { answer: { picks: ['b'] }, xml }, 'self')).toThrow()
    expect(() => checkStamp(one, { answer: { picks: ['a', 'b'] }, refused: 'wrongCount' }, 'self')).not.toThrow()
    expect(() => checkStamp(one, { answer: { picks: ['a', 'b'] }, refused: 'notOffered' }, 'self')).toThrow()
    expect(() => checkStamp(one, { answer: { picks: ['a'] }, refused: 'wrongCount' }, 'self')).toThrow()
    expect(() => checkStamp(one, { answer: { picks: ['a', 'b'] }, refused: 'tooMany' }, 'self')).toThrow()
    expect(() => checkStamp(one, { answer: { picks: ['a'], dials: {} }, xml }, 'self')).toThrow()
    expect(() => checkStamp(one, { answer: { picks: ['a'] } }, 'self')).toThrow()
  })

  test('the corpus covers every section that defines a block', () => {
    const covered = coveredSections()
    // Not "every section": §7 is the stamp's lifecycle on a server, which no
    // parser can be held to. §6.2 and §6.5 are the stamp and its refusals.
    for (const s of ['4.1', '4.1.2', '4.1.3', '4.3', '4.3.1', '9.13', '4.5', '4.8', '4.12.1', '4.13', '4.14', '4.15.1', '4.16.2', '4.17.3', '6.2', '6.5', '8.3', '11']) {
      expect(covered, `no case pins §${s}`).toContain(s)
    }
  })

  for (const c of cases()) {
    describe(`${c.id} (§${c.spec})`, () => {
      const doc = parseAnvil(c.source, { partial: c.partial === true })
      const all = flatten(doc)
      const html = renderAnvilFence(c.source, c.partial !== true)
      const e = c.expect

      test(c.title, () => {
        if (e.topLevelKinds) expect(doc.blocks.map(b => String(b.kind))).toEqual(e.topLevelKinds)

        if (e.blocks) {
          for (const [i, want] of e.blocks.entries()) {
            const actual = doc.blocks[i]
            expect(actual, `${c.id}: no block at index ${i}`).toBeDefined()
            checkBlock(actual as AnvilBlock, want, `${c.id} block[${i}]`)
          }
        }

        if (e.tree) {
          for (const [i, want] of e.tree.entries()) {
            const actual = doc.blocks[i]
            expect(String(actual?.kind), `${c.id} tree[${i}] kind`).toBe(want.kind)
            expect(actual?.children.map(x => x.id), `${c.id} tree[${i}] children`).toEqual(want.children)
          }
        }

        if (e.maxDepth !== undefined) expect(depth(doc.blocks)).toBeLessThanOrEqual(e.maxDepth)

        const warnings = all.flatMap(b => b.warnings)
        if (e.warnings) expect(warnings, `${c.id} expected no warnings`).toEqual(e.warnings)
        for (const needle of e.warningsContain ?? []) {
          expect(warnings.join(' · '), `${c.id} missing warning`).toContain(needle)
        }

        for (const needle of e.htmlContains ?? []) expect(html, `${c.id} html missing`).toContain(needle)
        for (const needle of e.htmlExcludes ?? []) expect(html, `${c.id} html leaked`).not.toContain(needle)
        for (const [needle, n] of Object.entries(e.htmlCount ?? {})) {
          const found = html.split(needle).length - 1
          expect(found, `${c.id} count of ${JSON.stringify(needle)}`).toBe(n)
        }

        if (e.stamp) checkStamp(doc.blocks[0], e.stamp, c.id)

        // §6.2 reading: the reference has no reader, so the ports run these.
        // Held here to what a reader can return at all: a tag it took out of
        // the text, with the block and kind every tag must name.
        for (const [i, r] of (e.read ?? []).entries()) {
          expect(typeof r.text, `${c.id} read[${i}] text`).toBe('string')
          if (r.prose !== undefined) expect(typeof r.prose, `${c.id} read[${i}] prose`).toBe('string')
          for (const [j, tag] of r.tags.entries()) {
            const where = `${c.id} read[${i}] tag[${j}]`
            expect(tag.block.trim() !== '' && tag.kind.trim() !== '', `${where}: a tag names its block and kind`).toBe(true)
            expect(r.text, `${where}: the text holds no stamp tag`).toContain('<stamp')
            expect(Array.isArray(tag.attrs) && Array.isArray(tag.children) && typeof tag.body === 'string', where).toBe(true)
          }
        }

        if (c.sameDerivedIdAs !== undefined) {
          const other = parseAnvil(c.sameDerivedIdAs).blocks
          const mine = doc.blocks.filter(b => b.derivedId).map(b => b.id)
          const theirs = other.filter(b => b.derivedId).map(b => b.id)
          // Content decides the id, never position (§11).
          expect(mine.some(id => theirs.includes(id)), `${c.id} derived ids drifted`).toBe(true)
        }
      })

      // Every case is also a totality case. This is the point of the corpus.
      test('no prefix of the source makes the parser or the renderer throw', () => {
        for (let i = 0; i <= c.source.length; i++) {
          const slice = c.source.slice(0, i)
          expect(() => parseAnvil(slice, { partial: true })).not.toThrow()
          expect(() => renderAnvilFence(slice, false)).not.toThrow()
        }
      })
    })
  }
})
