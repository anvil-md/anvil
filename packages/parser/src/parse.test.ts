import { describe, expect, test } from 'bun:test'
import { costRatio, countReads, countScans, growth, LINEAR_GROWTH, LINEAR_MARGIN } from '../../../test/cost'
import { liveRows } from './live'
import { parseAnvil } from './parse'
import { type AnvilBlock, chartDomain, chartNumber, chartPct, defaulted, flowGraph, taskProgress } from './types'

const CHOICE = `@choice id=deploy-target
? Where should I ship this?
: Staging is wiped nightly.
- prod   | Production  | live traffic, no undo
- !wipe  | Start over  | we bin the existing brand
- hold   | Nowhere yet`

describe('parseAnvil', () => {
  test('parses a choice: prompt, subtext, options, hints', () => {
    const [b] = parseAnvil(CHOICE).blocks
    expect(b?.kind).toBe('choice')
    expect(b?.id).toBe('deploy-target')
    expect(b?.derivedId).toBe(false)
    expect(b?.prompt).toBe('Where should I ship this?')
    expect(b?.subtext).toBe('Staging is wiped nightly.')
    expect(b?.options.map(o => o.value)).toEqual(['prod', 'wipe', 'hold'])
    expect(b?.options[0]?.hint).toBe('live traffic, no undo')
    expect(b?.options[1]?.danger).toBe(true)
    // A row with no hint cell must not invent one.
    expect(b?.options[2]?.hint).toBeUndefined()
  })

  test('attrs: quoted, bare-as-true, and plain', () => {
    const [b] = parseAnvil('@choice id=x select=many danger submit="Ship it"').blocks
    expect(b?.attrs.select).toBe('many')
    expect(b?.attrs.danger).toBe(true)
    expect(b?.attrs.submit).toBe('Ship it')
  })

  test('an attribute called __proto__ is kept like any other, never fed to the prototype setter', () => {
    // Assignment hit Object.prototype's setter, which ignores a string, so the
    // attribute vanished without a word: the silent drop §11 forbids.
    for (const [src, want] of [
      ['@choice id=x __proto__=y', 'y'],
      ['@choice id=x __proto__', true],
    ] as const) {
      const attrs = parseAnvil(src).blocks[0]?.attrs ?? {}
      expect(Object.hasOwn(attrs, '__proto__'), src).toBe(true)
      expect(attrs.__proto__, src).toBe(want)
      expect(Object.keys(attrs), src).toEqual(['id', '__proto__'])
      expect(Object.getPrototypeOf(attrs), src).toBe(Object.prototype)
    }
  })

  test('escaped pipe survives as a literal', () => {
    const [b] = parseAnvil('@choice id=x\n- a | Either \\| or | pick one').blocks
    expect(b?.options[0]?.label).toBe('Either | or')
    expect(b?.options[0]?.hint).toBe('pick one')
  })

  test('gallery cells are unordered and typed', () => {
    const src = '@gallery id=m render=swatch\n- ink | swatch=#111,#f5f2ea | Ink and paper | warm'
    const [b] = parseAnvil(src).blocks
    expect(b?.options[0]?.swatch).toEqual(['#111', '#f5f2ea'])
    expect(b?.options[0]?.label).toBe('Ink and paper')
    expect(b?.options[0]?.hint).toBe('warm')
  })

  test('fields: required star, type fallback, derived label', () => {
    const src = '@input id=c\n_ legal* | text | Legal name | Acme Ltd\n_ notes | wat\n_ site | url'
    const [b] = parseAnvil(src).blocks
    expect(b?.fields[0]).toMatchObject({ name: 'legal', required: true, placeholder: 'Acme Ltd' })
    expect(b?.fields[1]?.type).toBe('text')
    expect(b?.warnings.join()).toMatch(/unknown field type "wat"/)
    expect(b?.fields[2]?.label).toBe('Site')
  })

  test('a field name used twice keeps the first field and says so, once per name', () => {
    // A stamp names a field by its name and an answer holds one value per name,
    // so a second `x` is a field whose answer cannot be told from the first's.
    const src = '@input id=i default=x\n_ x | bool | X\n_ x | text | Again\n_ y | text\n_ x | bool | Third'
    const [b] = parseAnvil(src).blocks
    expect(b?.fields.map(f => `${f.name}:${f.type}:${f.label}`)).toEqual(['x:bool:X', 'y:text:Y'])
    expect(b?.warnings.filter(w => w.includes('named "x"'))).toEqual(['more than one field is named "x"; only the first is drawn'])
    expect(defaulted(b as AnvilBlock)).toEqual(['x'])
  })

  test('a row value used twice keeps the first row and says so, once per value', () => {
    // A stamp names a row by its value, so a second `a` is a row whose pick
    // cannot be told from the first's: the stamp wrote values="a,a".
    const src = '@choice id=c select=many default=a\n- a | A\n- a | Again\n- b | B\n- a | Third'
    const [b] = parseAnvil(src).blocks
    expect(b?.options.map(o => `${o.value}:${o.label}`)).toEqual(['a:A', 'b:B'])
    expect(b?.warnings.filter(w => w.includes('"a"'))).toEqual(['more than one row answers to "a"; only the first is drawn'])
    expect(defaulted(b as AnvilBlock)).toEqual(['a'])
  })

  test('- rows on a kind that draws none are said, and never warned about as repeats', () => {
    // Parsed into options no renderer of these kinds draws: dropped without a
    // word (§11), while the repeat check warned about rows nobody would see.
    const rows = Array.from({ length: 13 }, (_, i) => `- v${i % 12} | V`).join('\n')
    for (const kind of ['note', 'input', 'scale', 'message'] as const) {
      const [b] = parseAnvil(`@${kind} id=k\n? Q\n${rows}`).blocks
      const said = b?.warnings.filter(w => w.includes('rows') || w.includes('options'))
      expect(said, kind).toEqual([`- rows are not drawn on @${kind}`])
    }
    for (const kind of ['choice', 'gallery'] as const) {
      const [b] = parseAnvil(`@${kind} id=k\n? Q\n- a | A\n- b | B`).blocks
      expect(b?.warnings.filter(w => w.startsWith('- rows')), kind).toEqual([])
    }
  })

  test('_ and % rows on a kind that draws none are said, and never warned about as repeats', () => {
    // Deduped on every kind and said on none: a field on a @card vanished
    // without a word, and two on a @note claimed "only the first is drawn".
    for (const kind of ['note', 'choice', 'card', 'scale', 'message'] as const) {
      const [b] = parseAnvil(`@${kind} id=k\n? Q\n_ x | text\n_ x | text`).blocks
      expect(b?.warnings.filter(w => w.includes('_ rows') || w.includes('"x"')), kind).toEqual([`_ rows are not drawn on @${kind}`])
    }
    for (const kind of ['note', 'choice', 'card', 'input', 'message'] as const) {
      const [b] = parseAnvil(`@${kind} id=k\n? Q\n% x | L | R\n% x | L | R`).blocks
      expect(b?.warnings.filter(w => w.includes('% rows') || w.includes('"x"')), kind).toEqual([`% rows are not drawn on @${kind}`])
    }
    const [input] = parseAnvil('@input id=i\n_ x | text\n_ x | text').blocks
    expect(input?.warnings.filter(w => w.includes('rows'))).toEqual([])
    const [scale] = parseAnvil('@scale id=s\n% x | L | R\n% x | L | R').blocks
    expect(scale?.warnings.filter(w => w.includes('rows'))).toEqual([])
  })

  test('a dial name used twice keeps the first dial and says so, once per name', () => {
    // A stamp names a dial by its name: two dials called `x` were both drawn,
    // and the stamp wrote <dial name="x"> twice with one setting lost.
    const [b] = parseAnvil('@scale id=s\n% x | Lo | Hi | 2\n% x | A | B | 4\n% y | Lo | Hi\n% x | C | D | 5').blocks
    expect(b?.dials.map(d => `${d.name}:${d.left}:${d.value}`)).toEqual(['x:Lo:2', 'y:Lo:3'])
    expect(b?.warnings.filter(w => w.includes('"x"'))).toEqual(['more than one dial is named "x"; only the first is drawn'])
  })

  test('a repeated value is said one way, written or returned by a function, once per value', () => {
    // One rule, so one sentence: a function's rows said "the second was
    // skipped" once per repeat while written rows said "only the first is
    // drawn" once per value.
    const written = parseAnvil('@choice id=c\n? Q\n- a | A\n- a | Again\n- a | Third').blocks[0]?.warnings
    const live = liveRows([{ value: 'a' }, { value: 'a' }, { value: 'a' }]).warnings
    expect(live).toEqual(['more than one row answers to "a"; only the first is drawn'])
    expect(written).toEqual(live)
  })

  test('steps= out of range clamps to the nearer bound and says so; not a whole number is 5 (§11)', () => {
    const read = (steps: string) => {
      const [b] = parseAnvil(`@scale id=s ${steps}\n% a | Lo | Hi | 2`).blocks
      return [b?.attrs.steps, b?.warnings.filter(w => w.startsWith('steps'))]
    }
    expect(read('steps=20')).toEqual(['11', ['steps="20" is out of range 2..11, using 11']])
    expect(read('steps=1')).toEqual(['2', ['steps="1" is out of range 2..11, using 2']])
    expect(read('steps=0')).toEqual(['2', ['steps="0" is out of range 2..11, using 2']])
    expect(read('steps=-3')).toEqual(['2', ['steps="-3" is out of range 2..11, using 2']])
    expect(read('steps=2.5')).toEqual(['5', ['steps="2.5" is not a whole number, using 5']])
    expect(read('steps=lots')).toEqual(['5', ['steps="lots" is not a whole number, using 5']])
    expect(read('steps')).toEqual(['5', ['steps="true" is not a whole number, using 5']])
    expect(read('steps=7')).toEqual(['7', []])
    expect(read('')).toEqual([undefined, []])
  })

  test('a dial default out of range clamps and names the dial and both numbers (§11)', () => {
    // 4.5, not 3.5: parseInt reads 3.5 as 3, the middle notch anyway, so the
    // case passed on the parser that read a number nobody wrote.
    const src = '@scale id=t steps=5\n% a | Lo | Hi | 99\n% b | Lo | Hi | -4\n% c | Lo | Hi | 4.5\n% d | Lo | Hi\n% e | Lo | Hi | 4'
    const [b] = parseAnvil(src).blocks
    expect(b?.dials.map(d => d.value)).toEqual([5, 1, 3, 3, 4])
    expect(b?.warnings.filter(w => w.startsWith('dial'))).toEqual([
      'dial "a" default 99 is out of range 1..5, using 5',
      'dial "b" default -4 is out of range 1..5, using 1',
      'dial "c" default "4.5" is not a whole number, using 3',
    ])
  })

  test('unknown block degrades to a warned note, never a throw', () => {
    const [b] = parseAnvil('@wormhole id=x\n? hi').blocks
    expect(b?.kind).toBe('note')
    expect(b?.attrs.tone).toBe('warn')
    expect(b?.warnings.join()).toMatch(/unknown block "@wormhole"/)
  })

  test('derived ids are content-derived and position-independent', () => {
    const a = parseAnvil('@choice\n- x | X').blocks[0]
    const b = parseAnvil('@note\n> filler\n\n@choice\n- x | X').blocks[1]
    expect(a?.derivedId).toBe(true)
    expect(a?.id).toBe(b?.id)
    // Different content must not collide.
    expect(parseAnvil('@choice\n- y | Y').blocks[0]?.id).not.toBe(a?.id)
  })

  test('comments never reach the output', () => {
    const [b] = parseAnvil('@choice id=x\n# secret note\n- a | A').blocks
    expect(b?.options).toHaveLength(1)
    expect(JSON.stringify(b)).not.toContain('secret note')
  })

  test('a line with no sigil folds into the prompt rather than vanishing', () => {
    const [b] = parseAnvil('@choice id=x\nplain words\n- a | A').blocks
    expect(b?.prompt).toBe('plain words')
  })

  test('over-long option lists warn but are never truncated', () => {
    const rows = Array.from({ length: 14 }, (_, i) => `- v${i} | Label ${i}`).join('\n')
    const [b] = parseAnvil(`@choice id=x\n${rows}`).blocks
    expect(b?.options).toHaveLength(14)
    expect(b?.warnings.join()).toMatch(/past the point a human scans/)
  })

  test('partial marks the doc but still yields blocks', () => {
    const doc = parseAnvil('@choice id=x\n- a | A', { partial: true })
    expect(doc.partial).toBe(true)
    expect(doc.blocks).toHaveLength(1)
  })
})

const CARD = `@card id=ANV-114 type=story status=flight as=14:02
? Payment retry ladder
: Three attempts, then dead-letter.
+ 5 pts | high | Sprint 24
- [x] ANV-115 | Retry scheduler | Ana
- [~] ANV-117 | Dead-letter queue | Kit
> Needs the SQS policy from infra.
> PR 482.
- [!] ANV-118 | Alerting hook | blocked on ANV-117
- [ ] ANV-119 | Metrics`

describe('default= (§4.1.3)', () => {
  const warned = (src: string) => parseAnvil(src).blocks[0]?.warnings ?? []
  const preset = (src: string) => {
    const b = parseAnvil(src).blocks[0]
    return b ? defaulted(b) : null
  }

  test('row order wins over the order written, and a name written twice counts once', () => {
    expect(preset('@choice id=c select=many default=c,a,c\n- a | A\n- b | B\n- c | C')).toEqual(['a', 'c'])
  })

  test('a bare default= names nothing, and says so', () => {
    expect(preset('@choice id=c select=many default\n- a | A')).toEqual([])
    expect(warned('@choice id=c select=many default\n- a | A').join(' ')).toContain('names no option')
  })

  test('a block with nothing to pre-check refuses it, a scale included: its default lives on the % row', () => {
    expect(warned('@scale id=s default=formal\n% formal | Formal | Playful | 2').join(' ')).toContain('nothing to pre-check on @scale')
    expect(warned('@card id=c ask="Next?" select=many default=A-1\n- [ ] A-1 | One').join(' ')).toContain('nothing to pre-check on @card')
  })

  test('min= counts too: defaults below it cannot be submitted untouched', () => {
    expect(preset('@choice id=c select=many min=2 default=a\n- a | A\n- b | B')).toEqual([])
    expect(warned('@choice id=c select=many min=2 default=a\n- a | A\n- b | B').join(' ')).toContain('min=2')
  })

  test('no default= means no warning and nothing checked', () => {
    expect(preset('@choice id=c select=many\n- a | A')).toEqual([])
    expect(warned('@choice id=c select=many\n- a | A')).toEqual([])
  })
})

describe('@card', () => {
  test('reads the four checkbox states, plus the in-flight aliases', () => {
    const [b] = parseAnvil('@card id=c\n- [ ] a\n- [x] b\n- [~] c\n- [!] d\n- [/] e\n- [-] f').blocks
    expect(b?.tasks.map(t => t.state)).toEqual(['todo', 'done', 'flight', 'blocked', 'flight', 'flight'])
    expect(b?.warnings).toEqual([])
  })

  test('a task row is an option row that already has an answer', () => {
    const [b] = parseAnvil(CARD).blocks
    expect(b?.kind).toBe('card')
    expect(b?.prompt).toBe('Payment retry ladder')
    expect(b?.tasks[0]).toMatchObject({ state: 'done', ref: 'ANV-115', label: 'Retry scheduler', meta: 'Ana' })
    // One cell only: the ref doubles as the label, exactly as an option's value does.
    const [solo] = parseAnvil('@card id=c\n- [ ] Write the runbook').blocks
    expect(solo?.tasks[0]).toMatchObject({ ref: 'Write the runbook', label: 'Write the runbook' })
  })

  test('> under a task row is that row detail, not the block prose', () => {
    const [b] = parseAnvil(CARD).blocks
    expect(b?.tasks[1]?.detail).toBe('Needs the SQS policy from infra.\nPR 482.')
    expect(b?.prose).toBe('')
  })

  test('> before any task row is still prose', () => {
    const [b] = parseAnvil('@card id=c\n> orphan\n- [ ] a').blocks
    expect(b?.prose).toBe('orphan')
    expect(b?.tasks[0]?.detail).toBe('')
  })

  test('+ keeps its cells grouped by line', () => {
    const [b] = parseAnvil(CARD).blocks
    // One line in, one row out. A @message needs `patch.diff | 4 KB` to stay a
    // single attachment; flattening here made the size a second one.
    expect(b?.meta).toEqual([['5 pts', 'high', 'Sprint 24']])
    const [two] = parseAnvil('@card id=c\n+ a | b\n+ c').blocks
    expect(two?.meta).toEqual([['a', 'b'], ['c']])
  })

  test('progress is COUNTED, and no attribute can override it', () => {
    // The whole reason @card is an ANVIL block rather than an HTML embed.
    const [b] = parseAnvil('@card id=c progress=99/99 done=99\n- [x] a\n- [ ] b\n- [ ] c').blocks
    const p = taskProgress(b!)
    expect(p).toMatchObject({ done: 1, total: 3, pct: 33, rollup: false })
  })

  test('an n/m meta cell rolls up, and a bare row still counts as one', () => {
    const [b] = parseAnvil('@card id=e\n- [~] A | Story A | 3/7\n- [x] B | Story B | 6/6\n- [ ] C | Story C').blocks
    const p = taskProgress(b!)
    expect(p).toMatchObject({ done: 9, total: 14, rollup: true })
  })

  test('a child claiming more done than total is refused, not clamped', () => {
    // Clamping laundered a typo into a confident 4/4 -- an open row rendering
    // as 100% done, which is the exact lie the block exists to prevent.
    const [b] = parseAnvil('@card id=e\n- [~] A | Story A | 9/4').blocks
    expect(b?.tasks[0]?.total).toBeUndefined()
    expect(b?.warnings.join(' ')).toContain('more done than total')
  })

  test('a date in the meta cell is not a rollup', () => {
    // `due 24/12` scored twelve of twelve and rendered the card done.
    for (const meta of ['due 24/12', 'rev 1/2', 'PR 3/7 checks']) {
      const [b] = parseAnvil(`@card id=c\n- [ ] ANV-1 | Ship it | ${meta}`).blocks
      expect(b?.tasks[0]?.total).toBeUndefined()
      expect(taskProgress(b!)).toMatchObject({ done: 0, total: 1 })
    }
  })

  test('a count after an explicit separator IS a rollup, and keeps the rest of the cell', () => {
    const [b] = parseAnvil('@card id=c\n- [~] A | Story | Kit · 6/6\n- [ ] B | Other | 0/9').blocks
    expect(b?.tasks[0]).toMatchObject({ done: 6, total: 6, meta: 'Kit' })
    expect(taskProgress(b!)).toMatchObject({ done: 6, total: 15, rollup: true })
  })

  test('a checkbox on a @choice warns and still renders the option', () => {
    const [b] = parseAnvil('@choice id=c\n- [x] a | A').blocks
    expect(b?.options[0]?.value).toBe('a')
    expect(b?.tasks).toHaveLength(0)
    expect(b?.warnings.join(' ')).toContain('only @card and @board')
  })

  test('a card row with no checkbox is a todo plus a warning, never a dropped row', () => {
    const [b] = parseAnvil('@card id=c\n- ANV-1 | Something').blocks
    expect(b?.tasks[0]).toMatchObject({ state: 'todo', ref: 'ANV-1' })
    expect(b?.warnings.join(' ')).toContain('no [ ] state')
  })

  test('a wrapped header is caught, because otherwise it is invisible', () => {
    // §3.2 ends a header at the newline, so the second line was folded into the
    // prompt: the block lost `ask=` and gained a line of machine text as its
    // title, and said nothing about either.
    const [b] = parseAnvil('@message channel=email to="a@x"\n         from="b@x" ask="Send?"\n> hi').blocks
    expect(b?.warnings.join(' ')).toContain('wrapped @ header')
    // Prose that merely contains an `=` is not a wrapped header.
    expect(parseAnvil('@choice id=c\nx = y + 1\n- a | A').blocks[0]?.warnings).toEqual([])
  })

  test('an unknown checkbox character degrades to todo with a warning', () => {
    const [b] = parseAnvil('@card id=c\n- [z] ANV-1 | Something').blocks
    expect(b?.tasks[0]?.state).toBe('todo')
    expect(b?.warnings.join(' ')).toContain('unknown task state')
  })
})

describe('layout', () => {
  const GRID = `@grid cols=3 min=16rem
@card id=a
? A
- [x] one
@card id=b
? B
@end`

  test('a container holds its children instead of flattening them into the doc', () => {
    const doc = parseAnvil(GRID)
    expect(doc.blocks).toHaveLength(1)
    expect(doc.blocks[0]?.kind).toBe('grid')
    expect(doc.blocks[0]?.children.map(c => c.id)).toEqual(['a', 'b'])
  })

  test('a container has no id: layout is never stamped, voided or targeted', () => {
    const doc = parseAnvil('@grid id=nope\n@card id=a\n? A')
    expect(doc.blocks[0]?.id).toBe('')
    expect(doc.blocks[0]?.warnings.join(' ')).toContain('layout has no id')
  })

  test('a container title comes from ? rather than opening a note beside it', () => {
    const doc = parseAnvil('@stack\n? This sprint\n@card id=a\n? A')
    expect(doc.blocks).toHaveLength(1)
    expect(doc.blocks[0]?.prompt).toBe('This sprint')
    expect(doc.blocks[0]?.children).toHaveLength(1)
  })

  test('a stack nests inside a grid -- and a third level is flattened, not dropped', () => {
    const doc = parseAnvil('@grid\n@stack\n@grid\n@card id=deep\n? Deep\n@end\n@end\n@end')
    const stack = doc.blocks[0]?.children[0]
    expect(stack?.kind).toBe('stack')
    expect(stack?.children.map(c => c.id)).toEqual(['deep'])
    expect(stack?.warnings.join(' ')).toContain('flattened')
  })

  test('every @end still balances after a flattened level', () => {
    const doc = parseAnvil('@grid\n@stack\n@grid\n@card id=deep\n? Deep\n@end\n@end\n@card id=after\n? After')
    // The third @grid consumed the first @end; `after` therefore belongs to the grid.
    expect(doc.blocks).toHaveLength(1)
    expect(doc.blocks[0]?.children.map(c => c.kind)).toEqual(['stack', 'card'])
  })

  test('a line under a flattened container is a note where the next block lands (§11)', () => {
    const [grid] = parseAnvil('@grid\n@stack\n@grid\n? Deep\n@end\n@end\n@end').blocks
    const stack = grid?.children[0]
    expect(stack?.children.map(c => [c.kind, c.prompt])).toEqual([['note', 'Deep']])
  })

  test('an unclosed container closes at the fence, the same as an unclosed ~~~', () => {
    const doc = parseAnvil('@grid cols=2\n@card id=a\n? A', { partial: true })
    expect(doc.blocks).toHaveLength(1)
    expect(doc.blocks[0]?.children).toHaveLength(1)
  })

  test('a container says so when it swallows a row it cannot draw', () => {
    // Options, fields, dials, prose and chips were parsed into a container and
    // then never rendered: content the agent wrote, gone without a trace.
    for (const row of ['- opt | O', '_ n | text', '% d | L | R', '+ chip', '> prose', ': sub']) {
      const doc = parseAnvil(`@grid\n${row}\n@end`)
      expect(doc.blocks[0]?.warnings.join(' ')).toContain('holds blocks')
    }
    // `?` is the one line a container does draw.
    expect(parseAnvil('@grid\n? Title\n@end').blocks[0]?.warnings).toEqual([])
  })

  test('a container names an astral first character whole, never half a surrogate pair', () => {
    // charAt(0) took one UTF-16 unit, so an emoji became a lone surrogate inside
    // the warning: a string no UTF-8 encoder can write and no agent can read.
    const warnings = parseAnvil('@stack\n😀 shipped\n@end').blocks[0]?.warnings ?? []
    expect(warnings.join(' ')).toContain('not "😀" rows')
    for (const w of warnings) expect(w.isWellFormed(), w).toBe(true)
  })

  test('deep nesting is bounded work, not quadratic', () => {
    // 60k containers took 5.7s and hung 60k warning strings off one block,
    // which white-screens a transcript as surely as the throw §11 forbids.
    const src = `${'@grid\n'.repeat(10_000)}@card id=a\n? A`
    const started = performance.now()
    const doc = parseAnvil(src)
    const elapsed = performance.now() - started
    expect(elapsed).toBeLessThan(500)
    const warnings = doc.blocks[0]?.children[0]?.warnings ?? []
    expect(warnings.length).toBeLessThanOrEqual(1)
  })

  test('a stray @end is visible, not silent', () => {
    const doc = parseAnvil('@end')
    expect(doc.blocks[0]?.warnings.join(' ')).toContain('stray @end')
  })

  test('a block after @end is a sibling of the container, not a child', () => {
    const doc = parseAnvil('@grid\n@card id=a\n? A\n@end\n@card id=b\n? B')
    expect(doc.blocks.map(b => b.kind)).toEqual(['grid', 'card'])
    expect(doc.blocks[1]?.id).toBe('b')
  })
})

const CHART = `@chart id=signups render=bar unit=k
? Signups by week
- W21 | 3.2
- W22 | 4.8 | launch
- W23 | 4.1`

const FLOW = `@flow id=retry dir=right
? Payment retry ladder
- [x] charge | Charge  | 1st attempt
- [~] retry1 | Retry 1
- [!] dlq    | Dead letter | shape=round
- charge -> retry1 | fails
- retry1 -> dlq | 2h
- retry1 -> charge | recovered`

describe('@chart', () => {
  test('a data row is label, number, note -- and the raw text is kept', () => {
    const [b] = parseAnvil(CHART).blocks
    expect(b?.kind).toBe('chart')
    expect(b?.data.map(d => d.label)).toEqual(['W21', 'W22', 'W23'])
    expect(b?.data.map(d => d.value)).toEqual([3.2, 4.8, 4.1])
    expect(b?.data[1]?.note).toBe('launch')
    expect(b?.warnings).toEqual([])
  })

  test('a value cell with no number is refused, and says which row', () => {
    const [b] = parseAnvil('@chart id=c\n- Mon | lots\n- Tue | 4').blocks
    expect(b?.data.map(d => d.label)).toEqual(['Tue'])
    // Drawing it at zero would claim Monday was nought rather than unreadable.
    expect(b?.warnings.join()).toMatch(/"Mon" has no number/)
  })

  test('numbers: thousands, magnitude suffixes, percent, sign -- and nothing else', () => {
    expect(chartNumber('1,204')).toBe(1204)
    expect(chartNumber('4.8k')).toBe(4800)
    expect(chartNumber('2M')).toBe(2_000_000)
    expect(chartNumber('-3.5%')).toBe(-3.5)
    // Narrow on purpose: a date and a ratio must not become magnitudes.
    expect(chartNumber('24/12')).toBeNull()
    expect(chartNumber('3/7')).toBeNull()
    expect(chartNumber('lots')).toBeNull()
    expect(chartNumber('')).toBeNull()
  })

  test('raw survives to the model, so 4.8k is not rewritten as 4800', () => {
    const [b] = parseAnvil('@chart id=c\n- a | 4.8k').blocks
    expect(b?.data[0]?.value).toBe(4800)
    expect(b?.data[0]?.raw).toBe('4.8k')
  })

  test('a single numeric cell is an unlabelled series point', () => {
    const [b] = parseAnvil('@chart id=c\n- 12\n- 14\n- 11').blocks
    expect(b?.data.map(d => d.value)).toEqual([12, 14, 11])
    expect(b?.data.every(d => d.label === '')).toBe(true)
    expect(b?.warnings).toEqual([])
  })

  test('values= is sugar, and the rows win when both are present', () => {
    const sugar = parseAnvil('@chart id=c values=3,5,4').blocks[0]
    expect(sugar?.data.map(d => d.value)).toEqual([3, 5, 4])

    const both = parseAnvil('@chart id=c values=3,5,4\n- a | 9').blocks[0]
    expect(both?.data.map(d => d.value)).toEqual([9])
    expect(both?.warnings.join()).toMatch(/values= is ignored/)
  })

  test('the floor is zero, so a bar length is a magnitude', () => {
    const [b] = parseAnvil('@chart id=c\n- a | 96\n- b | 98').blocks
    const d = chartDomain(b as AnvilBlock)
    expect(d.floor).toBe(0)
    expect(d.top).toBe(98)
    // Floored at 96 this would draw 98 as twice 96. That is the oldest lie in
    // data visualisation and the domain is what prevents it.
    expect(chartPct(d, 96)).toBeCloseTo(97.96, 1)
  })

  test('negatives lower the floor and put zero inside the range', () => {
    const [b] = parseAnvil('@chart id=c\n- a | -4\n- b | 8').blocks
    const d = chartDomain(b as AnvilBlock)
    expect(d.floor).toBe(-4)
    expect(d.top).toBe(8)
    expect(d.zeroPct).toBeCloseTo(33.33, 1)
  })

  test('max= widens the range but can never narrow it below the data', () => {
    const wide = parseAnvil('@chart id=c max=100\n- a | 40').blocks[0]
    expect(chartDomain(wide as AnvilBlock).top).toBe(100)
    expect(wide?.warnings).toEqual([])

    const clipped = parseAnvil('@chart id=c max=50\n- a | 90').blocks[0]
    expect(chartDomain(clipped as AnvilBlock).top).toBe(90)
    expect(clipped?.warnings.join()).toMatch(/below the largest value \(90\); using 90/)
  })

  test('min= lifts the floor off zero, and the domain records that it did', () => {
    const src = '@chart id=c min=99 max=100\n- a | 99.21\n- b | 99.99'
    const d = chartDomain(parseAnvil(src).blocks[0] as AnvilBlock)
    // Against a zero floor these two bars are indistinguishable, which is a
    // chart that has told the reader nothing.
    expect(d.floor).toBe(99)
    expect(d.top).toBe(100)
    expect(d.authoredFloor).toBe(true)
    expect(chartPct(d, 99.21)).toBeCloseTo(21, 5)
  })

  test('a floor of zero is never flagged as authored, even when min=0 says so', () => {
    const d = chartDomain(parseAnvil('@chart id=c min=0\n- a | 4').blocks[0] as AnvilBlock)
    expect(d.floor).toBe(0)
    // Nothing to announce: zero is what a reader already assumes.
    expect(d.authoredFloor).toBe(false)
  })

  test('neither bound may exclude a value it is supposed to contain', () => {
    const low = parseAnvil('@chart id=c min=99.5\n- a | 99.21\n- b | 99.99').blocks[0]
    expect(chartDomain(low as AnvilBlock).floor).toBe(99.21)
    expect(low?.warnings.join()).toMatch(/min="99.5" is above the smallest value \(99.21\)/)

    const high = parseAnvil('@chart id=c max=50\n- a | 90').blocks[0]
    expect(chartDomain(high as AnvilBlock).top).toBe(90)
    expect(high?.warnings.join()).toMatch(/max="50" is below the largest value \(90\)/)
  })

  test('goal= extends the range, because a target off screen is not a target', () => {
    const [b] = parseAnvil('@chart id=c goal=120\n- a | 40').blocks
    expect(chartDomain(b as AnvilBlock).top).toBe(120)
  })

  test('a checkbox on a chart row is warned about, and the row still draws', () => {
    const [b] = parseAnvil('@chart id=c\n- [x] a | 4').blocks
    expect(b?.data.map(d => d.value)).toEqual([4])
    expect(b?.warnings.join()).toMatch(/a @chart row is a value, not a task/)
  })
})

describe('@flow', () => {
  test('the arrow decides: a row with one is an edge, a row without declares a node', () => {
    const [b] = parseAnvil(FLOW).blocks
    expect(b?.kind).toBe('flow')
    expect(b?.nodes.map(n => n.id)).toEqual(['charge', 'retry1', 'dlq'])
    expect(b?.nodes.map(n => n.state)).toEqual(['done', 'flight', 'blocked'])
    expect(b?.nodes[2]?.shape).toBe('round')
    expect(b?.edges.map(e => `${e.from}>${e.to}`)).toEqual(['charge>retry1', 'retry1>dlq', 'retry1>charge'])
    expect(b?.edges[0]?.label).toBe('fails')
    expect(b?.warnings).toEqual([])
  })

  test('a chain is one row and several edges', () => {
    const [b] = parseAnvil('@flow id=f\n- a -> b -> c -> d').blocks
    expect(b?.edges.map(e => `${e.from}>${e.to}`)).toEqual(['a>b', 'b>c', 'c>d'])
  })

  test('-- needs spaces, because it is one hyphen from dead-letter', () => {
    const dashed = parseAnvil('@flow id=f\n- dead-letter -> sink').blocks[0]
    expect(dashed?.edges[0]).toMatchObject({ from: 'dead-letter', to: 'sink', undirected: false })

    const plain = parseAnvil('@flow id=f\n- a -- b').blocks[0]
    expect(plain?.edges[0]).toMatchObject({ from: 'a', to: 'b', undirected: true })

    // No spaces: this is an id, not a connection.
    const id = parseAnvil('@flow id=f\n- multi--word | Label').blocks[0]
    expect(id?.nodes[0]?.id).toBe('multi--word')
    expect(id?.edges).toEqual([])
  })

  test('every arrow spelling reaches the same edge', () => {
    for (const arrow of ['->', '-->', '=>', '→']) {
      const [b] = parseAnvil(`@flow id=f\n- a ${arrow} b`).blocks
      expect(b?.edges[0]).toMatchObject({ from: 'a', to: 'b' })
    }
  })

  test('an edge may name a node nobody declared', () => {
    const [b] = parseAnvil('@flow id=f\n- build -> test').blocks
    const g = flowGraph(b as AnvilBlock)
    expect(g.nodes.map(n => n.id)).toEqual(['build', 'test'])
    expect(g.nodes.every(n => !n.declared)).toBe(true)
    expect(g.nodes[0]?.label).toBe('build')
  })

  test('longest path: a step waiting on two things is drawn after both', () => {
    const [b] = parseAnvil('@flow id=f\n- a -> b\n- b -> c\n- a -> c').blocks
    const g = flowGraph(b as AnvilBlock)
    // Shortest path would put c beside b. It waits on b, so it goes after it.
    expect(g.ranks.map(r => r.map(n => n.id))).toEqual([['a'], ['b'], ['c']])
  })

  test('a cycle terminates, keeps its back edge, and ranks the rest', () => {
    const [b] = parseAnvil('@flow id=f\n- a -> b\n- b -> c\n- c -> a').blocks
    const g = flowGraph(b as AnvilBlock)
    expect(g.ranks.map(r => r.map(n => n.id))).toEqual([['a'], ['b'], ['c']])
    // Dropped, it would hide the loop. Ranked, it would not terminate.
    expect(g.edges.filter(e => e.back).map(e => `${e.from}>${e.to}`)).toEqual(['c>a'])
  })

  test('a self-loop is refused as the typo it almost always is', () => {
    const [b] = parseAnvil('@flow id=f\n- a -> a').blocks
    expect(b?.edges).toEqual([])
    expect(b?.warnings.join()).toMatch(/points at itself/)
  })

  test('a checkbox on an edge row is ignored, loudly', () => {
    const [b] = parseAnvil('@flow id=f\n- [x] a -> b').blocks
    expect(b?.edges.map(e => `${e.from}>${e.to}`)).toEqual(['a>b'])
    expect(b?.warnings.join()).toMatch(/on an edge row is ignored/)
  })

  test('an unknown shape falls back to a box and says so', () => {
    const [b] = parseAnvil('@flow id=f\n- a | A | shape=hexagon\n- a -> b').blocks
    expect(b?.nodes[0]?.shape).toBe('box')
    expect(b?.warnings.join()).toMatch(/unknown shape "hexagon"/)
  })

  test('nodes and edges past the cap are counted, never silently dropped', () => {
    const edges = Array.from({ length: 60 }, (_, i) => `- n${i} -> n${i + 1}`).join('\n')
    const [b] = parseAnvil(`@flow id=f\n${edges}`).blocks
    expect(b?.warnings.join()).toMatch(/61 nodes is past the 40/)
    const g = flowGraph(b as AnvilBlock)
    expect(g.nodes.length).toBe(40)
    expect(g.dropped).toBe(21)
  })
})

export const FIXTURES = [
  CHOICE,
  CARD,
  CHART,
  FLOW,
  '@grid cols=3 min=16rem\n@card id=a\n? A\n- [x] one\n@stack\n@note\n> hi\n@end\n@end',
  '@board id=s max=2\n? Sprint\n- [ ] a | A\n- [~] b | B\n- [x] c | C',
  '@gallery id=m render=image\n- a | A | img=https://x.test/a.jpg',
  '@input id=c\n_ a* | longtext | Notes',
  '@scale id=t steps=7\n% a | Lo | Hi | 2',
  '@note tone=warn\n> careful',
  '@choice id=x\n- a | A | b=|c\\| | img=',
]

export const HOSTILE = [
  '',
  '\n\n\n',
  '@',
  '@@@@',
  '- ',
  '_ ',
  '% ',
  '?',
  '#',
  '@choice id=\n- ',
  '@choice id="unclosed\n- a | A',
  '|||||',
  '\\|\\|\\|',
  '@choice\n- \\|',
  `@choice\n${'- a | A\n'.repeat(500)}`,
  '@scale\n% a | Lo | Hi | NaN',
  '@gallery\n- a | img=javascript:alert(1)',
  '@gallery\n- a | swatch=#fff;}</style><script>alert(1)</script>',
  '@end',
  '@end\n@end\n@end',
  '@card\n- [',
  '@card\n- []',
  '@card\n- [ ]',
  '@card\n- [ ] | | |',
  '@card\n- [x] a | b | 1/0',
  '@card\n- [x] a | b | 0/0',
  '@card\n>',
  '@card\n+',
  '@grid min=100vw;background:url(x)\n@card id=a',
  `@grid\n${'@stack\n'.repeat(200)}@card id=a`,
  `@card\n${'- [x] a\n'.repeat(500)}`,
  '@chart\n- ',
  '@chart\n- a | b',
  '@chart\n- | |',
  '@chart values=',
  '@chart values=,,,',
  '@chart values=a,b,c',
  '@chart max=constructor\n- a | 1',
  '@chart min=__proto__ goal=toString\n- a | 1',
  '@chart render=constructor\n- a | 1',
  '@chart max=1e999\n- a | 1',
  '@chart\n- a | 0\n- b | 0',
  '@flow\n- ->',
  '@flow\n- -> b',
  '@flow\n- a ->',
  '@flow\n- a -> a',
  '@flow\n- a -> b -> a',
  '@flow\n- a -- b -- a',
  '@flow\n- a | A | shape=__proto__',
  '@flow dir=constructor\n- a -> b',
  '@flow\n- [x] a -> b',
  '@flow\n- a -> b\n- a -> b\n- a -> b',
  // A dense cycle: the ranking relaxation must terminate on every one of them.
  `@flow\n${Array.from({ length: 60 }, (_, i) => `- n${i} -> n${(i + 7) % 60}`).join('\n')}`,
]

/**
 * Inputs too big to walk prefix by prefix -- a megabyte of source is a million
 * parses, and the fuzzer above would never finish.
 *
 * They are here rather than dropped because SIZE is its own failure mode, and a
 * different one: these break by exceeding a limit rather than by malforming a
 * line, so no amount of small hostile input finds them.
 *
 * The one that mattered: `Math.max(...values)` in chartClip, which runs inside
 * the parser. A 200k-row chart is fine in Bun 1.4 and a RangeError in Node 22
 * (measured 2026-08-24) -- so the suite would have run green, on Bun, on the
 * exact input that took the totality contract down for anyone on Node.
 */
export const HUGE = [
  `@chart max=1\n${'- x | 1\n'.repeat(200000)}`,
  `@chart render=line\n${'- 1\n'.repeat(200000)}`,
  `@flow\n${'- a -> b\n'.repeat(20000)}`,
  `@flow\n${Array.from({ length: 4000 }, (_, i) => `- n${i} -> n${i + 1}`).join('\n')}`,
]

describe('totality contract', () => {
  // The critical test. An LLM emits these token by token, so EVERY prefix of
  // a fence is a real input a renderer will see. A throw here is a broken page,
  // not a broken block.
  test('no prefix of any fixture can make the parser throw', () => {
    for (const fixture of FIXTURES) {
      for (let i = 0; i <= fixture.length; i++) {
        expect(() => parseAnvil(fixture.slice(0, i), { partial: true })).not.toThrow()
      }
    }
  })

  test('no prefix of any HOSTILE input can make the parser throw either', () => {
    // These used to get one flat not.toThrow() and no prefix walk, which is the
    // half of the contract that never actually gets exercised in production.
    for (const fixture of HOSTILE) {
      for (let i = 0; i <= fixture.length; i++) {
        expect(() => parseAnvil(fixture.slice(0, i), { partial: true })).not.toThrow()
      }
    }
  })

  test('hostile and degenerate input is survivable', () => {
    for (const src of HOSTILE) {
      expect(() => parseAnvil(src)).not.toThrow()
    }
  })

  test('a fence far bigger than anyone should write still parses without throwing', () => {
    for (const src of HUGE) {
      expect(() => parseAnvil(src)).not.toThrow()
    }
  })

  test('a huge chart is folded rather than spread into an argument list', () => {
    // This size is a RangeError out of `Math.max(...values)` in Node 22 and not
    // in Bun 1.4, which is exactly why the extent is folded: the parser cannot
    // promise totality on a limit that belongs to whoever installed it.
    const [b] = parseAnvil(`@chart id=c max=1\n${'- x | 5\n'.repeat(200000)}`).blocks
    expect(b?.data.length).toBe(200000)
    expect(chartDomain(b as AnvilBlock).top).toBe(5)
    expect(b?.warnings.join()).toMatch(/below the largest value \(5\)/)
  })

  test('a flow with twenty thousand edges is bounded before it is ranked', () => {
    const [b] = parseAnvil(`@flow id=f\n${'- a -> b\n'.repeat(20000)}`).blocks
    expect(b?.warnings.join()).toMatch(/20000 edges is past the 120/)
    const g = flowGraph(b as AnvilBlock)
    expect(g.edges.length).toBe(120)
    expect(g.nodes.length).toBe(2)
  })

  test('a query= word with no = is read once, not once per character', () => {
    // The argument pattern required `=`, so a 40 KB word without one failed
    // at every one of its characters after reading to its end: 1.8 s.
    const word = 'a'.repeat(20_000)
    const ratio = costRatio(
      () => parseAnvil(`@choice id=c query="a.b ${word}"\n- x | X`),
      () => parseAnvil(`@choice id=c query="a.b ${word}=1"\n- x | X`),
    )
    expect(ratio).toBeLessThan(LINEAR_MARGIN)
  })

  test('a repeated query= argument is found in one pass over the arguments', () => {
    // keys.indexOf per key: ten thousand distinct arguments were 260 ms, the
    // same count of one repeated key a few. Same length, same count.
    const n = 10_000
    const distinct = Array.from({ length: n }, (_, i) => `k${String(i).padStart(5, '0')}=1`).join(' ')
    const repeated = Array.from({ length: n }, () => 'kxxxxx=1').join(' ')
    const ratio = costRatio(
      () => parseAnvil(`@choice id=c query="a.b ${distinct}"\n- x | X`),
      () => parseAnvil(`@choice id=c query="a.b ${repeated}"\n- x | X`),
    )
    expect(ratio).toBeLessThan(LINEAR_MARGIN)
  })

  test('a long run of spaces in a task meta cell is not rescanned for a rollup', () => {
    // The rollup pattern tried a separator at every space of the run and read
    // to its end each time, and the strip of the text before a count did it
    // again: 1.8 s for 40 KB.
    const run = (gap: string) => () => parseAnvil(`@card id=c\n- [ ] a | A | a${gap}b · 1/2\n- [ ] b | B | a${gap}b`)
    const ratio = costRatio(run(' '.repeat(20_000)), run('x'.repeat(20_000)))
    expect(ratio).toBeLessThan(LINEAR_MARGIN)
  })

  test('default= is matched against the rows in one pass, not one scan per name', () => {
    // 600 KB of default= over as many rows took 11 s: a find per name.
    const block = (kind: 'choice' | 'input', n: number): AnvilBlock => {
      const names = Array.from({ length: n }, (_, i) => `v${i}`)
      const src =
        kind === 'choice'
          ? `@choice id=c select=many max=${n} default=${names.join(',')}\n${names.map(v => `- ${v} | V`).join('\n')}`
          : `@input id=i default=${names.join(',')}\n${names.map(v => `_ ${v} | bool`).join('\n')}`
      return parseAnvil(src).blocks[0] as AnvilBlock
    }
    const reads = (kind: 'choice' | 'input') => (n: number): number => {
      const b = block(kind, n)
      let count = 0
      const tick = () => count++
      b.options = b.options.map(o => countReads(o, 'value', tick))
      b.fields = b.fields.map(f => countReads(f, 'name', tick))
      // A scan over the names themselves reads no row: the arrays are counted too.
      expect(countScans(() => defaulted(b), k => (count += k))).toHaveLength(n)
      return count
    }
    for (const kind of ['choice', 'input'] as const) {
      expect(growth(reads(kind), 500), kind).toBeLessThan(LINEAR_GROWTH)
    }
  })

  test('a prototype key never reaches a value slot', () => {
    // `gap=constructor` substituted a function's source into the track formula.
    for (const src of [
      '@grid gap=constructor\n@note\n> x',
      '@grid gap=__proto__\n@note\n> x',
      '@note tone=toString\n> x',
      '@card id=c type=__proto__\n- [x] a',
      '@gallery id=g render=constructor\n- a | A',
    ]) {
      expect(() => parseAnvil(src)).not.toThrow()
    }
  })

  test('junk types do not throw', () => {
    for (const junk of [null, undefined, 42, {}, []]) {
      expect(() => parseAnvil(junk as unknown as string)).not.toThrow()
    }
  })
})
