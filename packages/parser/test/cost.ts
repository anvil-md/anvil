/**
 * Bounded-work checks for the tests of the parser and the packages built on it.
 * Outside src/, so it never ships.
 *
 * Quadratic work hides in two places, and each gets the check it allows:
 *
 * - A loop over an agent-sized list (`rows.find` once per `default=` name). The
 *   work is COUNTABLE: give every row a getter that counts its reads, double
 *   the input, and a single pass reads twice as often where a scan per item
 *   reads four times as often. Exact, and no clock involved.
 * - The platform's regex backtracking, which no JS code can count. There the
 *   hostile input is timed against an ordinary input of the same size and
 *   shape, differing only in the feature that set off the backtracking, on
 *   the same machine in the same run. Below a millisecond the timer and the
 *   GC are what gets measured, so that is the floor. Every input below cost
 *   the quadratic code at least 400 ms.
 */

/** A linear pass reads twice as often when the input doubles; a scan per item, four times. */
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

/** The hostile run's cost over the ordinary run's, best of three each. */
export function costRatio(hostile: () => unknown, ordinary: () => unknown): number {
  const best = (run: () => unknown): number => {
    let min = Number.POSITIVE_INFINITY
    for (let i = 0; i < 3; i++) {
      const started = performance.now()
      run()
      min = Math.min(min, performance.now() - started)
    }
    return min
  }
  const base = best(ordinary)
  return best(hostile) / Math.max(base, 1)
}
