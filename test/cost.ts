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
 *   lasts, every `includes`, `indexOf`, `find`, `some`... adds the length of
 *   the array it was called on. Same doubling, same exactness. Timing the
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

const SCANS = ['includes', 'indexOf', 'lastIndexOf', 'find', 'findIndex', 'findLast', 'findLastIndex', 'some', 'every'] as const

/**
 * `run()`, with every array scan it makes adding the scanned array's length
 * through `add`. The builtins are restored however `run` ends.
 */
export function countScans<T>(run: () => T, add: (n: number) => void): T {
  const proto = Array.prototype as unknown as Record<string, (...args: unknown[]) => unknown>
  const saved = SCANS.map(name => [name, proto[name]] as const)
  const put = (name: string, value: unknown) => Object.defineProperty(Array.prototype, name, { value, writable: true, configurable: true, enumerable: false })
  for (const [name, original] of saved) {
    put(name, function (this: unknown[], ...args: unknown[]) {
      add(this.length)
      return original?.apply(this, args)
    })
  }
  try {
    return run()
  } finally {
    for (const [name, original] of saved) put(name, original)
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
