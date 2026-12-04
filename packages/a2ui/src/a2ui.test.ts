/**
 * The round trip, driven the way a renderer drives it: export, press, read
 * the stamp, press again. Every action goes through FakeRenderer, which only
 * presses what is on screen, so "frozen" means frozen.
 */
import { describe, expect, test } from 'bun:test'
import { liveRows } from '@anvil-md/parser'
import { countReads, countScans, growth, LINEAR_GROWTH } from '../../../test/cost'
import { A2UIBridge } from './bridge'
import { a2uiSafe, fieldChecks } from './checks'
import { toA2UI } from './export'
import { FakeRenderer } from './fake-renderer'
import { type Component, STAMP_EVENT } from './types'

const AT = '2026-11-12T14:02:00Z'

function open(source: string, opts?: ConstructorParameters<typeof A2UIBridge>[1]) {
  const bridge = new A2UIBridge(source, opts)
  const first = bridge.surfaces[0]
  if (!first) throw new Error('no surface')
  return { bridge, r: new FakeRenderer(first.message), surface: first }
}

function onScreen(r: FakeRenderer, kind: string): Component[] {
  return r.reachable().filter(c => c.component === kind)
}

const KIND = `@choice id=project-kind
? What are we actually building?
- site    | Marketing site     | pages, no login
- product | Product UI         | accounts, state, real users
- !scrap  | Start from scratch | we bin the existing brand`

describe('@choice select=one: the click is the signature', () => {
  test('a press stamps the row, by whoever the host says, and freezes the block', () => {
    const { bridge, r } = open(KIND)
    const reply = bridge.receive(r.press('b0_r1', AT), { by: 'Ana' })
    expect(reply.ok).toBe(true)
    if (!reply.ok) return
    expect(reply.stamp).toBe(
      '<stamp block="project-kind" kind="choice" value="product" label="Product UI" at="2026-11-12T14:02:00.000Z" by="Ana">\nI picked Product UI.\n</stamp>',
    )
    r.apply(reply.messages)
    expect(onScreen(r, 'Button')).toEqual([])
    // The rejected rows are the record: all three are still drawn.
    const rows = r.reachable().filter(c => c.id.startsWith('b0_r') && c.component === 'Text')
    expect(rows.map(c => c['@accessibility']?.label)).toEqual([
      'Marketing site, not picked',
      'Product UI, picked',
      'Start from scratch, not picked',
    ])
  })

  test('a second action on a stamped block is refused, whatever it names (law III)', () => {
    const { bridge, r } = open(KIND)
    const stale = r.press('b0_r0', AT)
    expect(bridge.receive(r.press('b0_r1', AT)).ok).toBe(true)
    const again = bridge.receive(stale)
    expect(again.ok).toBe(false)
    if (!again.ok) expect(again.refused).toContain('already stamped')
  })

  test('a renderer cannot name a value nobody was offered', () => {
    const { bridge, r } = open(KIND)
    const action = r.press('b0_r0', AT)
    action.action.context.value = 'admin'
    const reply = bridge.receive(action)
    expect(reply.ok).toBe(false)
    expect(bridge.isStamped('project-kind')).toBe(false)
  })

  test('a refused action leaves the block answerable', () => {
    const { bridge, r } = open(KIND)
    const bad = r.press('b0_r0', AT)
    bad.action.context.value = 'nope'
    expect(bridge.receive(bad).ok).toBe(false)
    expect(bridge.receive(r.press('b0_r2', AT)).ok).toBe(true)
  })
})

describe('every refusal carries a code a host can match on', () => {
  // The sentence is for people and may change; the code is the contract
  // (§6.5). The bridge dropped it, so a host had only the sentence to go on.
  test("a stamp's refusal passes its §6.5 code through", () => {
    const { bridge, r } = open(KIND)
    const action = r.press('b0_r0', AT)
    action.action.context.value = 'admin'
    const reply = bridge.receive(action)
    expect(!reply.ok && reply.code).toBe('notOffered')

    const scale = open('@scale id=tone steps=5\n? Set\n% formal | Formal | Playful | 2')
    scale.r.set('/b0/dials/formal', 9)
    const off = scale.bridge.receive(scale.r.press('b0_submit', AT))
    expect(!off.ok && off.code).toBe('notANotch')
  })

  test("the bridge's own refusals have codes too: a second action, a malformed one", () => {
    const { bridge, r } = open(KIND)
    expect(bridge.receive(r.press('b0_r1', AT)).ok).toBe(true)
    const again = bridge.receive(r.press('b0_r0', AT))
    expect(!again.ok && again.code).toBe('alreadyStamped')
    const junk = bridge.receive({ version: '0.9' })
    expect(!junk.ok && junk.code).toBe('badAction')
  })
})

describe('an id takes one answer: only the first block with it can be answered (§11)', () => {
  // Every block with the id got a slot, so a press on a later @input id=x
  // stamped x as an input, and the @choice the id first named could never
  // be answered.
  const SHARED = '@choice id=x\n? Which?\n- a | A\n- b | B\n\n@input id=x\n? Name\n_ name | text | Name'

  test('a later block with the id has no slot and nothing to press, and the export says why', () => {
    const bridge = new A2UIBridge(SHARED)
    expect(bridge.slots.map(s => s.block.kind)).toEqual(['choice'])
    const later = bridge.surfaces[1]
    if (!later) throw new Error('no second surface')
    const r = new FakeRenderer(later.message)
    expect([...onScreen(r, 'Button'), ...onScreen(r, 'TextField')]).toEqual([])
    expect(r.reachable().some(c => c.component === 'Text' && String(c.text).includes('Name'))).toBe(true)
    expect(bridge.warnings).toContain(
      'x: an earlier block has this id, and an id takes one answer (§11); drawn as text, it cannot be answered',
    )
  })

  test('an action naming the id on the later surface is refused, and the first block stays answerable', () => {
    const bridge = new A2UIBridge(SHARED)
    const [first, later] = bridge.surfaces
    if (!first || !later) throw new Error('two surfaces expected')
    const forged = {
      version: '1.0',
      action: { name: STAMP_EVENT, surfaceId: later.surfaceId, timestamp: AT, context: { block: 'x', fields: { name: 'Ana' } } },
    }
    const reply = bridge.receive(forged)
    expect(!reply.ok && reply.code).toBe('badAction')
    expect(bridge.isStamped('x')).toBe(false)
    expect(bridge.receive(new FakeRenderer(first.message).press('b0_r0', AT)).ok).toBe(true)
  })
})

describe('select=many, @input and @scale submit once', () => {
  const MOOD = `@gallery id=mood select=many max=2
? Pick the ones that feel right
- ed | Editorial | dense, warm | img=https://example.com/ed.jpg
- sw | Swiss     | airy, cold  | img=https://example.com/sw.jpg
- br | Brutal    | loud, black | img=https://example.com/br.jpg`

  test('what the picker holds becomes values= in row order; past max= is refused', () => {
    const { bridge, r } = open(MOOD)
    r.set('/b0/picked', ['ed', 'sw', 'br'])
    expect(bridge.receive(r.press('b0_submit', AT)).ok).toBe(false)
    r.set('/b0/picked', ['br', 'ed'])
    const reply = bridge.receive(r.press('b0_submit', AT))
    expect(reply.ok && reply.stamp.split('\n')[0]).toBe(
      '<stamp block="mood" kind="gallery" values="ed,br" labels="Editorial,Brutal" at="2026-11-12T14:02:00.000Z">',
    )
    r.apply(reply.messages)
    expect(onScreen(r, 'Button')).toEqual([])
    expect(onScreen(r, 'ChoicePicker')).toEqual([])
  })

  const COMPANY = `@input id=company
? Tell me who you are
_ legal* | text   | Legal name
_ zip    | text   | Postcode | pattern=\\d{5}
_ token  | secret | API key`

  test('the server re-runs every field check: a renderer that skipped its own is refused', () => {
    const { bridge, r } = open(COMPANY)
    r.set('/b0/fields/legal', 'Acme')
    r.set('/b0/fields/zip', '12ab')
    const reply = bridge.receive(r.press('b0_submit', AT))
    expect(reply.ok).toBe(false)
    if (!reply.ok) expect(reply.refused).toContain('zip')
  })

  test('the stamp masks the secret, and so does the frozen surface', () => {
    const { bridge, r } = open(COMPANY)
    r.set('/b0/fields/legal', 'Acme')
    r.set('/b0/fields/token', 'correct horse')
    const reply = bridge.receive(r.press('b0_submit', AT))
    expect(reply.ok).toBe(true)
    if (!reply.ok) return
    expect(reply.stamp).toContain('<field name="token">••••••</field>')
    r.apply(reply.messages)
    const shown = JSON.stringify(r.reachable())
    expect(shown).not.toContain('horse')
    expect(onScreen(r, 'TextField')).toEqual([])
  })

  test('default= (§4.1.3): the picker and the switches start from the defaults, and untouched stamps accepted', () => {
    const many = open('@choice id=alerts select=many default=email,push\n? Alerts?\n- email | Email\n- push | Push\n- sms | SMS')
    const reply = many.bridge.receive(many.r.press('b0_submit', AT))
    expect(reply.ok && reply.stamp.split('\n')[0]).toBe(
      '<stamp block="alerts" kind="choice" values="email,push" labels="Email,Push" default="accepted" at="2026-11-12T14:02:00.000Z">',
    )

    const prefs = open('@input id=prefs default=digest\n? Notifications\n_ digest | bool | Weekly digest\n_ promo | bool | Product news')
    const kept = prefs.bridge.receive(prefs.r.press('b0_submit', AT))
    expect(kept.ok && kept.stamp).toContain('default="accepted"')
    expect(kept.ok && kept.stamp).toContain('<field name="digest">true</field>')
  })

  test('a dial left alone stamps its default; a notch off the track is refused', () => {
    const { bridge, r } = open('@scale id=tone steps=5\n? Set the dials\n% formal | Formal | Playful | 2\n% dense | Dense | Airy | 3')
    r.set('/b0/dials/formal', 9)
    expect(bridge.receive(r.press('b0_submit', AT)).ok).toBe(false)
    r.set('/b0/dials/formal', 4)
    const reply = bridge.receive(r.press('b0_submit', AT))
    expect(reply.ok && reply.stamp).toContain('<dial name="dense" value="3" norm="0.5" poles="Dense|Airy"/>')
  })
})

describe('a field or a dial named __proto__ is one like any other', () => {
  // Assigned, the agent's name hit Object.prototype's setter: the data model
  // never held the field, and the bridge dropped the renderer's value, so the
  // dial stamped its default over the notch the human set.
  test('the export puts it in the data model', () => {
    const input = open('@input id=p\n? Q\n_ __proto__ | text | Odd')
    expect(Object.entries(input.r.get('/b0/fields') as object)).toEqual([['__proto__', '']])
    const scale = open('@scale id=s\n? Q\n% __proto__ | Lo | Hi | 2')
    expect(Object.entries(scale.r.get('/b0/dials') as object)).toEqual([['__proto__', 2]])
  })

  test('the fake renderer writes and reads it as its own key, never Object.prototype', () => {
    // A JSON pointer segment is the agent's field name: assigned, `__proto__`
    // hit the setter and the typed value vanished; read, `constructor` handed
    // back Object itself as the value of a field nobody typed in.
    const { bridge, r } = open('@input id=p\n? Q\n_ __proto__ | text | Odd\n_ constructor | text | Also odd')
    expect(r.get('/b0/fields/constructor')).toBe('')
    expect(r.get('/b0/fields/toString')).toBeUndefined()
    r.set('/b0/fields/__proto__', 'typed')
    expect(r.get('/b0/fields/__proto__')).toBe('typed')
    const reply = bridge.receive(r.press('b0_submit', AT))
    expect(reply.ok && reply.stamp).toContain('<field name="__proto__">typed</field>')
  })

  test('the bridge stamps the value a renderer sent for it', () => {
    // JSON.parse is what a renderer's message arrives through, and it keeps
    // an own __proto__ key.
    const input = open('@input id=p\n? Q\n_ __proto__ | text | Odd')
    const typed = input.r.press('b0_submit', AT)
    typed.action.context.fields = JSON.parse('{"__proto__": "v"}')
    const a = input.bridge.receive(typed)
    expect(a.ok && a.stamp).toContain('<field name="__proto__">v</field>')

    const scale = open('@scale id=s\n? Q\n% __proto__ | Lo | Hi | 2')
    const moved = scale.r.press('b0_submit', AT)
    moved.action.context.dials = JSON.parse('{"__proto__": 4}')
    const b = scale.bridge.receive(moved)
    expect(b.ok && b.stamp).toContain('<dial name="__proto__" value="4"')
  })
})

describe('live rows (§4.1.2)', () => {
  const SLOT = `@choice id=slot query="calendar.free date=2026-11-20"
? When on Friday?
- morning   | Friday morning
- afternoon | Friday afternoon`
  const rows = liveRows([
    { value: '1000', label: '10:00' },
    { value: '1030', label: '10:30' },
  ]).options

  test('the offered rows are the buttons, and the stamp carries them', () => {
    const { bridge, r } = open(SLOT, { offered: { slot: { fn: 'calendar.free', rows } } })
    expect(onScreen(r, 'Button').length).toBe(2)
    const reply = bridge.receive(r.press('b0_r1', AT))
    expect(reply.ok && reply.stamp).toContain('query="calendar.free"')
    expect(reply.ok && reply.stamp).toContain('<offered value="1000" label="10:00"/>')
  })

  test('offered rows repeating a value draw one button, the first, and say so', () => {
    // Drawn raw, three buttons; pressing "Again" stamped label="Alpha", the
    // stamp holding the host's rows to one per value and the screen not.
    const twice = [
      { value: 'a', label: 'Alpha' },
      { value: 'a', label: 'Again' },
      { value: 'b', label: 'B' },
    ]
    const { bridge, r } = open(SLOT, { offered: { slot: { fn: 'calendar.free', rows: twice } } })
    expect(onScreen(r, 'Button').length).toBe(2)
    expect(bridge.warnings).toContain('slot: more than one row answers to "a"; only the first is drawn')
    const reply = bridge.receive(r.press('b0_r1', AT))
    expect(reply.ok && reply.stamp).toContain('value="b" label="B"')
  })

  test('a written row is refused once the live rows were what the human saw', () => {
    const { bridge, r } = open(SLOT, { offered: { slot: { fn: 'calendar.free', rows } } })
    const action = r.press('b0_r0', AT)
    action.action.context.value = 'morning'
    expect(bridge.receive(action).ok).toBe(false)
  })

  test('a block id that names an Object.prototype member is never an offer', () => {
    // `offered?.[b.id]` read Object.prototype.constructor for id=constructor:
    // no "not resolved" warning, then a TypeError on `rows.map` inside the
    // stamp when the human pressed a row.
    for (const id of ['constructor', 'toString', '__proto__', 'hasOwnProperty']) {
      const { bridge, r } = open(`@choice id=${id} query="x.y"\n? Q\n- a | A\n- b | B`, { offered: {} })
      expect(bridge.warnings.join(' '), id).toContain('query=x.y was not resolved')
      const reply = bridge.receive(r.press('b0_r0', AT))
      expect(reply.ok && reply.stamp, id).toContain('value="a"')
    }
  })

  test('rows from a function the block does not call are not drawn, and that is said', () => {
    // The stamp refuses them (only query='s own function can offer rows), so
    // drawing them would hand the human buttons no press could ever stamp.
    const { bridge, r } = open(SLOT, { offered: { slot: { fn: 'mail.send', rows } } })
    expect(bridge.warnings.join(' ')).toContain('rows were offered by mail.send, not query=calendar.free; the written rows are offered')
    const reply = bridge.receive(r.press('b0_r0', AT))
    expect(reply.ok && reply.stamp).toContain('value="morning"')
  })

  test('an unresolved query offers the written rows and says so', () => {
    const { bridge } = open(SLOT)
    expect(bridge.warnings.join(' ')).toContain('query=calendar.free was not resolved')
  })

  test('default= is matched against the offered rows in one pass, not a scan per name', () => {
    // A `some` over the offered rows per default made the export quadratic in
    // an agent-sized list, the shape §11's totality rule exists to bound.
    const live = (n: number) => {
      const names = Array.from({ length: n }, (_, i) => `v${i}`)
      const fence = `@choice id=c select=many max=${n} default=${names.join(',')} query="x.y"\n${names.map(v => `- ${v} | V`).join('\n')}`
      return { names, fence, rows: liveRows(names.map(value => ({ value, label: 'V' }))).options }
    }
    const reads = (n: number): number => {
      const { names, fence, rows } = live(n)
      let count = 0
      const offered = rows.map(o => countReads(o, 'value', () => count++))
      // A scan over the values themselves reads no row: the arrays are counted too.
      const out = countScans(() => toA2UI(fence, { offered: { c: { fn: 'x.y', rows: offered } } }), k => (count += k))
      expect(out.surfaces[0]?.message).toMatchObject({ createSurface: { dataModel: { b0: { picked: names } } } })
      return count
    }
    expect(growth(reads, 500)).toBeLessThan(LINEAR_GROWTH)
  })
})

describe('the envelope is judged before the answer', () => {
  test('another surface, another event, or no timestamp is refused', () => {
    const two = new A2UIBridge(`${KIND}\n@choice id=other\n- a | A`)
    const [first, second] = two.surfaces
    if (!first || !second) throw new Error('two surfaces expected')
    const action = new FakeRenderer(first.message).press('b0_r0', AT)
    action.action.surfaceId = second.surfaceId
    expect(two.receive(action).ok).toBe(false)

    const r = new FakeRenderer(first.message)
    const renamed = r.press('b0_r0', AT)
    renamed.action.name = 'something_else'
    expect(two.receive(renamed).ok).toBe(false)
    expect(two.receive({ version: '1.0', action: { ...r.press('b0_r0', AT).action, timestamp: 'yesterday' } }).ok).toBe(false)
    expect(two.receive('<stamp block="project-kind"/>').ok).toBe(false)
  })

  // at= was the renderer's raw string, so anything Date.parse took was
  // stamped as written: "Nov 12 2026", a date with no time, a local time
  // with no zone, and February 30th rolled into March.
  test('the timestamp is stamped as the UTC instant it names', () => {
    const { bridge, r } = open(KIND)
    const reply = bridge.receive(r.press('b0_r0', '2026-11-12T16:02:00.5+02:00'))
    expect(reply.ok && reply.stamp).toContain('at="2026-11-12T14:02:00.500Z"')
  })

  test.each(['Nov 12 2026 14:02', '2026-11-12', '2026-11-12T14:02:00', '2026-02-30T10:00:00Z', '2026-11-12T24:00:00Z', ' 2026-11-12T14:02:00Z'])(
    'a timestamp that is no ISO 8601 instant is refused: %p',
    at => {
      const { bridge, r } = open(KIND)
      const reply = bridge.receive(r.press('b0_r0', at))
      expect(!reply.ok && reply.code).toBe('badAction')
      expect(bridge.isStamped('project-kind')).toBe(false)
    },
  )

  test('a stamp the server already held survives a restart', () => {
    const { bridge, r } = open(KIND)
    bridge.restore(['project-kind'])
    expect(bridge.receive(r.press('b0_r0', AT)).ok).toBe(false)
  })
})

describe('what the export says about itself', () => {
  test('a block the basic catalog cannot draw is drawn as words, and warned about', () => {
    const out = toA2UI('@card id=c ask="Which next?"\n- [ ] ANV-1 | Metrics')
    expect(out.warnings.join(' ')).toContain('cannot be answered through A2UI')
  })

  test('- rows on a @message are not drawn, as render-html and the parser say (§11)', () => {
    const out = toA2UI('@message id=m channel=email\n? Hello\n> The body.\n- a | Row A\n- b | Row B')
    const create = out.surfaces[0]?.message
    const drawn = JSON.stringify(create && 'createSurface' in create ? create.createSurface.components : [])
    expect(drawn).toContain('The body.')
    expect(drawn).not.toContain('Row A')
    expect(drawn).not.toContain('Row B')
  })

  test('agent text cannot format itself: markdown in a prompt is escaped', () => {
    const out = toA2UI('@choice id=q\n? *really* # the [one](x)\n- a | A')
    const create = out.surfaces[0]?.message
    const prompt = create && 'createSurface' in create ? create.createSurface.components.find(c => c.id === 'b0_prompt') : undefined
    expect(prompt?.text).toBe('**\\*really\\* \\# the \\[one\\](x)**')
  })

  test('alt= and a danger note reach @accessibility; nothing is sent that was not authored', () => {
    const out = toA2UI('@note id=n tone=danger\nProduction is down.\n@choice id=c alt="Pick a plan"\n- a | A')
    const card = (i: number) => {
      const m = out.surfaces[i]?.message
      return m && 'createSurface' in m ? m.createSurface.components.find(c => c.id === 'root') : undefined
    }
    expect(card(0)?.['@accessibility']).toEqual({ live: 'assertive' })
    expect(card(1)?.['@accessibility']).toEqual({ label: 'Pick a plan' })
  })
})

describe('field checks become A2UI @checks only where A2UI cannot refuse them', () => {
  test('patterns A2UI would reject are kept back, and still enforced by the bridge', () => {
    for (const p of ['\\d{10}', '[A-Z]{2}\\d+', 'ab?c*']) expect(a2uiSafe(p), p).toBe(true)
    for (const p of ['(a+)+', '(a|ab)*c', '\\d+\\s*\\d+', '((a+)b){2}', 'a'.repeat(251)]) expect(a2uiSafe(p), p).toBe(false)
  })

  test('a pattern is anchored, because ANVIL matches the whole value and A2UI searches', () => {
    const [field] = toA2UI('@input id=i\n_ zip* | text | Zip | pattern=\\d{5} | error="Five digits"').surfaces[0]?.slots[0]?.block.fields ?? []
    if (!field) throw new Error('no field')
    expect(fieldChecks(field, '/b0/fields/zip')).toEqual([
      { condition: { '@call': 'required', args: { value: { '@path': '/b0/fields/zip' } } }, message: 'Five digits' },
      { condition: { '@call': 'regex', args: { value: { '@path': '/b0/fields/zip' }, pattern: '^(?:\\d{5})$' } }, message: 'Five digits' },
    ])
  })
})
