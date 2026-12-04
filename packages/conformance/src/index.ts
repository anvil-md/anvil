/**
 * @anvil-md/conformance -- the language-level test suite.
 *
 * `corpus.json` is the artefact. It is plain JSON with no TypeScript in it, so
 * an implementation in Go, Rust, Python or anything else can read the same
 * cases and run the same assertions; this file is only the reference runner.
 *
 * The corpus tests the LANGUAGE, not this codebase. Where an expectation names
 * HTML it names a substring the spec requires to be observable -- `data-sent`,
 * `+2 more`, an escaped script tag -- never a class name that happens to exist
 * in @anvil-md/render-html. A renderer with different class names should still
 * pass everything under `blocks`, `tree` and `warnings`; the `html*` keys are
 * for renderers that follow §9 and the reference stylesheet.
 */
import corpus from '../corpus.json' with { type: 'json' }

export interface BlockExpectation {
  kind?: string
  id?: string
  derivedId?: boolean
  prompt?: string
  subtext?: string
  optionValues?: string[]
  optionLabels?: string[]
  /** Whether each row is destructive, its value written `!value` (§4.1), in row order. */
  optionDanger?: boolean[]
  /**
   * The row `recommend=` marks (§4.1.1). `""` means NOTHING is marked -- an
   * empty string rather than `null` because a null and an absent key decode
   * the same in more than one language, and "absent" means "not asserted".
   */
  recommended?: string
  /**
   * The rows (or, on an @input, the bool fields) `default=` arrives with checked
   * (§4.1.3), in the order the block lists them. `[]` means nothing is checked.
   */
  defaults?: string[]
  taskStates?: string[]
  taskRefs?: string[]
  taskLabels?: string[]
  taskMeta?: string[]
  taskDetails?: string[]
  /** `null` in a slot means that row must NOT have rolled up. */
  taskRollups?: (string | null)[]
  meta?: string[][]
  progress?: { done?: number; total?: number; pct?: number; rollup?: boolean }
  /** @chart rows. `dataRaw` is the text the value was parsed out of (§4.16.1). */
  dataLabels?: string[]
  dataValues?: number[]
  dataRaw?: string[]
  /**
   * Each row's change from `was=`, COMPUTED (§4.16.5). `null` for a row with no
   * `was=`; `pct` is `null` when `was` is zero.
   */
  dataDeltas?: ({ diff: number; pct: number | null; tone: string } | null)[]
  /** The range the bars are drawn against, after §4.16.2 has had its say. */
  domain?: { floor?: number; top?: number; zeroPct?: number; authoredTop?: boolean; authoredFloor?: boolean }
  /** @flow nodes AFTER implied ones are resolved, in rank order. */
  nodeIds?: string[]
  nodeStates?: string[]
  /** Ranks as id lists, so a layering rule can be pinned without pixels. */
  ranks?: string[][]
  /** Every edge as `from>to`, in source order. */
  edges?: string[]
  /** The subset of `edges` the layout had to lift out of ranking (§4.17.3). */
  backEdges?: string[]
  /** What the block is to assistive technology, inferred and authored (§9.13). */
  a11y?: { label?: string; description?: string; live?: string; hidden?: boolean }
  /** Each row's accessible name: its `alt=` cell, else its label (§9.13). */
  optionAlts?: string[]
  /** @input field types after fallback, in row order (§4.3). */
  fieldTypes?: string[]
  /** @scale dial names, in row order: one dial per name (§4.8, §11). */
  dialNames?: string[]
  /** @scale dial defaults after §11 has resolved them: a notch from 1 to `steps`. */
  dialValues?: number[]
  /** The notch count after §11 has resolved `steps=`, written back onto the attribute (§4.8). */
  steps?: number
  /**
   * `checkField` run on a value (§4.3.1). `reason` is asserted only when given;
   * an implementation's own error wording is never part of conformance.
   */
  verdicts?: { field: string; value: string; ok: boolean; reason?: string }[]
  /** The function `query=` names (§4.1.2). `""` means the block calls nothing. */
  liveFn?: string
  /** Its arguments, exactly. */
  liveArgs?: Record<string, string>
  /**
   * A function's result turned into rows (§4.1.2). `result` is the INPUT, as a
   * host would receive it; the rest is what must come out. `warnings` is
   * exact, in order, like the case's own.
   */
  liveRows?: { result: unknown; values: string[]; labels?: string[]; alts?: string[]; warnings?: string[] }[]
}

export interface TreeExpectation {
  kind: string
  /** Child ids, in order. */
  children: string[]
}

/**
 * A row a live block was offered (§4.1.2), as a host hands it over. Only the
 * keys a stamp writes are here: its words, its faces, and whether it is
 * destructive.
 */
export interface OfferedRow {
  value: string
  label: string
  hint?: string
  img?: string
  swatch?: string[]
  font?: string
  sample?: string
  alt?: string
  danger?: boolean
}

/**
 * An answer to the FIRST block of the source, and what must come of it (§6).
 * `answer`, `offered` and the case's `partial` are INPUT, as a host would hand
 * them over; exactly one of `xml` and `refused` is the expectation.
 */
export interface StampExpectation {
  /** Exactly one key: the values picked, a value per field, a notch per dial. */
  answer: { picks?: string[]; fields?: Record<string, string>; dials?: Record<string, number> }
  /**
   * The rows a live block showed, and the function they came from. Absent:
   * the written rows. `fn` absent: a host that named no function, which is
   * refused like any function the block does not call.
   */
  offered?: { fn?: string; rows: OfferedRow[] }
  /** The whole stamp, byte for byte, written with no `at=`, `by=` or body of the host's own. */
  xml?: string
  /** A refusal, by its §6.5 code. Never the sentence: that may be reworded. */
  refused?: string
}

/** A `<stamp>` as a reader reads it back (§6.2), unescaped. */
export interface ReadTag {
  block: string
  kind: string
  /** Every attribute but `block` and `kind`, in the order written. */
  attrs: [key: string, value: string][]
  /** `text` is null for a self-closing element. */
  children: { name: string; attrs: [key: string, value: string][]; text: string | null }[]
  body: string
}

/**
 * A turn's text read back into stamp tags (§6.2): `text` is the INPUT, `tags`
 * every tag the reader must take out of it, in order. A refused tag is simply
 * absent. Run by every port that reads stamps (AnvilKit, the Rust crate); the
 * reference writes stamps and reads none, so its runner checks only that each
 * case is well formed.
 */
export interface ReadExpectation {
  text: string
  tags: ReadTag[]
  /**
   * What is left of the turn once its tags are taken out, trimmed as
   * JavaScript's `trim()` trims. Empty: the turn was only stamps, and draws as
   * the blocks it answered (§6.3). Asserted where a case states it.
   */
  prose?: string
}

export interface CaseExpectation {
  /** Stamp tags read back out of a turn (§6.2). */
  read?: ReadExpectation[]
  /** Positional, top level only. Containers are checked with `tree`. */
  blocks?: BlockExpectation[]
  topLevelKinds?: string[]
  tree?: TreeExpectation[]
  /** Deepest container nesting the parser is allowed to produce. */
  maxDepth?: number
  /** Exact: every block's warnings, flattened in document order, are exactly these. */
  warnings?: string[]
  /** Each entry must appear as a substring of some warning somewhere. */
  warningsContain?: string[]
  htmlContains?: string[]
  htmlExcludes?: string[]
  htmlCount?: Record<string, number>
  /** An answer stamped, or refused, as §6 and §6.5 say. */
  stamp?: StampExpectation
  /** For cases whose only requirement is that nothing explodes. */
  neverThrows?: boolean
}

export interface ConformanceCase {
  id: string
  /** The SPEC.md section this case pins. */
  spec: string
  title: string
  source: string
  /** Parse with `partial: true`, i.e. the fence is still arriving. */
  partial?: boolean
  expect: CaseExpectation
  /** A second source that must derive the same id as this one. */
  sameDerivedIdAs?: string
}

export interface Corpus {
  version: number
  about: string
  cases: ConformanceCase[]
}

export const CORPUS: Corpus = corpus as Corpus

export function cases(): ConformanceCase[] {
  return CORPUS.cases
}

/** Every distinct spec section the corpus pins, in document order. */
export function coveredSections(): string[] {
  const seen = new Set(CORPUS.cases.map(c => c.spec))
  return [...seen].sort((a, b) => {
    const pa = a.split('.').map(Number)
    const pb = b.split('.').map(Number)
    for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
      const d = (pa[i] ?? 0) - (pb[i] ?? 0)
      if (d !== 0) return d
    }
    return 0
  })
}
