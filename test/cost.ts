/**
 * Bounded-work checks for the tests of the parser and the packages built on it.
 * Repo-level and outside every package's src/, so it never ships. AnvilKit's
 * `LinearCostTests.swift` is the same thing in Swift.
 *
 * Quadratic work hides in three places, and each gets the check it allows:
 *
 * - A loop over an agent-sized list of objects (`rows.find` once per
 *   `default=` name). The work is COUNTABLE: give every row a getter that
 *   counts its reads, double the input, and a single pass reads twice as often
 *   where a scan per item reads four times as often. Exact, and no clock.
 * - A scan over primitives (`names.includes(v)` over strings). A string has no
 *   getter to count, so `countScans` counts the array instead: while the run
 *   lasts, every `includes`, `find`, `filter`, `map`, `join`, `for...of`...
 *   adds the length of the array, or string, it was called on, and
 *   `countIndexes` counts an indexed `for`, which calls no builtin. Same
 *   doubling, same exactness. `cost.test.ts` holds every shape to it. Timing the
 *   doubling was tried first and measured a linear pass at up to 7x in the
 *   full suite, past a quadratic one's 4.5x in isolation.
 * - The platform's regex backtracking, which no JS code can count. There the
 *   hostile input is timed against an ordinary input of the same size and
 *   shape, differing only in the feature that set off the backtracking, best
 *   of three with the two sides interleaved so a pause lands on both. Below a
 *   millisecond the timer is what gets measured, so that is the floor.
 */

/** A linear pass costs twice as much when the input doubles; a scan per item, four times. */
export const LINEAR_GROWTH = 3

/** How many times the ordinary input's cost a hostile one may take. */
export const LINEAR_MARGIN = 10

/** `obj` with `key` turned into a getter that calls `tick` on every read. */
export function countReads<T extends object>(obj: T, key: keyof T, tick: () => void): T {
  const value = obj[key]
  return Object.defineProperty({ ...obj }, key, {
    get() {
      tick()
      return value
    },
    enumerable: true,
    configurable: true,
  })
}

/**
 * `items` behind a proxy that calls `tick` on every read by index. An indexed
 * `for` calls no builtin, so `countScans` never saw one per item; a string has
 * no getter for `countReads`. The array is the thing to count.
 */
export function countIndexes<T>(items: T[], tick: () => void): T[] {
  return new Proxy(items, {
    get(target, key, receiver) {
      if (typeof key === 'string' && /^\d+$/.test(key)) tick()
      return Reflect.get(target, key, receiver)
    },
  })
}

/**
 * Every builtin that walks the array or string it is called on. A pass is a
 * pass whether it searches (`includes`), copies (`filter`, `map`) or only
 * visits (`forEach`, a `for...of`, a spread): one per item is quadratic all
 * the same. The first list alone missed a `filter` per item and a string
 * `includes` per item, both quadratic and both green.
 */
const ARRAY_SCANS: readonly PropertyKey[] = [
  'includes',
  'indexOf',
  'lastIndexOf',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
  'some',
  'every',
  'filter',
  'map',
  'flatMap',
  'forEach',
  'reduce',
  'reduceRight',
  // A join or a concat per item walks the whole array each time.
  'join',
  'concat',
  // for...of, spread, destructuring, `new Set(array)`.
  Symbol.iterator,
]
const STRING_SCANS: readonly PropertyKey[] = ['includes', 'indexOf', 'lastIndexOf', 'split', 'replace', 'replaceAll', 'match', 'matchAll', 'search']

type Scanned = { length: number }

/**
 * `run()`, with every array and string scan it makes adding the scanned
 * value's length through `add`. The builtins are restored however `run` ends.
 */
export function countScans<T>(run: () => T, add: (n: number) => void): T {
  const targets = [
    ...ARRAY_SCANS.map(key => [Array.prototype, key] as const),
    ...STRING_SCANS.map(key => [String.prototype, key] as const),
  ]
  const saved = targets.map(([proto, key]) => [proto, key, Reflect.get(proto, key) as (...args: unknown[]) => unknown] as const)
  const put = (proto: object, key: PropertyKey, value: unknown) =>
    Object.defineProperty(proto, key, { value, writable: true, configurable: true, enumerable: false })
  for (const [proto, key, original] of saved) {
    put(proto, key, function (this: Scanned, ...args: unknown[]) {
      add(this.length)
      return original.apply(this, args)
    })
  }
  try {
    return run()
  } finally {
    for (const [proto, key, original] of saved) put(proto, key, original)
  }
}

/** Reads at 2n over reads at n. */
export function growth(readsAt: (n: number) => number, n: number): number {
  return readsAt(2 * n) / readsAt(n)
}

/** The hostile run's cost over the ordinary run's. */
export function costRatio(hostile: () => unknown, ordinary: () => unknown): number {
  const time = (run: () => unknown): number => {
    const started = performance.now()
    run()
    return performance.now() - started
  }
  let h = Number.POSITIVE_INFINITY
  let o = Number.POSITIVE_INFINITY
  for (let i = 0; i < 3; i++) {
    h = Math.min(h, time(hostile))
    o = Math.min(o, time(ordinary))
  }
  return h / Math.max(o, 1)
}
