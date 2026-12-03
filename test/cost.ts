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
 *   getter to count, so the count above cannot see it. `timeGrowth` times the
 *   same doubling; every read-count check is paired with one.
 * - The platform's regex backtracking, which no JS code can count. There the
 *   hostile input is timed against an ordinary input of the same size and
 *   shape, differing only in the feature that set off the backtracking.
 *
 * Every timing is best of three with the two sides interleaved, so a GC pause
 * or a clock step lands on both rather than on whichever ran second. Below a
 * millisecond the timer is what gets measured, so that is the floor.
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

/** Reads at 2n over reads at n. */
export function growth(readsAt: (n: number) => number, n: number): number {
  return readsAt(2 * n) / readsAt(n)
}

/** The hostile run's cost over the ordinary run's. */
export function costRatio(hostile: () => unknown, ordinary: () => unknown): number {
  const [h, o] = bestOfThree(hostile, ordinary)
  return h / Math.max(o, 1)
}

/**
 * The cost at 2n over the cost at n. `setup` builds the input outside the
 * clock and returns the run to time.
 */
export function timeGrowth(setup: (n: number) => () => unknown, n: number): number {
  const [big, small] = bestOfThree(setup(2 * n), setup(n))
  return big / Math.max(small, 1)
}

function bestOfThree(a: () => unknown, b: () => unknown): [number, number] {
  const time = (run: () => unknown): number => {
    const started = performance.now()
    run()
    return performance.now() - started
  }
  let bestA = Number.POSITIVE_INFINITY
  let bestB = Number.POSITIVE_INFINITY
  for (let i = 0; i < 3; i++) {
    bestA = Math.min(bestA, time(a))
    bestB = Math.min(bestB, time(b))
  }
  return [bestA, bestB]
}
