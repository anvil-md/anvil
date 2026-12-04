/**
 * Guards the guard. Each quadratic shape a cost check exists for is written
 * here on purpose, and the check must see it grow past LINEAR_GROWTH, while a
 * single pass stays under it. A shape the checks cannot see is a cost test
 * that stays green over the regression it was written for.
 */
import { describe, expect, test } from 'bun:test'
import { countIndexes, countReads, countScans, growth, LINEAR_GROWTH } from './cost'

const names = (n: number) => Array.from({ length: n }, (_, i) => `v${i}`)

/** The work `run` does over `n` names, as the cost checks count it. */
function counted(run: (items: string[], rows: { value: string }[]) => unknown) {
  return (n: number): number => {
    let count = 0
    const tick = () => count++
    const items = countIndexes(names(n), tick)
    const rows = names(n).map(value => countReads({ value }, 'value', tick))
    countScans(() => run(items, rows), k => (count += k))
    return count
  }
}

describe('the cost checks see every quadratic shape', () => {
  test.each([
    ['a find over objects per item', (items: string[], rows: { value: string }[]) => {
      for (const v of items) rows.find(r => r.value === v)
    }],
    ['an includes over strings per item', (items: string[]) => {
      for (const v of items) items.includes(v)
    }],
    ['a join per item', (items: string[]) => {
      // A plain copy, so only the join itself can be what grows.
      const plain = [...items]
      let hits = 0
      for (const v of items) if (plain.join(',') === v) hits++
      return hits
    }],
    ['an indexed for per item', (items: string[]) => {
      let hits = 0
      for (const v of names(items.length)) {
        for (let i = 0; i < items.length; i++) if (items[i] === v) hits++
      }
      return hits
    }],
  ])('%s', (_, run) => {
    expect(growth(counted(run), 200)).toBeGreaterThan(LINEAR_GROWTH)
  })

  test('a single pass stays linear', () => {
    const once = (items: string[], rows: { value: string }[]) => {
      const seen = new Set(items)
      for (let i = 0; i < items.length; i++) seen.has(items[i] ?? '')
      return rows.filter(r => seen.has(r.value)).map(r => r.value).join(',')
    }
    expect(growth(counted(once), 200)).toBeLessThan(LINEAR_GROWTH)
  })
})
