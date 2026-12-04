/**
 * The record half of tests/differential/main.rs: the reference parser's
 * answer for every source on stdin, as JSON on stdout.
 *
 *   stdin:  [{ "source": "...", "partial": false }, ...]
 *   stdout: one normalized document per source, the shape `record` in
 *           differential/shape.rs builds from the Rust crate's model
 *
 * The corpus pins what the language promises; this pins everything else the
 * reference does, field by field, on inputs nobody wrote a case for. Empty
 * optional text is written as null on both sides: the Rust model has no
 * "present but empty" for a face cell, a hint or a placeholder.
 *
 * The reference is this repository's packages/parser, or the index.ts that
 * ANVIL_PARSER names (an absolute path), to hold the crate to a reference on
 * a branch that has not landed yet.
 */
import type { AnvilAnswer, AnvilBlock } from '../../../parser/src/index'

const reference: typeof import('../../../parser/src/index') = await import(
  process.env.ANVIL_PARSER ?? '../../../parser/src/index'
)
const {
  blockA11y,
  chartDelta,
  chartDomain,
  checkField,
  defaulted,
  flowGraph,
  liveSource,
  optionAlt,
  parseAnvil,
  recommended,
  safeColor,
  safeFont,
  safeUrl,
  stampAnswer,
  stampXml,
  taskProgress,
} = reference

/** The values every field is checked against. */
const PROBES = ['', 'x', 'abc', '12', '-3.5', '1e3', '2026-02-30', '2026-01-15', 'a@b.co', 'https://x.y/z', 'true', 'false', '  ', 'ünï', '😀😀', '9999999999']

const text = (s: string | undefined): string | null => (s ? s : null)

/** Field text with every character the stamp writes specially: CR, LF, TAB, ESC, DEL. */
const CONTROLS = 'a\r\nb\tc\u001bd\u007f'

function answers(b: AnvilBlock): [AnvilAnswer, boolean][] {
  const values = b.options.map(o => o.value)
  const fields = b.fields.map(f => f.name)
  const dials = b.dials.map(d => d.name)
  const out: [AnvilAnswer, boolean][] = [
    [{ kind: 'pick', values: values.slice(0, 1) }, false],
    [{ kind: 'pick', values: values.slice(0, 2) }, true],
    [{ kind: 'pick', values: [] }, false],
    [{ kind: 'pick', values: defaulted(b) }, false],
    [{ kind: 'pick', values: ['nope'] }, false],
    [{ kind: 'pick', values: values.slice(0, 1).concat(values.slice(0, 1)) }, false],
    [{ kind: 'input', fields: {} }, false],
    [{ kind: 'input', fields: Object.fromEntries(fields.map(f => [f, 'x'])) }, false],
    [{ kind: 'input', fields: Object.fromEntries(fields.map(f => [f, 'true'])) }, true],
    [{ kind: 'input', fields: Object.fromEntries(fields.map(f => [f, CONTROLS])) }, false],
    [{ kind: 'input', fields: { nope: '1' } }, false],
    [{ kind: 'scale', values: {} }, false],
    [{ kind: 'scale', values: Object.fromEntries(dials.slice(0, 1).map(d => [d, 2])) }, true],
    [{ kind: 'scale', values: Object.fromEntries(dials.slice(0, 1).map(d => [d, 99])) }, false],
  ]
  return out
}

function stamps(b: AnvilBlock): string[] {
  return answers(b).map(([answer, signed]) => {
    const r = stampAnswer(b, answer, signed ? { at: '2026-01-01T00:00:00Z', by: 'Ana' } : {})
    // A refusal is matched on its §6.5 code; the sentence is for people.
    return r.ok ? stampXml(r.stamp) : `refused: ${r.code}`
  })
}

function record(b: AnvilBlock): unknown {
  const p = taskProgress(b)
  const flow = b.kind === 'flow' ? flowGraph(b) : null
  const live = liveSource(b)
  return {
    kind: b.kind,
    id: b.id,
    derivedId: b.id ? b.derivedId : null,
    prompt: b.prompt,
    subtext: b.subtext,
    attrs: Object.entries(b.attrs),
    options: b.options.map(o => ({
      value: o.value,
      label: o.label,
      hint: text(o.hint),
      danger: o.danger === true,
      img: text(o.img),
      swatch: o.swatch ?? [],
      font: text(o.font),
      sample: text(o.sample),
      alt: text(o.alt),
      accessible: optionAlt(o),
      allow: [o.value, o.label, o.img ?? '', o.font ?? '', ...(o.swatch ?? [])].map(v => [safeColor(v), safeFont(v), safeUrl(v)]),
    })),
    fields: b.fields.map(f => ({
      name: f.name,
      type: f.type,
      label: f.label,
      placeholder: text(f.placeholder),
      required: f.required,
      checks: [f.checks.min ?? null, f.checks.max ?? null, f.checks.pattern ?? null, f.checks.error ?? null],
      probes: PROBES.map(v => {
        const r = checkField(f, v)
        return r.ok ? 'ok' : r.reason
      }),
    })),
    dials: b.dials.map(d => [d.name, d.left, d.right, d.value]),
    tasks: b.tasks.map(t => ({
      state: t.state,
      ref: t.ref,
      label: t.label,
      meta: t.meta,
      detail: t.detail,
      rollup: t.total === undefined ? null : `${t.done}/${t.total}`,
    })),
    data: b.data.map(d => {
      const delta = chartDelta(b, d)
      return {
        label: d.label,
        value: d.value,
        note: d.note,
        raw: d.raw,
        was: d.was ?? null,
        wasRaw: d.was === undefined ? null : (d.wasRaw ?? null),
        better: d.better ?? null,
        delta: delta ? [delta.diff, delta.pct, delta.direction, delta.tone] : null,
      }
    }),
    nodes: b.nodes.map(n => [n.id, n.label, n.note, n.state, n.shape, n.declared]),
    edges: b.edges.map(e => [e.from, e.to, e.label, e.undirected]),
    meta: b.meta,
    prose: b.prose,
    warnings: b.warnings,
    children: b.children.map(record),
    progress: [p.done, p.total, p.pct, p.rollup, p.counts.todo, p.counts.flight, p.counts.done, p.counts.blocked],
    domain: b.kind === 'chart' ? (d => [d.floor, d.top, d.zeroPct, d.authoredTop, d.authoredFloor])(chartDomain(b)) : null,
    flow: flow && {
      nodes: flow.nodes.map(n => [n.id, n.label, n.note, n.state, n.shape, n.declared]),
      ranks: flow.ranks.map(r => r.map(n => n.id)),
      edges: flow.edges.map(e => [e.from, e.to, e.label, e.undirected, e.fromRank, e.toRank, e.back]),
      dropped: flow.dropped,
    },
    a11y: (a => [a.label, a.description, a.live, a.hidden])(blockA11y(b)),
    live: live && { fn: live.fn, args: Object.entries(live.args) },
    recommended: recommended(b),
    defaulted: defaulted(b),
    stamps: stamps(b),
  }
}

const inputs = JSON.parse(await Bun.stdin.text()) as { source: string; partial: boolean }[]
const out = inputs.map(({ source, partial }) => {
  const doc = parseAnvil(source, { partial })
  return { partial: doc.partial, blocks: doc.blocks.map(record) }
})
// A lone surrogate (a UTF-16 slice through an emoji) cannot cross into Rust,
// whose strings are always well formed; it arrives as U+FFFD.
process.stdout.write(JSON.stringify(out, (_, v) => (typeof v === 'string' ? v.toWellFormed() : v)))
