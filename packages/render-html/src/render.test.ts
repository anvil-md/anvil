import { describe, expect, test } from 'bun:test'
import { CORPUS } from '@anvil-md/conformance'
import { EXAMPLES } from '../../../site/src/content/examples'
import { DEFAULT_SOURCE, PRESETS } from '../../../site/src/scripts/playground'
import { type AnvilBlock, type AnvilDial, parseAnvil } from '@anvil-md/parser'
import { renderScale } from './blocks'
import { type CardFace, renderAnvilFence } from './render'

function stylesheet(): Promise<string> {
  return Bun.file(new URL('../anvil.css', import.meta.url)).text()
}

/** The declarations of the one top-level rule whose selector is exactly `selector`. */
function declarations(css: string, selector: string): Record<string, string> {
  const flat = css.replace(/\/\*[\s\S]*?\*\//g, '')
  const at = flat.indexOf(`\n${selector} {`)
  if (at < 0) return {}
  const body = flat.slice(flat.indexOf('{', at) + 1, flat.indexOf('}', at))
  return Object.fromEntries(
    body
      .split(';')
      .map(d => [d.slice(0, d.indexOf(':')).trim(), d.slice(d.indexOf(':') + 1).trim()])
      .filter(([k]) => k),
  )
}

interface Box {
  x: number
  y: number
  w: number
  h: number
  text?: string
}

/** Every node outline and every edge label in a rendered flow, as boxes in the svg's own units. */
function flowBoxes(html: string): { nodes: Box[]; labels: Box[]; view: Box } {
  const num = (m: RegExpMatchArray, i: number): number => Number(m[i])
  const nodes: Box[] = [
    ...html.matchAll(/<rect class="anvil-flow-box" x="([-\d.]+)" y="([-\d.]+)" width="([\d.]+)" height="([\d.]+)"/g),
  ].map(m => ({ x: num(m, 1), y: num(m, 2), w: num(m, 3), h: num(m, 4) }))
  for (const m of html.matchAll(/<polygon class="anvil-flow-box" points="([^"]+)"/g)) {
    const pts = (m[1] as string).split(' ').map(p => p.split(',').map(Number) as [number, number])
    const xs = pts.map(p => p[0])
    const ys = pts.map(p => p[1])
    nodes.push({ x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) })
  }
  const labels = [
    ...html.matchAll(
      /<g class="anvil-flow-tag"><rect x="([-\d.]+)" y="([-\d.]+)" width="([\d.]+)" height="([\d.]+)"[^>]*><\/rect><text[^>]*>([^<]*)<\/text>/g,
    ),
  ].map(m => ({ x: num(m, 1), y: num(m, 2), w: num(m, 3), h: num(m, 4), text: m[5] }))
  const v = /anvil-flow-svg" viewBox="([-\d.]+) ([-\d.]+) ([\d.]+) ([\d.]+)"/.exec(html)
  const view = v ? { x: num(v, 1), y: num(v, 2), w: num(v, 3), h: num(v, 4) } : { x: 0, y: 0, w: 0, h: 0 }
  return { nodes, labels, view }
}

function overlap(a: Box, b: Box): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/**
 * Each pair of label boxes that touch, each label that lies on a node, and each
 * label the viewBox slices, by name. Empty means every label can be read.
 */
function collisions(html: string): string[] {
  const { nodes, labels, view } = flowBoxes(html)
  const out: string[] = []
  labels.forEach((l, i) => {
    for (const o of labels.slice(i + 1)) if (overlap(l, o)) out.push(`"${l.text}" covers "${o.text}"`)
    for (const n of nodes) if (overlap(l, n)) out.push(`"${l.text}" covers the node at ${n.x},${n.y}`)
    // `re-request` once drew as `equest`: a label the frame cuts is a label lost.
    const inside = l.x >= view.x && l.y >= view.y && l.x + l.w <= view.x + view.w && l.y + l.h <= view.y + view.h
    if (!inside) out.push(`"${l.text}" is cut by the frame`)
  })
  return out
}

type Pt = [number, number]

/** How each path command moves the pen. The renderer writes M, H and V; L is here so a diagonal is still read. */
const PEN: Record<string, { args: number; to: (at: Pt, a: number[]) => Pt }> = {
  M: { args: 2, to: (_, a) => [a[0] as number, a[1] as number] },
  L: { args: 2, to: (_, a) => [a[0] as number, a[1] as number] },
  H: { args: 1, to: (at, a) => [a[0] as number, at[1]] },
  V: { args: 1, to: (at, a) => [at[0], a[0] as number] },
}

/** Every edge in a rendered flow, as the corners its path turns at, in the svg's own units. */
function flowWires(html: string): { back: boolean; points: Pt[] }[] {
  return [...html.matchAll(/<path class="anvil-flow-edge([^"]*)" d="([^"]+)"/g)].map(m => {
    const tokens = (m[2] as string).trim().split(/\s+/)
    const points: Pt[] = []
    let at: Pt = [0, 0]
    for (let i = 0; i < tokens.length; ) {
      const pen = PEN[tokens[i++] as string]
      if (!pen) break
      at = pen.to(at, tokens.slice(i, i + pen.args).map(Number))
      i += pen.args
      points.push(at)
    }
    return { back: (m[1] as string).includes('anvil-flow-back'), points }
  })
}

/** Each straight leg of a wire, as a box with no width or no height. */
function legs(points: Pt[]): Box[] {
  return points.slice(1).map((b, i) => {
    const a = points[i] as Pt
    return { x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), w: Math.abs(a[0] - b[0]), h: Math.abs(a[1] - b[1]) }
  })
}

/**
 * Each wire leg that runs through the inside of a node. A wire's own ends sit
 * on a box's edge, which is not inside it: `fix -> review` ran under the Merge
 * box, and `a -> c` ran straight through the Beta step it skipped.
 */
function wiresThroughNodes(html: string): string[] {
  const { nodes } = flowBoxes(html)
  const inside = (l: Box, n: Box): boolean =>
    l.x < n.x + n.w - 0.5 && l.x + l.w > n.x + 0.5 && l.y < n.y + n.h - 0.5 && l.y + l.h > n.y + 0.5
  return flowWires(html).flatMap((w, i) =>
    legs(w.points).flatMap((l, k) => nodes.filter(n => inside(l, n)).map(n => `wire ${i} leg ${k} runs through the node at ${n.x},${n.y}`)),
  )
}

/**
 * Each pair of returns that overlap along the flow and run their lanes on one
 * line. A return's lane is its outermost leg along the flow: the leftmost
 * vertical of a downward flow, the lowest horizontal of a rightward one. Every
 * return once used the same lane, so `c -> b` and `d -> a` drew one line and
 * stacked their labels.
 */
function sharedLanes(html: string): string[] {
  const down = html.includes('data-dir="down"')
  const lanes = flowWires(html)
    .filter(w => w.back)
    .map(w => {
      const along = legs(w.points).filter(l => (down ? l.w === 0 : l.h === 0))
      const out = along.reduce((m, l) => ((down ? l.x < m.x : l.y > m.y) ? l : m), along[0] as Box)
      return down ? { at: out.x, lo: out.y, hi: out.y + out.h } : { at: out.y, lo: out.x, hi: out.x + out.w }
    })
  return lanes.flatMap((a, i) =>
    lanes
      .slice(i + 1)
      .filter(b => Math.abs(a.at - b.at) < 1 && a.lo <= b.hi && b.lo <= a.hi)
      .map(() => `two returns share the lane at ${a.at}`),
  )
}

/** Each wire corner the viewBox cuts off: a lane drawn outside the frame is a return nobody sees. */
function wiresCut(html: string): string[] {
  const { view } = flowBoxes(html)
  return flowWires(html).flatMap((w, i) =>
    w.points
      .filter(([x, y]) => x < view.x || y < view.y || x > view.x + view.w || y > view.y + view.h)
      .map(([x, y]) => `wire ${i} reaches ${x},${y}, outside the frame`),
  )
}

/** Everything a drawn flow must never do, for each flow in the html. Empty means it reads. */
function flowFaults(html: string): string[] {
  return html
    .split('<div class="anvil-flow"')
    .slice(1)
    .flatMap(flow => [...collisions(flow), ...wiresThroughNodes(flow), ...sharedLanes(flow), ...wiresCut(flow)])
}

const CHOICE = `@choice id=deploy-target
? Where should I ship this?
: Staging is wiped nightly.
- prod   | Production  | live traffic, no undo
- !wipe  | Start over  | we bin the existing brand
- hold   | Nowhere yet`

const CARD = `@card id=ANV-114 type=story status=flight as=14:02
? Payment retry ladder
: Three attempts, then dead-letter.
+ 5 pts | high | Sprint 24
- [x] ANV-115 | Retry scheduler | Ana
- [~] ANV-117 | Dead-letter queue | Kit
> Needs the SQS policy from infra.
- [!] ANV-118 | Alerting hook | blocked on ANV-117
- [ ] ANV-119 | Metrics`

const BOARD = `@board id=sprint-24 max=2
? Sprint 24
- [ ] ANV-119 | Metrics
- [ ] ANV-120 | Runbook entry
- [ ] ANV-121 | Load test
- [~] ANV-117 | Dead-letter queue
- [x] ANV-115 | Retry scheduler`

const GRID = `@grid cols=3 min=16rem gap=tight
@card id=a
? A
- [x] one
@stack
@note
> nested
@end
@end`

const MESSAGE = `@message channel=email to="j@duplo.org" cc="ana@x.dev, kit@x.dev" from="bot@frst.dev" ask="Send it?"
? Re: the retry ladder
> Hey Jonas,
>
> The retry ladder is in. Three attempts, then dead-letter.
+ patch.diff | 4 KB`

const CHART = `@chart id=signups render=bar unit=k as=14:02
? Signups by week
: Week 22 is the launch.
- W21 | 3.2
- W22 | 4.8 | launch
- W23 | 4.1`

const FLOW = `@flow id=retry dir=right as=14:02
? Payment retry ladder
- [x] charge | Charge | 1st attempt
- [~] retry1 | Retry 1
- [!] dlq | Dead letter | shape=round
- charge -> retry1 | fails
- retry1 -> dlq | 2h
- retry1 -> charge | recovered`

const FIXTURES = [
  CHOICE,
  MESSAGE,
  CHART,
  FLOW,
  '@chart render=spark values=12,14,11,19,24,22,31 unit=ms goal=20',
  '@chart render=column\n- a | -4\n- b | 8',
  '@chart render=dot\n- a | 1\n- b | 2',
  '@flow dir=down\n- a -> b -> c\n- c -> a',
  '@flow\n- lonely | Lonely',
  '@message channel=whatsapp to="+66900" sent=14:07\n> shipped',
  '@message channel=nope danger phrase=SEND\n? x\n> y',
  '@gallery id=m render=image\n- a | A | img=https://x.test/a.jpg',
  '@input id=c\n_ a* | longtext | Notes',
  '@scale id=t steps=7\n% a | Lo | Hi | 2',
  '@note tone=warn\n> careful',
  '@choice id=x\n- a | A | b=|c\\| | img=',
  CARD,
  BOARD,
  GRID,
]

/** The ```anvil fences in a Markdown document that hold a @flow. */
function flowFences(markdown: string): string[] {
  return [...markdown.matchAll(/^```anvil\n([\s\S]*?)^```$/gm)].map(m => m[1] as string).filter(f => /^@flow\b/m.test(f))
}

/**
 * Every @flow a reader of this project meets: the SPEC.md and README.md fences,
 * the conformance corpus, the site's examples and its playground presets. A
 * routing rule checked on one hand-made case was how `fix -> review` reached
 * the live site running under the Merge box.
 */
const SHIPPED_FLOWS: { name: string; source: string }[] = [
  ...(await Promise.all(
    ['SPEC.md', 'README.md'].map(async doc =>
      flowFences(await Bun.file(new URL(`../../../${doc}`, import.meta.url)).text()).map((source, i) => ({ name: `${doc} flow ${i + 1}`, source })),
    ),
  )).flat(),
  ...CORPUS.cases.filter(c => /^@flow\b/m.test(c.source)).map(c => ({ name: `corpus ${c.id}`, source: c.source })),
  ...EXAMPLES.filter(e => /^@flow\b/m.test(e.source)).map(e => ({ name: `example ${e.id}`, source: e.source })),
  ...[...PRESETS, { id: 'default', source: DEFAULT_SOURCE }]
    .filter(p => /^@flow\b/m.test(p.source))
    .map(p => ({ name: `playground ${p.id}`, source: p.source })),
]

/** The same flows the other way round: `dir=down` becomes the default `right`, and the default becomes `down`. */
function turned(source: string): string {
  return source.replace(/^@flow\b.*$/gm, line =>
    /\bdir=down\b/.test(line) ? line.replace(/\s*\bdir=down\b/, '') : `${line.replace(/\s*\bdir=\w+/, '')} dir=down`,
  )
}

describe('renderAnvilFence', () => {
  test('emits a block per parsed block and marks streaming', () => {
    expect(renderAnvilFence(CHOICE, true)).toContain('data-anvil-id="deploy-target"')
    expect(renderAnvilFence(CHOICE, false)).toContain('anvil-doc-streaming')
  })

  test('every control is inert -- this package draws, it does not run', () => {
    const html = renderAnvilFence(CHOICE, true)
    const buttons = html.match(/<button[^>]*>/g) ?? []
    expect(buttons.length).toBeGreaterThan(0)
    for (const b of buttons) expect(b).toContain('disabled')
  })

  test('secret renders masked, not as a plain text input', () => {
    expect(renderAnvilFence('@input id=i\n_ token | secret | Token', true)).toContain('type="password"')
  })

  test('every field type gets its own control', () => {
    const src =
      '@input id=i\n_ a | text | A\n_ b | number | B\n_ c | secret | C\n_ d | url | D\n_ e | date | E\n_ f | longtext | F\n_ g | bool | G'
    const html = renderAnvilFence(src, true)
    for (const t of ['text', 'number', 'password', 'url', 'date']) {
      expect(html).toContain(`type="${t}"`)
    }
    expect(html).toContain('<textarea')
    expect(html).toContain('anvil-switch')
  })

  test('every field control is named by its own label, and every id on the page is unique', () => {
    // The <label> sat beside its control with no for= and no wrapping, so a
    // screen reader reached each input with no name, and the bool switch was
    // aria-hidden, out of the accessibility tree altogether.
    const attrs = (s: string): Record<string, string> =>
      Object.fromEntries([...s.matchAll(/([\w-]+)="([^"]*)"/g)].map(m => [m[1] as string, m[2] as string]))
    const page = [
      '@input id=a\n_ email* | email | Work email\n_ nda | bool | NDA first\n_ notes | longtext | Notes',
      // Same field name, different block.
      '@input id=b\n_ email | email | Home email',
      // Pairs a lossy slug would merge: x + y-z against x-y + z, and a.b against a-b.
      '@input id=x\n_ y-z | text | One',
      '@input id=x-y\n_ z | text | Two',
      '@input id=a.b\n_ q | text | Three',
      '@input id=a-b\n_ q | text | Four',
      // A name used twice in one block draws once (§11), so it cannot collide.
      '@input id=d\n_ q | text | Five\n_ q | text | Six',
    ]
      .map(src => renderAnvilFence(src, true))
      .join('')

    const fields = page.split(/<div class="anvil-field(?: anvil-field-mono)?">/).slice(1)
    expect(fields.length).toBe(9)
    expect(page).not.toContain('Six')
    for (const f of fields) {
      const label = /<label class="anvil-field-label"([^>]*)>([^<]*)/.exec(f)
      const control = /<(?:input|textarea) ([^>]*)>|<span class="anvil-switch"([^>]*)>/.exec(f)
      const l = attrs(label?.[1] ?? '')
      const c = attrs(control?.[1] ?? control?.[2] ?? '')
      const bound = (l.for !== undefined && l.for === c.id) || (l.id !== undefined && c['aria-labelledby'] === l.id)
      expect({ label: label?.[2], bound }).toEqual({ label: label?.[2], bound: true })
      expect(c['aria-hidden']).toBeUndefined()
    }
    const ids = [...page.matchAll(/\sid="([^"]+)"/g)].map(m => m[1])
    expect(ids.length).toBeGreaterThanOrEqual(10)
    expect(ids.filter((id, i) => ids.indexOf(id) !== i)).toEqual([])
  })

  test('single-select never gets a submit button; multi always does', () => {
    expect(renderAnvilFence('@choice id=x\n? Q\n- a | A', true)).not.toContain('anvil-submit')
    expect(renderAnvilFence('@gallery id=g\n? Q\n- a | A', true)).not.toContain('anvil-submit')
    expect(renderAnvilFence('@choice id=x select=many\n? Q\n- a | A', true)).toContain('anvil-submit')
    expect(renderAnvilFence('@gallery id=g select=many\n? Q\n- a | A', true)).toContain('anvil-submit')
    // input and scale always submit: there is no click that could stand in.
    expect(renderAnvilFence('@input id=i\n_ a | text | A', true)).toContain('anvil-submit')
    expect(renderAnvilFence('@scale id=s\n% a | Lo | Hi', true)).toContain('anvil-submit')
  })

  test('a note keeps its warnings inside the tinted box', () => {
    const html = renderAnvilFence('@wormhole id=x\n? hi', true)
    const noteEnd = html.lastIndexOf('</div></div>')
    const warnAt = html.indexOf('anvil-warn')
    expect(warnAt).toBeGreaterThan(-1)
    expect(warnAt).toBeLessThan(noteEnd)
  })

  test('warnings render above the action, not orphaned below it', () => {
    const html = renderAnvilFence('@input id=i\n_ x | nonsense | X', true)
    expect(html.indexOf('anvil-warn')).toBeLessThan(html.indexOf('anvil-submit'))
  })

  test('icons are inline SVG, never a text glyph that could tofu', () => {
    const html = renderAnvilFence(CHOICE, true)
    expect(html).toContain('<svg class="anvil-svg"')
    expect(html).toContain('stroke="currentColor"')
  })

  test('no glyph the RENDERER supplies is a text character', () => {
    // The old version of this asserted the whole HTML was ASCII, which only
    // tested that the FIXTURE had no accents -- esc() passes non-ASCII straight
    // through, so it said nothing about the renderer. What matters is the
    // chrome: strip everything the source contributed, and check what is left.
    const src = '@card id=c type=story\n? T\n- [x] a\n- [~] b\n- [!] c\n- [ ] d\n+ chip'
    const chrome = renderAnvilFence(src, true)
      .replace(/<svg[\s\S]*?<\/svg>/g, '')
      .replace(/&middot;|&amp;|&lt;|&gt;|&quot;|&#39;/g, '')
    for (const fromSource of ['c', 'story', 'T', 'a', 'b', 'chip']) void fromSource
    const nonAscii = chrome.match(/[^\x20-\x7E\n]/g) ?? []
    // `·` is the one separator the renderer types, and it lives in a text node
    // inside a font stack we control. Anything else would be a state glyph that
    // had escaped the icon registry.
    expect([...new Set(nonAscii)]).toEqual(['·'])
  })

  test('a gallery icon follows its render mode', () => {
    const swatch = renderAnvilFence('@gallery id=g render=swatch\n? P\n- a | A', true)
    const type = renderAnvilFence('@gallery id=g render=type\n? P\n- a | A', true)
    expect(swatch).toContain('M12 22a1 1 0 0 1 0-20')
    expect(type).toContain('M12 4v16')
    expect(swatch).not.toContain('M12 4v16')
  })

  test('note tone picks its own icon and an unknown icon= falls back', () => {
    expect(renderAnvilFence('@note tone=danger\n> boom', true)).toContain('M15.312 2a2 2')
    const bogus = renderAnvilFence('@note tone=warn icon=nonsense\n> hm', true)
    expect(bogus).toContain('<svg')
    expect(bogus).toContain('m21.73 18-8-14')
  })

  test('icon= overrides the kind default', () => {
    expect(renderAnvilFence('@choice id=x icon=palette\n? P\n- a | A', true)).toContain('M12 22a1 1 0 0 1 0-20')
  })
})

describe('@card', () => {
  test('the bar is counted from the rows, and no attribute can move it', () => {
    const lying = renderAnvilFence('@card id=c progress=100 done=9 total=9\n- [x] a\n- [ ] b\n- [ ] c', true)
    expect(lying).toContain('aria-valuetext="1 of 3 done"')
    expect(lying).toContain('1/3 · 33%')
    expect(lying).not.toContain('9/9')
  })

  test('an epic sums the n/m its children carry', () => {
    const html = renderAnvilFence('@card id=e type=epic\n- [~] A | a | 3/7\n- [x] B | b | 6/6\n- [ ] C | c | 0/9', true)
    expect(html).toContain('9/22')
    expect(html).toContain('anvil-bar-mini')
  })

  test('status is derived when it is not authored', () => {
    expect(renderAnvilFence('@card id=c\n- [ ] a', true)).toContain('data-state="todo"')
    expect(renderAnvilFence('@card id=c\n- [x] a\n- [ ] b', true)).toContain('data-state="flight"')
    expect(renderAnvilFence('@card id=c\n- [x] a', true)).toContain('data-state="done"')
  })

  test('the footer says snapshot, and the renderer never invents a clock', () => {
    expect(renderAnvilFence(CARD, true)).toContain('snapshot · as of 14:02')
    // No `as=`: the time is simply absent. A renderer that stamped Date.now()
    // here would be claiming the data is fresh, which it cannot know.
    const undated = renderAnvilFence('@card id=c\n- [x] a', true)
    expect(undated).toContain('>snapshot<')
    expect(undated).not.toContain('as of')
  })

  test('subtask detail is in the DOM and reachable without a mouse', () => {
    const html = renderAnvilFence(CARD, true)
    const id = html.match(/class="anvil-task-detail" id="([^"]+)"/)?.[1]
    expect(id).toBeTruthy()
    // Focusable row + an explicit description: hover is an enhancement here,
    // never the only way in. Drag-only ranking is banned in §9 for the same reason.
    expect(html).toContain(`aria-describedby="${id}"`)
    expect(html).toContain('tabindex="0"')
    expect(html).toContain('Needs the SQS policy from infra.')
  })

  test('a card is a record until ask= makes it a question, and only todo rows are pickable', () => {
    const plain = renderAnvilFence(CARD, true)
    expect(plain).not.toContain('anvil-task-pick')

    const asking = renderAnvilFence(`${CARD.replace('@card id=ANV-114', '@card id=ANV-114 ask="What next?"')}`, true)
    expect(asking).toContain('What next?')
    // One todo row in the fixture, so exactly one pickable row -- the done,
    // in-flight and blocked rows are not offers.
    expect(asking.match(/anvil-task-pick"/g) ?? []).toHaveLength(1)
  })

  test('a card only gets a submit when it asks for a set', () => {
    expect(renderAnvilFence(CARD, true)).not.toContain('anvil-submit')
    expect(renderAnvilFence('@card id=c ask="Which?"\n- [ ] a', true)).not.toContain('anvil-submit')
    expect(renderAnvilFence('@card id=c ask="Which?" select=many\n- [ ] a', true)).toContain('anvil-submit')
  })
})

describe('@board', () => {
  test('lanes are derived from the rows, so they cannot disagree with them', () => {
    const html = renderAnvilFence(BOARD, true)
    expect(html).toContain('data-state="todo"')
    expect(html).toContain('data-state="flight"')
    expect(html).toContain('data-state="done"')
    // Nothing is blocked in the fixture, so there is no blocked lane at all.
    expect(html).not.toContain('<section class="anvil-lane" data-state="blocked"')
    // The header counts what is DONE across the board: one of five.
    expect(html).toContain('1/5 · 20% done')
    expect(html).toContain('<span class="anvil-lane-count">3</span>')
  })

  test('a lane bar is announced as a share of the board, not as progress', () => {
    const html = renderAnvilFence(BOARD, true)
    // Three todo cards are not "3 of 5 done". Colour alone must not carry it.
    expect(html).toContain('aria-valuetext="3 of 5 cards todo"')
    expect(html).not.toContain('3 of 5 done')
  })

  test('a board claims no single state of its own -- that is what lanes are for', () => {
    const html = renderAnvilFence(BOARD, true)
    expect(html.slice(0, html.indexOf('</header>'))).not.toContain('anvil-status')
  })

  test('truncation is never silent', () => {
    // max=2 with three todos: the board says so rather than looking complete.
    expect(renderAnvilFence(BOARD, true)).toContain('+1 more')
  })

  test('a board is a record and never submits', () => {
    expect(renderAnvilFence(BOARD, true)).not.toContain('anvil-submit')
  })
})

describe('@message', () => {
  test('a message is a DRAFT until something asserts otherwise', () => {
    // The safety property of the whole block. A draft that renders like a sent
    // message is how a human concludes an email went out when it never did.
    const draft = renderAnvilFence(MESSAGE, true)
    expect(draft).toContain('data-state="draft"')
    expect(draft).toContain('data-locked="no"')
    expect(draft).toContain('draft &middot; not sent')

    const sent = renderAnvilFence('@message channel=whatsapp to="+66900" sent=14:07\n> done', true)
    expect(sent).toContain('data-state="sent"')
    expect(sent).toContain('sent · at 14:07')
    expect(sent).not.toContain('not sent')
  })

  test('every spelling of no is not sent', () => {
    // `sent=No` -- the casing a model is most likely to produce -- rendered as
    // SENT when this was two exact-string comparisons.
    for (const v of ['false', 'No', 'NO', 'FALSE', '0', 'off', 'n', 'Never']) {
      const html = renderAnvilFence(`@message to=x sent=${v}\n> hi`, true)
      expect(html).toContain('data-state="draft"')
      expect(html).toContain('not sent')
    }
  })

  test('the click is approval, not delivery', () => {
    // A block that flipped straight to `sent` on the stamp would be claiming a
    // delivery nobody witnessed -- the §4.15.1 lie, three seconds further on.
    const approved = renderAnvilFence('@message to=a@x state=approved at=14:04 ask="Send?"\n> hi', true)
    expect(approved).toContain('data-state="approved"')
    expect(approved).toContain('approved &middot; sending')
    expect(approved).not.toContain('>sent<')
    // Locked: the question stays, the button does not.
    expect(approved).toContain('data-locked="yes"')
    expect(approved).toContain('Send?')
    expect(approved).not.toContain('anvil-submit')
  })

  test('every state past draft renders differently and locks', () => {
    for (const [state, pill] of [
      ['approved', 'approved &middot; sending'],
      ['sent', '>sent<'],
      ['failed', '>not sent<'],
      ['declined', '>declined<'],
    ] as const) {
      const html = renderAnvilFence(`@message to=a@x state=${state} ask="Send?"\n> hi`, true)
      expect(html, state).toContain(`data-state="${state}"`)
      expect(html, state).toContain(pill)
      expect(html, state).toContain('data-locked="yes"')
      expect(html, state).not.toContain('anvil-submit')
    }
  })

  test('the gate becomes a receipt rather than vanishing', () => {
    // §9.2: a stamped block keeps the height it had while open, and the gate is
    // the tallest thing on a message.
    const draft = renderAnvilFence('@message to=a@x ask="Send it?"\n> hi', true)
    const sent = renderAnvilFence('@message to=a@x ask="Send it?" state=sent at=14:07 by=Ana\n> hi', true)
    for (const html of [draft, sent]) expect(html).toContain('anvil-msg-gate')
    expect(sent).toContain('anvil-msg-receipt')
    // The question it was asked is part of the record (§4.1, same rule).
    expect(sent).toContain('Send it?')
    expect(sent).toContain('by Ana · at 14:07')
  })

  test('a failure says why, and error= alone is enough to mean failed', () => {
    const html = renderAnvilFence('@message to=a@x ask="Send?" error="550 mailbox unavailable"\n> hi', true)
    expect(html).toContain('data-state="failed"')
    expect(html).toContain('550 mailbox unavailable')
  })

  test('state= wins over the sent= sugar', () => {
    const html = renderAnvilFence('@message to=a@x sent=14:07 state=failed\n> hi', true)
    expect(html).toContain('data-state="failed"')
  })

  test('addresses are text, never links', () => {
    const html = renderAnvilFence(MESSAGE, true)
    expect(html).toContain('j@duplo.org')
    // A mailto in a draft is one mis-click from a composer full of agent text.
    expect(html).not.toContain('mailto:')
    expect(html).not.toContain('<a ')
  })

  test('cc splits on commas and semicolons alike', () => {
    const html = renderAnvilFence('@message to="a@x" cc="b@x, c@x; d@x"\n> hi', true)
    for (const who of ['b@x', 'c@x', 'd@x']) expect(html).toContain(`>${who}<`)
  })

  test('one + line is one attachment, not one chip per cell', () => {
    const html = renderAnvilFence(MESSAGE, true)
    expect(html.match(/<li>/g) ?? []).toHaveLength(1)
    expect(html).toContain('patch.diff')
    expect(html).toContain('4 KB')
  })

  test('the button says what the click does', () => {
    expect(renderAnvilFence(MESSAGE, true)).toContain('>Send<')
    expect(renderAnvilFence('@message to=x submit="Fire away"\n? S\n> b', true)).not.toContain('anvil-submit')
  })

  test('subject= fills the title, and ? wins when both are given', () => {
    expect(renderAnvilFence('@message to=x subject="Hello World"\n> hi', true)).toContain('Hello World')
    const both = renderAnvilFence('@message to=x subject="From attr"\n? From the line\n> hi', true)
    expect(both).toContain('From the line')
    expect(both).not.toContain('From attr')
  })

  test('an unknown channel is a plain memo plus a warning, never borrowed chrome', () => {
    const html = renderAnvilFence('@message channel=carrierpigeon to=x\n> hi', true)
    expect(html).toContain('anvil-msg-envelope')
    expect(html).toContain('unknown channel')
    expect(html).not.toContain('anvil-msg-bubble')
  })

  test('a bubble channel shows the recipient, since it has no envelope table', () => {
    const html = renderAnvilFence('@message channel=imessage to="+66900"\n> hi', true)
    expect(html).toContain('anvil-msg-bubble')
    expect(html).toContain('+66900')
    expect(html).not.toContain('anvil-envelope')
  })

  test('blank lines in the body are paragraph breaks', () => {
    const html = renderAnvilFence('@message to=x\n> one\n>\n> two', true)
    expect(html.match(/<p>/g) ?? []).toHaveLength(2)
  })
})

describe('layout', () => {
  test('a grid emits its track variables', () => {
    const html = renderAnvilFence(GRID, true)
    expect(html).toContain('--anvil-cols:3')
    expect(html).toContain('--anvil-min:16rem')
    expect(html).toContain('--anvil-lgap:0.35rem')
  })

  test('no breakpoint governs the collapse', async () => {
    // This used to assert the HTML string contained no `@media`, which it never
    // could. The claim is about the STYLESHEET, so read the stylesheet: the
    // auto-fit rule must not live inside a media query.
    const css = await Bun.file(new URL('../anvil.css', import.meta.url)).text()
    const blocks = css.split(/@media[^{]*\{/).slice(1)
    for (const b of blocks) expect(b.slice(0, b.indexOf('\n}\n'))).not.toContain('.anvil-auto')
    expect(css).toContain('repeat(\n    auto-fit,')
  })

  test('cols is clamped and gap is a keyword, never a raw length', () => {
    const html = renderAnvilFence('@grid cols=99 gap=8rem\n@note\n> x', true)
    expect(html).toContain('--anvil-cols:6')
    expect(html).toContain('--anvil-lgap:0.6rem')
  })

  test('an inherited property is not a gap keyword', () => {
    // `gap=constructor` substituted a function's source text into the custom
    // property, which invalidated the track formula and collapsed the grid.
    for (const bad of ['constructor', '__proto__', 'toString', 'hasOwnProperty']) {
      const html = renderAnvilFence(`@grid gap=${bad}\n@note\n> x`, true)
      expect(html).toContain('--anvil-lgap:0.6rem')
      expect(html).not.toContain('native code')
    }
  })

  test('min= is dropped whole unless it is a plain length', () => {
    for (const bad of ['100vw', '9999999px', 'calc(100%-1px)', '16rem;background:red', 'auto']) {
      const html = renderAnvilFence(`@grid min=${bad}\n@note\n> x`, true)
      expect(html).not.toContain('--anvil-min')
    }
    expect(renderAnvilFence('@grid min=18rem\n@note\n> x', true)).toContain('--anvil-min:18rem')
  })

  test('min= is allowlisted rather than escaped into the style attribute', () => {
    const html = renderAnvilFence('@grid min=16rem;background:url(javascript:alert(1))\n@note\n> x', true)
    expect(html).not.toContain('background')
    expect(html).not.toContain('--anvil-min:16rem;background')
  })

  test('layout carries no identity and no affordance', () => {
    const html = renderAnvilFence(GRID, true)
    const layout = html.slice(html.indexOf('<div class="anvil-layout'), html.indexOf('<section'))
    expect(layout).not.toContain('data-anvil-id')
    expect(layout).not.toContain('<button')
  })

  test('a grid cell is as tall as its own block, never stretched to its neighbour', async () => {
    // Grid items stretch to the row by default, so a spark beside a three-row
    // card grew a frame twice its content's height, with an empty band under
    // its footer (the site's chart-beside-a-card and chart-decorative).
    const css = await stylesheet()
    expect(declarations(css, '.anvil-layout > .anvil-auto')['align-items']).toBe('start')
    // The rule has to reach the @grid's track container, which is a direct
    // child of the layout...
    const html = renderAnvilFence(GRID, true)
    const layout = html.slice(html.indexOf('<div class="anvil-layout'))
    expect(layout).toMatch(/^<div class="anvil-layout[^>]*>\s*(<div class="anvil-layout-title">[^<]*<\/div>)?\s*<div class="anvil-auto"/)
    // ...and not the stat tiles, which share the track formula and should
    // stay one height across a row.
    expect(renderAnvilFence('@chart id=s render=stat\n- a | 1\n- b | 2 | was=1', true)).toContain('<ul class="anvil-stats anvil-auto"')
  })

  test('children render inside the container, in order', () => {
    const html = renderAnvilFence(GRID, true)
    expect(html.indexOf('anvil-layout')).toBeLessThan(html.indexOf('data-anvil-id="a"'))
    expect(html.indexOf('data-anvil-id="a"')).toBeLessThan(html.indexOf('nested'))
  })
})

describe('injection', () => {
  test('a non-hex swatch is dropped, not escaped into the style attr', () => {
    const html = renderAnvilFence('@gallery id=g render=swatch\n- a | swatch=#fff;}</style><x>', true)
    expect(html).not.toContain('</style>')
    expect(html).not.toContain('<x>')
  })

  test('a non-http img url never reaches src', () => {
    const html = renderAnvilFence('@gallery id=g\n- a | img=javascript:alert(1)', true)
    expect(html).not.toContain('javascript:')
    expect(html).toContain('anvil-img-missing')
  })

  test('a font family with quotes is refused rather than injected', () => {
    expect(renderAnvilFence("@gallery id=g render=type\n- a | font=x',y:url(z)", true)).not.toContain('url(z)')
  })

  test('prompt text is escaped', () => {
    const html = renderAnvilFence('@choice id=x\n? <img src=x onerror=alert(1)>\n- a | A', true)
    expect(html).not.toContain('<img src=x')
    expect(html).toContain('&lt;img')
  })

  test('labels, hints and placeholders are escaped', () => {
    const html = renderAnvilFence('@input id=i\n_ a | text | <b>L</b> | <i>P</i>', true)
    expect(html).not.toContain('<b>')
    expect(html).not.toContain('<i>P')
  })
})

describe('regressions', () => {
  test('a knob never leaves its track, whatever steps= says', () => {
    // steps=1: the parser defaulted to 5 and clamped the value to 4; the
    // renderer clamped to 2 and put the knob at left:300%.
    for (const steps of ['1', '0', '-3', '99', 'nonsense']) {
      const html = renderAnvilFence(`@scale id=s steps=${steps}\n% a | Lo | Hi | 4`, true)
      for (const m of html.matchAll(/left:([\d.]+)%/g)) {
        expect(Number(m[1])).toBeGreaterThanOrEqual(0)
        expect(Number(m[1])).toBeLessThanOrEqual(100)
      }
    }
  })

  test('the knob is placed on the steps the parser resolved, by no rule of its own', () => {
    // The parser owns steps= (§11): resolved once, written back. The renderer
    // clamped it again with its own copy of the rule, and two copies of a rule
    // drift; that is how steps=1 once put the knob at left:300%. Handed steps
    // resolved to 20, it draws 20 notches: notch 15 sits at 73.7%, not at the
    // end of an 11-notch track.
    const b = parseAnvil('@scale id=s steps=5\n% a | Lo | Hi | 3').blocks[0] as AnvilBlock
    b.attrs.steps = '20'
    ;(b.dials[0] as AnvilDial).value = 15
    expect(renderScale(b)).toContain('left:73.7%')
  })

  test('an authored status loses to the rows and says so', () => {
    const html = renderAnvilFence('@card id=c status=done\n- [ ] a\n- [ ] b', true)
    expect(html).toContain('data-state="todo"')
    expect(html).toContain('contradicts 0/2')
    // blocked is never a contradiction: the rows cannot know it.
    const blocked = renderAnvilFence('@card id=c status=blocked\n- [ ] a', true)
    expect(blocked).toContain('data-state="blocked"')
    expect(blocked).not.toContain('contradicts')
  })

  test('card prose is drawn, not parsed and dropped', () => {
    const html = renderAnvilFence('@card id=c\n> Blocked on legal review.\n- [ ] a', true)
    expect(html).toContain('Blocked on legal review.')
  })

  test('href makes the ref a link, and only when it is a real one', () => {
    expect(renderAnvilFence('@card id=ANV-1 href=https://x.test/1\n- [ ] a', true)).toContain(
      '<a class="anvil-ref anvil-ref-link" href="https://x.test/1"',
    )
    for (const bad of ['javascript:alert(1)', 'data:text/html,x', '/relative']) {
      const html = renderAnvilFence(`@card id=ANV-1 href=${bad}\n- [ ] a`, true)
      expect(html).not.toContain('<a ')
    }
  })

  test('a + row outside a block that draws it is a warning, not a silent drop', () => {
    expect(renderAnvilFence('@choice id=c\n+ chip\n- a | A', true)).toContain('only drawn on')
  })

  test('a board lane keeps each card\'s meta', () => {
    // The lane drew ref and label and dropped the meta: a blocked lane lost the
    // reason every card in it was blocked.
    const html = renderAnvilFence('@board id=b\n- [!] x | @x | not a lead\n- [~] e | Epic | Kit · 3/7', true)
    expect(html).toContain('not a lead')
    expect(html).toContain('Kit')
    expect(html).toContain('3/7')
  })

  test('a rolled-up row keeps the text beside its count', () => {
    // `Kit · 3/7` is an assignee AND a rollup (§4.12.1). The bar and the 3/7
    // were drawn and Kit was parsed and then dropped.
    const html = renderAnvilFence('@card id=e type=epic\n- [~] ANV-114 | Retry ladder | Kit · 3/7', true)
    expect(html).toContain('3/7')
    expect(html).toContain('Kit')
  })

  test('both dark palettes define the same tokens', async () => {
    // The OS-dark block forgot --anvil-ok, so prefers-color-scheme users got the
    // light-mode green on a near-black background (~3.8:1) while .dark users got
    // the right one. Two copies of a palette drift; this pins them together.
    const css = await Bun.file(new URL('../anvil.css', import.meta.url)).text()
    const tokens = (block: string): string[] => [...block.matchAll(/(--anvil-[\w-]+):/g)].map(m => m[1] as string).sort()
    const media = /@media \(prefers-color-scheme: dark\) \{\s*\.anvil-doc \{([^}]*)\}/.exec(css)?.[1] ?? ''
    const forced = /\.dark \.anvil-doc \{([^}]*)\}/.exec(css)?.[1] ?? ''
    expect(forced).not.toBe('')
    expect(tokens(media)).toEqual(tokens(forced))
  })
})

describe('chart', () => {
  test('every value it draws is printed as text beside the shape', () => {
    const html = renderAnvilFence(CHART, true)
    for (const v of ['3.2k', '4.8k', '4.1k']) expect(html).toContain(v)
    // The bar carries no information a screen reader can reach, so it says so
    // rather than announcing a second, worse version of the number (§4.16.1).
    expect(html).toContain('class="anvil-chart-track" aria-hidden="true"')
  })

  test('the printed value is what the agent typed, not a canonical form', () => {
    const html = renderAnvilFence('@chart id=c\n- a | 4.8k', true)
    expect(html).toContain('4.8k')
    expect(html).not.toContain('4800')
  })

  test('a unit is a word or a symbol, and a magnitude letter is neither', () => {
    // `3.2 k` reads as three point two of something.
    expect(renderAnvilFence('@chart id=c unit=k\n- a | 3.2', true)).toContain('3.2k')
    expect(renderAnvilFence('@chart id=c unit=ms\n- a | 31', true)).toContain('31 ms')
    expect(renderAnvilFence('@chart id=c unit=%\n- a | 12', true)).toContain('12%')
  })

  test('the floor is zero, so the bar length is the magnitude', () => {
    const html = renderAnvilFence('@chart id=c\n- a | 96\n- b | 98', true)
    // Floored at 96, the first bar would be zero-width and 98 would read as
    // twice 96. It is 98% of the second instead.
    expect(html).toMatch(/left:0\.00%;width:97\.9\d%/)
    expect(html).toMatch(/left:0\.00%;width:100\.00%/)
  })

  test('a negative bar grows the other way from the same baseline', () => {
    const html = renderAnvilFence('@chart id=c\n- a | -4\n- b | 8', true)
    expect(html).toContain('anvil-chart-neg')
    // Zero sits a third of the way across, and the negative bar runs from 0 to it.
    expect(html).toMatch(/left:0\.00%;width:33\.3\d%/)
  })

  test('max= below the data is refused in the picture as well as in the warning', () => {
    const html = renderAnvilFence('@chart id=c max=50\n- a | 90', true)
    expect(html).toContain('below the largest value (90)')
    // Not clipped: the longest bar is still full width.
    expect(html).toMatch(/width:100\.00%/)
  })

  test('a truncated axis is announced in words and in the drawing', () => {
    const html = renderAnvilFence('@chart id=c unit=% min=99 max=100\n- a | 99.21\n- b | 99.99', true)
    // In words, for anyone reading it aloud...
    expect(html).toContain('scale from 99%, not zero')
    // ...and in ink, for anyone skimming the shape.
    expect(html).toContain('anvil-chart-truncated')
  })

  test('a chart floored at zero says nothing about its scale, because there is nothing to say', () => {
    const html = renderAnvilFence('@chart id=c\n- a | 4\n- b | 9', true)
    expect(html).not.toContain('anvil-chart-truncated')
    expect(html).not.toContain('anvil-chart-scale')
  })

  test('a long series keeps its recent end and says how much it dropped', () => {
    const rows = Array.from({ length: 460 }, (_, i) => `- ${i}`).join('\n')
    const html = renderAnvilFence(`@chart id=c render=line\n${rows}`, true)
    expect(html).toContain('+60 earlier')
    // Scaled to what is drawn, so the peak of the visible line reaches the top.
    expect(html).toContain('100.00,0.00')
  })

  test('a bar chart past the cap counts what it did not draw', () => {
    const rows = Array.from({ length: 30 }, (_, i) => `- r${i} | ${i + 1}`).join('\n')
    expect(renderAnvilFence(`@chart id=c\n${rows}`, true)).toContain('+6 more')
  })

  test('a line carries its whole series in text for anyone not looking', () => {
    const html = renderAnvilFence('@chart id=c render=spark values=1,2,3 unit=ms', true)
    expect(html).toContain('class="anvil-sr"')
    expect(html).toContain('<li>Point 2: 2 ms</li>')
  })

  test('an empty chart is an empty chart, not a frame with a shape in it', () => {
    expect(renderAnvilFence('@chart id=c', true)).toContain('No data.')
  })

  test('the last point is a round dot that stays inside the frame at any width', async () => {
    // It was a <circle r=2.5> in the line's own viewBox, which is stretched with
    // preserveAspectRatio="none" so the line fills any width. That stretch is not
    // uniform: at 1000px by 3.5rem the dot drew 50px wide and 2.8px tall, and
    // half of it hung past the right edge of the frame.
    const css = await stylesheet()
    const spark = declarations(css, '.anvil-spark')
    const dot = declarations(css, '.anvil-spark-last')
    const size = Number.parseFloat(spark['--anvil-spark-dot'] ?? '')
    const inset = Number.parseFloat(spark.padding ?? '')

    const rows = [3, 5, 4, 8, 6, 9].map((v, i) => `- d${i} | ${v}`).join('\n')
    for (const mode of ['line', 'spark']) {
      const html = renderAnvilFence(`@chart id=c render=${mode}\n${rows}`, true)
      const svg = /<svg class="anvil-spark-svg"[\s\S]*?<\/svg>/.exec(html)?.[0] ?? ''
      expect(svg).not.toContain('<circle')
      expect(dot.width).toBe('var(--anvil-spark-dot)')
      expect(dot.height).toBe('var(--anvil-spark-dot)')
      expect(size).toBeGreaterThan(0)
      const at = /<i class="anvil-spark-last" style="left:([\d.]+)%;top:([\d.]+)%"><\/i>/.exec(html)
      expect(at).not.toBeNull()
      const [left, top] = [Number(at?.[1]), Number(at?.[2])]
      // The highest value is also the last, so the dot sits in the top-right corner.
      expect([left, top]).toEqual([100, 0])
      for (const [w, h] of [
        [320, 26],
        [1240, 56],
        [4000, 56],
      ] as const) {
        const x = inset + ((w - 2 * inset) * left) / 100 - size / 2
        const y = inset + ((h - 2 * inset) * top) / 100 - size / 2
        expect(x).toBeGreaterThanOrEqual(0)
        expect(y).toBeGreaterThanOrEqual(0)
        expect(x + size).toBeLessThanOrEqual(w)
        expect(y + size).toBeLessThanOrEqual(h)
      }
    }
  })
})

describe('live rows', () => {
  test('a block with query= draws its written rows and names the function they will come from', () => {
    const html = renderAnvilFence('@choice id=s query="calendar.free date=2026-11-14"\n? When?\n- am | Morning\n- pm | Afternoon', true)
    expect(html).toContain('data-live="calendar.free"')
    expect(html).toContain('<code>calendar.free</code>')
    expect(html).toContain('Morning')
    expect(html).toContain('Afternoon')
  })

  test('a query that names no function draws no live line, and the warning says why', () => {
    const html = renderAnvilFence('@choice id=s query="Calendar Free"\n? When?\n- am | Morning', true)
    expect(html).not.toContain('data-live=')
    expect(html).toContain('is not a function name')
  })

  test('query= on a block whose rows are not picked is not drawn as live', () => {
    expect(renderAnvilFence('@note id=n query="x.y"\nhello', true)).not.toContain('data-live=')
  })
})

describe('flow', () => {
  test('nodes carry the four card states, and the arrows connect them', () => {
    const html = renderAnvilFence(FLOW, true)
    expect(html).toContain('data-state="done"')
    expect(html).toContain('data-state="flight"')
    expect(html).toContain('data-state="blocked"')
    expect(html).toContain('Dead letter')
    expect(html).toContain('anvil-flow-edge')
  })

  test('the back edge is drawn as a return rather than dropped', () => {
    expect(renderAnvilFence(FLOW, true)).toContain('anvil-flow-back')
  })

  test('the arrow marker id is unique per block', () => {
    const html = renderAnvilFence('@flow id=one\n- a -> b\n\n@flow id=two\n- c -> d', true)
    expect(html).toContain('id="anvil-arrow-one"')
    expect(html).toContain('id="anvil-arrow-two"')
  })

  test('a marker id built from agent text is slugged, never injected', () => {
    const html = renderAnvilFence('@flow id="a\\"><script>x</script>"\n- a -> b', true)
    expect(html).not.toContain('<script>')
  })

  test('the gutter grows to fit the widest edge label', () => {
    // A fixed gutter drew a long label across the boxes it described.
    const tight = renderAnvilFence('@flow id=f\n- a -> b | x', true)
    const wide = renderAnvilFence('@flow id=f\n- a -> b | a much longer label', true)
    // Anchored on the flow's own svg: the block icon is a 24x24 viewBox and
    // comes first in the string, so a loose match reads the icon every time.
    const width = (h: string): number =>
      Number(/anvil-flow-svg" viewBox="[-\d.]+ [-\d.]+ ([\d.]+)/.exec(h)?.[1] ?? 0)
    expect(width(wide)).toBeGreaterThan(width(tight))
  })

  test('a long label is cut in the box and kept in full in a title', () => {
    const html = renderAnvilFence('@flow id=f\n- a | An extremely long node label that will not fit\n- a -> b', true)
    expect(html).toContain('…')
    expect(html).toContain('<title>An extremely long node label that will not fit</title>')
  })

  test('a label cut at an emoji keeps it whole or drops it, never half of it', () => {
    // The cut was a UTF-16 index, so an emoji straddling it left a lone
    // surrogate in the svg text: a replacement box where the label ended.
    const node = `${'a'.repeat(24)}😀 tail`
    const edge = `${'b'.repeat(18)}😀 tail`
    const html = renderAnvilFence(`@flow id=f\n- n | ${node} | ${node}\n- n -> m | ${edge}`, true)
    expect(html).toContain(`${'a'.repeat(24)}…`)
    expect(html).toContain(`${'b'.repeat(18)}…`)
    expect(html.isWellFormed()).toBe(true)
  })

  test('the diagram is also a list, because an svg has no reading order', () => {
    const html = renderAnvilFence(FLOW, true)
    expect(html).toContain('Step 1: Charge')
    expect(html).toContain('charge leads to retry1, fails')
  })

  test('an empty flow is an empty flow', () => {
    expect(renderAnvilFence('@flow id=f', true)).toContain('No steps.')
  })

  test('a downward back edge keeps its label off the nodes, however wide it is', () => {
    // The lane sat a fixed 26 units left of the body with its label centred on
    // it, so any label wider than 52 reached back into the boxes: "fix and
    // rebuild" lay across Test.
    for (const label of ['x', 'retry', 'fix and rebuild', 'a twenty char label!']) {
      const html = renderAnvilFence(
        `@flow id=d dir=down\n- build | Build\n- test | Test\n- canary | Canary\n- build -> test -> canary\n- canary -> build | ${label}`,
        true,
      )
      expect(collisions(html)).toEqual([])
    }
  })

  test('labels on edges out of one node never cover each other or a node', () => {
    // The site's flow-decision example: "yes" sat under "changes requested".
    // In a downward flow every edge out of a node turned at the same height and
    // each label was centred where its edge turned, half the target spacing
    // apart -- 42 units here, for labels up to 152 wide.
    const review = `@flow id=review dir=down
- [x] open   | PR opened  | shape=round
- [~] review | Approved?  | shape=diamond
- [ ] merge  | Merge      | squash
- [ ] fix    | Push fixes
- open -> review
- review -> merge | yes
- review -> fix   | changes requested
- fix -> review   | re-request`
    expect(collisions(renderAnvilFence(review, true))).toEqual([])

    for (const dir of ['down', 'right']) {
      const fan = `@flow id=fan dir=${dir}
- a -> b | the first way out
- a -> c | a second way
- a -> d | third
- b -> e | on
- c -> e | onward, eventually
- d -> e
- e -> a | round again`
      expect(collisions(renderAnvilFence(fan, true))).toEqual([])
    }
  })

  test('a return never runs under a node that shares a rank with either of its ends', () => {
    // The site's flow-decision example: `fix -> review` left Push fixes on its
    // lane side and ran along the rank, under the Merge box beside it. A
    // rightward flow dropped the same return through the box stacked below.
    const decision = `@flow id=review dir=down
- [x] open   | PR opened  | shape=round
- [~] review | Approved?  | shape=diamond
- [ ] merge  | Merge      | squash
- [ ] fix    | Push fixes
- open -> review
- review -> merge | yes
- review -> fix   | changes requested
- fix -> review   | re-request`
    // The other end: `u -> t` came back into Target step through Side branch.
    const target = `@flow id=t dir=down
- s | Start
- x | Side branch
- t | Target step
- u | Undo
- s -> x
- s -> t
- t -> u
- u -> t | again`
    for (const source of [decision, target]) {
      for (const flow of [source, source.replace('dir=down', 'dir=right')]) {
        const html = renderAnvilFence(flow, true)
        expect(wiresThroughNodes(html)).toEqual([])
        expect(flowFaults(html)).toEqual([])
      }
    }
  })

  test('an edge that skips a rank goes round it, and its label stays off every node', () => {
    // `a -> c` turned halfway between its ports, which is the middle of the
    // rank it skips: the line ran through Beta step and the label lay under it.
    for (const dir of ['down', 'right']) {
      const html = renderAnvilFence(
        `@flow id=s dir=${dir}\n- a | Alpha step\n- b | Beta step\n- c | Gamma\n- a -> b\n- b -> c\n- a -> c | skips beta`,
        true,
      )
      expect(wiresThroughNodes(html)).toEqual([])
      expect(flowFaults(html)).toEqual([])
    }
  })

  test('every return runs in a lane of its own, and their labels never meet', () => {
    // One lane for every return: `c -> b` and `d -> a` drew on one line, and
    // both labels sat at the same midpoint, halfway between b and c.
    for (const dir of ['down', 'right']) {
      const html = renderAnvilFence(`@flow id=l dir=${dir}\n- a -> b -> c -> d\n- c -> b | back one\n- d -> a | back three`, true)
      expect(sharedLanes(html)).toEqual([])
      expect(flowFaults(html)).toEqual([])
    }
  })

  test('every flow the project ships draws without a fault, both ways round', () => {
    expect(SHIPPED_FLOWS.length).toBeGreaterThan(10)
    const faults = SHIPPED_FLOWS.flatMap(({ name, source }) =>
      [source, turned(source)].flatMap((flow, i) =>
        flowFaults(renderAnvilFence(flow, true)).map(f => `${name}${i ? ', turned' : ''}: ${f}`),
      ),
    )
    expect(faults).toEqual([])
  })

  test('random downward flows draw without a fault', () => {
    // The shipped flows are a dozen hand-made graphs. Random ones are where an
    // edge that skips a rank was caught turning inside its own rank, through
    // the tip of a wide diamond, after the hand-made cases had all passed.
    // Rightward flows join this test once edges between neighbouring ranks
    // stop doing the same thing
    // (bug-flow-right-edge-turns-inside-its-rank-when-a-node-is-narrower).
    let seed = 7
    const rnd = (): number => {
      seed = (seed * 1103515245 + 12345) & 0x7fffffff
      return seed / 0x7fffffff
    }
    const pick = (n: number): number => Math.floor(rnd() * n)
    const faults: string[] = []
    for (let k = 0; k < 300; k++) {
      const n = 3 + pick(6)
      const rows = Array.from({ length: n }, (_, i) => i)
        .filter(() => rnd() < 0.5)
        .map(i => `- n${i} | Node ${'x'.repeat(pick(12))}${rnd() < 0.3 ? ' | a note' : ''}${rnd() < 0.2 ? ' | shape=diamond' : ''}`)
      for (let j = n + pick(n); j > 0; j--) {
        const [a, b] = [pick(n), pick(n)]
        if (a !== b) rows.push(`- n${a} -> n${b}${rnd() < 0.5 ? ` | e${j}${'-'.repeat(pick(14))}` : ''}`)
      }
      const flow = `@flow id=r dir=down\n${rows.join('\n')}`
      faults.push(...flowFaults(renderAnvilFence(flow, true)).map(f => `${f} in\n${flow}`))
    }
    expect(faults).toEqual([])
  })
})

describe('host faces', () => {
  const LEAD = `@card id=demo.bakery type=lead as=09:00
? @demo.bakery
: Demo Bakery · Stockholm
+ score 82 | Local food
> Posts daily, answers comments, sells online.`

  const lead: CardFace = (b, { esc }) =>
    `<div class="lead">${b.meta
      .flat()
      .map(c => `<b>${esc(c)}</b>`)
      .join('')}<p>${esc(b.prose)}</p></div>`

  test('a registered type draws its face inside the language frame', () => {
    const html = renderAnvilFence(LEAD, true, { faces: { lead } })
    expect(html).toContain('data-face="lead"')
    expect(html).toContain('<div class="lead">')
    // The frame is still the language's: title, subtext, snapshot footer.
    expect(html).toContain('@demo.bakery')
    expect(html).toContain('Demo Bakery · Stockholm')
    expect(html).toContain('snapshot · as of 09:00')
  })

  test('a host with no face for the type draws the stock card with the same facts', () => {
    for (const host of [undefined, {}, { faces: { contact: lead } }]) {
      const html = renderAnvilFence(LEAD, true, host)
      expect(html).not.toContain('data-face')
      expect(html).toContain('score 82')
      expect(html).toContain('Posts daily')
    }
  })

  test('keys match case-insensitively, and an inherited key is not a face', () => {
    expect(renderAnvilFence(LEAD.replace('type=lead', 'type=LEAD'), true, { faces: { Lead: lead } })).toContain(
      'data-face="lead"',
    )
    for (const t of ['__proto__', 'constructor', 'toString']) {
      const html = renderAnvilFence(LEAD.replace('type=lead', `type=${t}`), true, { faces: { lead } })
      expect(html).not.toContain('data-face')
    }
  })

  test('a face that drops a fact is named on the frame', () => {
    const lossy: CardFace = () => '<p>just a picture</p>'
    const html = renderAnvilFence(LEAD, true, { faces: { lead: lossy } })
    expect(html).toContain(
      'face &quot;lead&quot; did not draw &quot;score 82&quot;, &quot;Local food&quot;, &quot;Posts daily, answers comments, sells online.&quot;',
    )
  })

  test('a face that throws falls back to the stock body and says so', () => {
    const broken: CardFace = () => {
      throw new Error('host bug')
    }
    const html = renderAnvilFence(LEAD, true, { faces: { lead: broken } })
    expect(html).toContain('face &quot;lead&quot; failed; drawn as a plain card')
    expect(html).toContain('score 82')
  })

  test('a record with chips and prose and no rows does not announce missing subtasks', () => {
    expect(renderAnvilFence(LEAD, true)).not.toContain('No subtasks.')
    expect(renderAnvilFence('@card id=c\n? Empty', true)).toContain('No subtasks.')
  })

  test('a question is never drawn by a face', () => {
    const html = renderAnvilFence(
      '@card id=c type=lead ask="Add to outreach?"\n- [ ] add | Add\n- [ ] skip | Skip',
      true,
      { faces: { lead } },
    )
    expect(html).not.toContain('data-face')
    expect(html).toContain('anvil-task-pick')
  })

  test('a face can decorate the stock body rather than redraw it', () => {
    const framed: CardFace = (_b, { stock }) => `<div class="ring">${stock()}</div>`
    const html = renderAnvilFence(CARD.replace('type=story', 'type=lead'), true, { faces: { lead: framed } })
    expect(html).toContain('<div class="ring">')
    expect(html).not.toContain('did not draw')
  })

  test('a card with no rows and no status= claims no state', () => {
    const html = renderAnvilFence(LEAD, true)
    expect(html).not.toContain('anvil-status')
    expect(html).not.toContain('data-state=')
    // An authored status on a row-less card is still a claim somebody made.
    expect(renderAnvilFence('@card id=c status=blocked\n? Waiting on legal', true)).toContain('data-state="blocked"')
  })

  test('faces reach cards inside layout', () => {
    const html = renderAnvilFence(`@grid cols=2\n${LEAD}\n@end`, true, { faces: { lead } })
    expect(html).toContain('data-face="lead"')
  })
})

describe('totality contract', () => {
  test('no prefix of any fixture can make the renderer throw', () => {
    for (const fixture of FIXTURES) {
      for (let i = 0; i <= fixture.length; i++) {
        expect(() => renderAnvilFence(fixture.slice(0, i), false)).not.toThrow()
      }
    }
  })

  test('degenerate input still returns a string', () => {
    for (const src of ['', '@', '@@@@', '|||||', '- ', '?']) {
      expect(typeof renderAnvilFence(src, true)).toBe('string')
    }
  })
})
