/**
 * One row per value, one field per name, one dial per name: the first wins.
 *
 * A stamp names a row by its value and a field or a dial by its name, so two
 * that share one are two controls whose answers cannot be told apart: the
 * stamp wrote `values="a,a"`, and the default= verdict counted one switch
 * twice. Written rows, a function's rows, the rows a host offered and the
 * default= lookups all go through here: one pass, one wording, said once per
 * repeated key however many times it repeats.
 */
export interface FirstOfEach<T> {
  /** The items with every repeat dropped, in their original order. */
  kept: T[]
  /** Each key's first item. */
  byKey: Map<string, T>
  /** Every key that came more than once, in the order it first repeated. */
  repeated: string[]
}

export function firstOfEach<T>(items: readonly T[], key: (item: T) => string): FirstOfEach<T> {
  const byKey = new Map<string, T>()
  const repeated = new Set<string>()
  const kept: T[] = []
  for (const item of items) {
    const k = key(item)
    if (byKey.has(k)) {
      repeated.add(k)
    } else {
      byKey.set(k, item)
      kept.push(item)
    }
  }
  return { kept, byKey, repeated: [...repeated] }
}

const SAID = {
  row: 'more than one row answers to',
  field: 'more than one field is named',
  dial: 'more than one dial is named',
} as const

/** The warning for a repeated key. AnvilKit says the same, word for word. */
export function onlyTheFirst(what: keyof typeof SAID, key: string): string {
  return `${SAID[what]} "${key}"; only the first is drawn`
}
