import Foundation

/// A parsed ANVIL document.
public struct AnvilDocument: Sendable {
    /// Top-level blocks, in source order. A container's children are nested
    /// inside it rather than flattened here.
    public let blocks: [Parsed]

    /// Everything the parser refused to be silent about. Never empty because
    /// something went wrong "quietly" -- see ``AnvilWarning``.
    public let warnings: [AnvilWarning]

    public init(blocks: [Parsed], warnings: [AnvilWarning] = []) {
        self.blocks = blocks
        self.warnings = warnings
    }

    public struct Parsed: Identifiable, Sendable {
        /// The authored `id=`, else one derived from the block's content
        /// (SPEC 11). It is the `block=` in the stamp, so it must name the
        /// same block on every client: derived exactly as the reference
        /// parser derives it, never from position.
        public let id: String
        /// True when nobody wrote `id=` and the id came from the content.
        public let derivedId: Bool
        public let kind: String
        /// The header's attributes. A bare key is `.bare`, never the text
        /// "true" (SPEC 3.2).
        public let attributes: [String: AnvilAttribute]
        public let prompt: String
        public let subtext: String?
        public let options: [AnvilOption]
        public let fields: [Field]
        public let scales: [Scale]
        public let tasks: [Task]
        /// `@chart` rows that carried a number. A row that did not is refused
        /// and warned about rather than drawn at zero.
        public let data: [AnvilDatum]
        /// The range `data` is drawn against. Nil when the block is not a chart.
        public let domain: AnvilDomain?
        /// `@flow` edges, in source order. Self-loops are refused, not listed.
        public let edges: [AnvilEdge]
        /// Counted off the rows. There is no `progress=` to disagree with it.
        public let progress: AnvilProgress?
        /// Per-task rollup, nil where the row had none or it was refused.
        public let rollups: [AnvilRollup?]
        public let prose: [String]
        public let literal: String?
        /// Blocks inside a `@grid` or `@stack`. Empty for everything else.
        public internal(set) var children: [Parsed]
        /// SPEC 4.1.1: the one row the agent would pick. Nil when `recommend=`
        /// is absent or names nothing the human can pick -- it is dropped
        /// whole, never matched to the nearest row.
        public let recommended: String?
        /// SPEC 4.1.3: the rows (on an `@input`, the bool fields) that arrive
        /// checked, in block order. Empty when there is no `default=` or
        /// nothing it named could stand. Never set on a single-select.
        public let defaulted: [String]
        /// SPEC 5: true on every block of a fence still streaming, children
        /// included -- drawn, never answered, so a stamp for it is refused.
        /// Set by `AnvilParser.parse(_:partial:)`.
        public internal(set) var isPartial = false

        public var selectMany: Bool { attributes["select"] == "many" }
        /// SPEC 4.16.5: each row's change from `was=`, computed. Nil where the
        /// row has none.
        public var deltas: [AnvilDelta?] { data.map { $0.delta(blockBetter: attributes["better"]?.text) } }
        public var isContainer: Bool { AnvilKind(rawValue: kind)?.isContainer ?? false }
    }

    /// A `- [ ] ref | Label | meta` row. The box is the state.
    public struct Task: Identifiable, Sendable {
        public let id: String
        public let state: State
        public let ref: String
        public let label: String
        public let meta: String?
        public let detail: String?

        public enum State: String, Sendable {
            case todo, flight, done, blocked

            /// `[ ]` todo, `[~]` in flight (`/` and `-` alias it), `[x]` done,
            /// `[!]` blocked.
            public init(box: Character) {
                self = State(known: box) ?? .todo
            }

            /// Nil for a glyph that names no state, which the parser reads
            /// as todo and says so. No glyph at all, `[]`, is todo.
            init?(known box: Character?) {
                switch box {
                case nil, " ": self = .todo
                case "x", "X": self = .done
                case "~", "/", "-": self = .flight
                case "!": self = .blocked
                default: return nil
                }
            }
        }
    }

    public struct Field: Identifiable, Sendable {
        public let id: String
        public let name: String
        public let type: String
        public let required: Bool
        /// The third cell, raw. Kept for callers that read it; prefer `label`.
        public let hint: String?
        /// `_ name | type | Label | placeholder`: the label, or the name
        /// title-cased when the row has none (SPEC 4.3).
        public let label: String
        /// The fourth cell. What the empty control shows, not what it holds.
        public let placeholder: String?
        /// SPEC 4.3.1: what the value must look like before the block stamps.
        /// Already proven satisfiable; run it with `check(_:)`.
        public let checks: AnvilFieldChecks

        public var fieldType: AnvilFieldType { AnvilFieldType(rawValue: type) ?? .text }

        public init(
            id: String, name: String, type: String, required: Bool, hint: String?, label: String,
            placeholder: String?, checks: AnvilFieldChecks = .none
        ) {
            self.id = id
            self.name = name
            self.type = type
            self.required = required
            self.hint = hint
            self.label = label
            self.placeholder = placeholder
            self.checks = checks
        }
    }

    public struct Scale: Identifiable, Sendable {
        public let id: String
        public let name: String
        public let low: String
        public let high: String
        /// The notch it starts on, 1...steps: the parser always settles one
        /// (SPEC 4.8, 11), so it is never absent.
        public let value: Int
    }
}

/// A line-oriented ANVIL parser.
///
/// SPEC section 3: "Line-oriented, no lookahead. Leading whitespace is
/// insignificant." That is why this is small -- the grammar was designed so a
/// model streaming tokens cannot paint itself into a corner, and the same
/// property makes the parser almost trivial.
///
/// The oracle is the conformance corpus, `packages/conformance/corpus.json`,
/// which `ConformanceTests` runs in full. What that run does and does not
/// assert is in this package's README, under "Status against the corpus".
///
/// SPEC section 3.1 also decides the failure mode for us: "A line beginning
/// with none of the above is treated as prose and appended to the current
/// prompt. This is deliberate: an agent that forgets a sigil gets
/// slightly-wrong rendering, never a crash." So nothing here throws.
public enum AnvilParser {
    /// SPEC 4.14. Two deep, and the third is flattened.
    static let maxLayoutDepth = 2

    /// A whole fence. Kept as its own function, beside `parse(_:partial:)`,
    /// so `sources.map(AnvilParser.parse)` compiles as it did in 0.6.0.
    public static func parse(_ source: String) -> AnvilDocument {
        read(source)
    }

    /// - Parameter partial: the fence is still arriving (SPEC 5). Every block
    ///   is marked `isPartial`: drawn, and refused if anyone stamps it.
    public static func parse(_ source: String, partial: Bool) -> AnvilDocument {
        let document = read(source)
        return partial ? AnvilDocument(blocks: markPartial(document.blocks), warnings: document.warnings) : document
    }

    private static func markPartial(_ blocks: [AnvilDocument.Parsed]) -> [AnvilDocument.Parsed] {
        blocks.map { block in
            var marked = block
            marked.isPartial = true
            marked.children = markPartial(block.children)
            return marked
        }
    }

    private static func read(_ source: String) -> AnvilDocument {
        var blocks: [AnvilDocument.Parsed] = []
        var warnings: [AnvilWarning] = []
        var current: Builder?
        /// Open containers, outermost first. SPEC 4.14 caps layout nesting at
        /// two deep, so this never grows past two -- a third `@grid` is
        /// FLATTENED into the one already open and warned about, rather than
        /// being parsed into a depth nothing can draw.
        var containers: [Builder] = []
        /// Containers opened past the cap, flattened rather than pushed. They
        /// are always the innermost, so a count holds what a stack would, and
        /// each `@end` closes one of them before it closes a real container.
        var flattened = 0
        /// Whether the innermost real container has had its flattening said.
        /// A real container closing resets it, as the reference's does.
        var warnedFlat = false
        /// True from a container's header to the next header or `@end`: the
        /// lines straight under the header are the container's own (`?` is
        /// its label). Anywhere else a line with no block open is a note.
        var containerIsCursor = false
        var literalBuffer: [String]?

        /// Finishes the open block into the innermost container, or top level.
        ///
        /// `finishChart` runs HERE rather than per-row, because `values=` can
        /// only be judged against the rows once they are all in, and a domain
        /// computed before the last datum arrives is a domain that excludes it.
        func closeCurrent() {
            guard let builder = current else { return }
            // The reference's order (`finish` in parse.ts), so an exact list
            // of a block's warnings is the same list from either port.
            warnings.append(contentsOf: builder.repeatWarnings())
            warnings.append(contentsOf: builder.finishChart(line: builder.headerLine))
            warnings.append(contentsOf: builder.statusWarnings(line: builder.headerLine))
            warnings.append(contentsOf: builder.flowWarnings(line: builder.headerLine))
            warnings.append(contentsOf: builder.recommendWarnings(line: builder.headerLine))
            warnings.append(contentsOf: builder.defaultWarnings(line: builder.headerLine))
            warnings.append(contentsOf: builder.rowWarnings())
            warnings.append(contentsOf: AnvilA11yRules.problems(
                kind: builder.resolvedKind, attributes: builder.attributes, line: builder.headerLine
            ))
            warnings.append(contentsOf: builder.liveWarnings(line: builder.headerLine))
            let finished = builder.build()
            if containers.isEmpty { blocks.append(finished) } else { containers[containers.count - 1].children.append(finished) }
            current = nil
        }

        /// Closes the innermost container.
        func closeContainer() {
            closeCurrent()
            guard let finished = containers.popLast()?.build() else { return }
            warnedFlat = false
            if containers.isEmpty { blocks.append(finished) } else { containers[containers.count - 1].children.append(finished) }
        }

        func closeAll() {
            closeCurrent()
            while !containers.isEmpty { closeContainer() }
        }

        // Lines as the reference reads them: split on `\n` alone and trimmed as
        // JavaScript trims. Split on every newline Foundation knows, a U+2028
        // in a label cut the row in two; trimmed of `.whitespaces`, a U+FEFF
        // stayed on and the line's sigil was not its first character.
        for (index, rawLine) in source.jsSplit("\n").enumerated() {
            let line = rawLine.jsTrimmed
            let lineNumber = index + 1

            // Inside a ~~~ fence everything is verbatim, including sigils.
            if literalBuffer != nil {
                // The id hashes every content line, literal included, the
                // way the reference parser reads them: trimmed, no comments.
                if !line.isEmpty, !line.starts(withScalar: "#") { current?.body.append(line) }
                if line == "~~~" {
                    current?.literal = literalBuffer?.joined(separator: "\n")
                    literalBuffer = nil
                } else {
                    literalBuffer?.append(rawLine.unicodeScalars.last == "\r" ? String(rawLine.unicodeScalars.dropLast()) : rawLine)
                }
                continue
            }

            if line.isEmpty { continue }
            if line.starts(withScalar: "#") { continue } // parsed, never rendered, never sent

            if line.starts(withScalar: "@") {
                let header = line.droppingFirstScalar

                if Self.header(header).kind == "end" {
                    // The open block ends here whatever `@end` turns out to
                    // close, as at any other header.
                    closeCurrent()
                    containerIsCursor = false
                    if flattened > 0 {
                        flattened -= 1
                    } else if containers.isEmpty {
                        // SPEC 11, as the reference: a warned note where the
                        // line stood. A document warning alone was drawn by
                        // nothing between the blocks either side of it.
                        let stray = Builder(header: "note tone=warn", line: lineNumber)
                        stray.prose = [line]
                        stray.anonymous = true
                        blocks.append(stray.build())
                        warnings.append(AnvilWarning("stray @end with no open @grid or @stack", line: lineNumber))
                    } else {
                        closeContainer()
                    }
                    continue
                }

                let builder = Builder(header: header, line: lineNumber)
                warnings.append(contentsOf: builder.headerWarnings)

                if builder.resolvedKind?.isContainer == true {
                    closeCurrent()
                    // A container never passes through closeCurrent's checks.
                    warnings.append(contentsOf: AnvilA11yRules.problems(
                        kind: builder.resolvedKind, attributes: builder.attributes, line: lineNumber
                    ))
                    if containers.count >= Self.maxLayoutDepth {
                        // SPEC 4.14: two deep is the cap. A third is flattened
                        // into the one already open rather than parsed into a
                        // depth no renderer can draw. Said once per container
                        // it happens under, as the reference says it.
                        if !warnedFlat {
                            warnings.append(AnvilWarning(
                                "layout nests \(Self.maxLayoutDepth) deep at most; deeper containers are flattened",
                                line: lineNumber
                            ))
                            warnedFlat = true
                        }
                        flattened += 1
                        containerIsCursor = false
                    } else {
                        containers.append(builder)
                        containerIsCursor = true
                    }
                } else {
                    closeCurrent()
                    current = builder
                    containerIsCursor = false
                }
                continue
            }

            // A row belongs to the open BLOCK. Straight under a container's
            // header a line is the container's: `?` is its label, and anything
            // else has nowhere to go. SPEC 4.14 says a layout holds blocks, not
            // rows, and eating a line silently is "parsed and then not drawn" --
            // which this did to every line but `- + _ %`, the label included.
            if current == nil, containerIsCursor, let container = containers.last {
                if line.starts(withScalar: "?") {
                    container.prompt.append(rest(line))
                } else {
                    // The first SCALAR, as the reference takes the first code
                    // point. A Character is a whole cluster, so a skin-toned
                    // emoji would quote two scalars where the reference quotes one.
                    let first = line.unicodeScalars.first.map { String($0) } ?? ""
                    warnings.append(AnvilWarning(
                        "@\(container.kind) holds blocks, not \"\(first)\" rows; this line is not drawn",
                        line: lineNumber
                    ))
                }
                continue
            }

            // SPEC 11: a line with no block open is an implicit `@note` -- before
            // the first header, after an `@end`, under a flattened container. It
            // lands where the next block would: the innermost open container,
            // else the top level. Dropping it was a silent drop.
            let block = current ?? Builder(header: "note", line: lineNumber)
            current = block
            block.body.append(line)

            switch line.unicodeScalars.first {
            case "?": block.prompt.append(rest(line))
            case ":": block.subtext = rest(line)
            case ">": block.addDetail(rest(line))
            case "-": warnings.append(contentsOf: block.addRow(rest(line), line: lineNumber))
            case "_": warnings.append(contentsOf: block.addField(rest(line), line: lineNumber))
            case "%": warnings.append(contentsOf: block.addScale(rest(line), line: lineNumber))
            case "+": block.addChips(rest(line))
            case "=": block.addPrefill(rest(line))
            default:
                if line == "~~~" {
                    literalBuffer = []
                } else {
                    // Sigil-less line: prose appended to the prompt. Never a
                    // crash -- SPEC 3.1 is explicit that a forgotten sigil is
                    // slightly-wrong rendering, not an error.
                    block.prompt.append(line)
                }
            }
        }

        closeAll()
        return AnvilDocument(blocks: blocks, warnings: warnings)
    }

    private static func rest(_ line: String) -> String {
        line.droppingFirstScalar.jsTrimmed
    }

    // MARK: - builder

    private final class Builder {
        let kind: String
        let resolvedKind: AnvilKind?
        let headerLine: Int
        var attributes: [String: AnvilAttribute] = [:]
        /// The notch count, resolved from `steps=` once (SPEC 11).
        private(set) var steps = 5
        /// No id at all, as the reference leaves the note a stray `@end`
        /// becomes: it has no content to derive one from.
        var anonymous = false
        var prompt: [String] = []
        var subtext: String?
        var prose: [String] = []
        var literal: String?
        /// Every content line after the header, for the derived id.
        var body: [String] = []
        var children: [AnvilDocument.Parsed] = []
        private(set) var headerWarnings: [AnvilWarning] = []
        private var options: [AnvilOption] = []
        private var fields: [AnvilDocument.Field] = []
        private var fieldNames = AnvilFirstOfEach(.field)
        private var dialNames = AnvilFirstOfEach(.dial)
        private var rowValues = AnvilFirstOfEach(.row)
        /// The first `-` row read into an option on a kind that draws none,
        /// and the first `_` and `%` row likewise.
        private var undrawnRow: Int?
        private var undrawnField: Int?
        private var undrawnDial: Int?
        /// Repeats, said at close by `repeatWarnings`.
        private var fieldRepeats: [AnvilWarning] = []
        private var dialRepeats: [AnvilWarning] = []
        private var rowRepeats: [AnvilWarning] = []
        private var unpickableValues: Set<AnvilKey> = []
        private var unpickableRows: [AnvilWarning] = []
        private var scales: [AnvilDocument.Scale] = []
        private var tasks: [AnvilDocument.Task] = []
        private var data: [AnvilDatum] = []
        private var domain: AnvilDomain?
        private var edges: [AnvilEdge] = []
        private var rollups: [AnvilRollup?] = []

        /// `header` is the text after the `@`.
        init(header: String, line: Int) {
            headerLine = line
            let (name, attributeText) = AnvilParser.header(header)
            let known = AnvilKind(rawValue: name)
            resolvedKind = known ?? .note
            kind = (known ?? .note).rawValue

            if known != nil {
                attributes = AnvilParser.attributes(attributeText)
            } else {
                // SPEC 11, as the reference: an unknown block becomes a warned
                // NOTE rather than nothing, keeps its header line as written,
                // and reads none of its attributes. Dropping it would be
                // "parsed and then not drawn"; reading them gave a block the
                // author never wrote an id, a live region and a tone of its own.
                headerWarnings.append(AnvilWarning("unknown block \"@\(name.isEmpty ? "?" : name)\"", line: line))
                attributes = ["tone": "warn"]
                prose = ["@" + header]
            }

            // SPEC 11: `steps=` resolves once, here, and is written back, so
            // the dials, the stamp and any renderer hold to one number. A
            // whole number outside 2...11 is clamped to the nearer end;
            // anything else is 5. Both are said. A @scale's only (SPEC 4.8):
            // anywhere else it is neither resolved nor warned about.
            if resolvedKind == .scale, let raw = attributes["steps"]?.said {
                let authored = AnvilParser.wholeNumber(raw)
                steps = authored.map { min(max($0, 2), 11) } ?? 5
                if authored == nil {
                    headerWarnings.append(AnvilWarning("steps=\"\(raw)\" is not a whole number, using \(steps)", line: line))
                } else if authored != steps {
                    headerWarnings.append(AnvilWarning("steps=\"\(raw)\" is out of range 2..11, using \(steps)", line: line))
                }
                attributes["steps"] = .text(String(steps))
            }

            // SPEC 11: `min=` and `max=` on a pick block are read as whole
            // numbers by the stamp and the default= check, so one that is not
            // is not used, and that is said, as `steps=` says it.
            if resolvedKind?.hasPickRows == true {
                for (key, using) in [("min", "1"), ("max", "every row")] {
                    if let raw = attributes[key]?.text, AnvilParser.wholeNumber(raw) == nil {
                        headerWarnings.append(AnvilWarning("\(key)=\"\(raw)\" is not a whole number, using \(using)", line: line))
                    }
                }
            }

            // SPEC 4.14: layout has no identity, because layout cannot be
            // answered. The id is refused rather than honoured, and said when
            // it named something: `id=""` names nothing.
            if resolvedKind?.isContainer == true, let id = attributes.removeValue(forKey: "id"), id == .bare || AnvilParser.authoredID(id) != nil {
                headerWarnings.append(AnvilWarning(
                    "layout has no id: a @grid or @stack is never stamped, voided or targeted", line: line
                ))
            }
        }

        /// A `-` row. What it means depends on the block, so this is where the
        /// box-row rule lives.
        func addRow(_ text: String, line: Int) -> [AnvilWarning] {
            // A `@flow` row is an edge when it carries an arrow. A `- [x] id`
            // row in a flow is a NODE and falls through to the box branch.
            if resolvedKind == .flow, AnvilParser.boxState(text) == nil {
                let (found, selfLoops) = AnvilParser.edges(in: text)
                edges.append(contentsOf: found)
                return selfLoops.map {
                    AnvilWarning("the edge \($0) -> \($0) points at itself, so it is not drawn", line: line)
                }
            }

            // A `@chart` row is a datum, not an option.
            if resolvedKind == .chart {
                let all = AnvilParser.cells(text)
                // SPEC 4.16.4: one cell is a bare series point, `- 42`, and
                // said when it is no number. Dropped here, it was silent.
                guard all.count >= 2 else {
                    let only = all.first ?? ""
                    guard let value = AnvilParser.chartValue(only) else {
                        return [AnvilWarning("\"\(only)\" has no value cell; write \"- \(only) | 42\"", line: line)]
                    }
                    data.append(AnvilDatum(index: data.count, label: "", value: value, raw: only))
                    return []
                }
                let label = all[0]

                // SPEC 4.16.5: `was=` and `better=` are trailing key=value
                // cells, unordered. Read positionally, `was=34` was the note.
                var warnings: [AnvilWarning] = []
                var positional: [String] = []
                var was: Double?
                var wasRaw: String?
                var better: String?
                for cell in all.dropFirst() {
                    guard let (rawKey, rawValue) = cell.splitOnce("=") else { positional.append(cell); continue }
                    let key = rawKey.jsTrimmed.lowercased()
                    let value = rawValue.jsTrimmed
                    switch key {
                    case "was":
                        if let number = AnvilParser.chartValue(value) {
                            was = number
                            wasRaw = value
                        } else {
                            warnings.append(AnvilWarning("\"\(label)\" was=\"\(value)\" is not a number; no change drawn", line: line))
                        }
                    case "better":
                        if let direction = AnvilParser.chartBetter(value) {
                            better = direction
                        } else {
                            warnings.append(AnvilWarning(
                                "\"\(label)\" better=\"\(value)\" is not up or down; the change is drawn without a verdict",
                                line: line
                            ))
                        }
                    default:
                        positional.append(cell)
                    }
                }

                let raw = positional.first ?? ""
                guard let value = AnvilParser.chartValue(raw) else {
                    // SPEC 4.16.2: refused, loudly, and NOT drawn. Drawing it
                    // at zero would be worse -- zero is a claim.
                    return warnings + [AnvilWarning(
                        "\"\(label)\" has no number in its value cell (\"\(raw)\"); row not drawn", line: line
                    )]
                }
                data.append(
                    AnvilDatum(
                        index: data.count, label: label, value: value, raw: raw,
                        note: positional.cell(1),
                        was: was, wasRaw: wasRaw, better: better
                    )
                )
                return warnings
            }

            // `- [ ] ref | Label | meta` -- the box is the state. On a card or
            // board a row with no box is still a task, todo until it says
            // otherwise, as the reference reads it. Read as an option, it was
            // drawn by nothing, and a second `- a` was refused as a repeat.
            let boxed = AnvilParser.boxState(text)
            // SPEC 4.12, as the reference reads it: off a card, a board or a
            // flow the box is ignored, said, and the row is an ordinary option
            // and nothing else. A glyph that names no state is said the same
            // way as on a card, and the box stays part of the option's value.
            if let boxed, resolvedKind?.usesBoxRows != true {
                guard boxed.state != nil else {
                    let said = AnvilWarning("unknown task state \"[\(boxed.glyph)]\", using todo", line: line)
                    return [said] + addOption(text, line: line)
                }
                let said = AnvilWarning("[\(boxed.glyph)] state ignored: only @card and @board have task rows", line: line)
                return [said] + addOption(boxed.rest, line: line)
            }
            let tasked = resolvedKind == .card || resolvedKind == .board
            if let box = boxed ?? (tasked ? (state: AnvilDocument.Task.State.todo, glyph: " ", rest: text) : nil) {
                var warnings: [AnvilWarning] = []
                if boxed == nil {
                    warnings.append(AnvilWarning("task row with no [ ] state, using todo", line: line))
                } else if box.state == nil {
                    warnings.append(AnvilWarning("unknown task state \"[\(box.glyph)]\", using todo", line: line))
                }
                let cells = AnvilParser.cells(box.rest)
                guard let ref = cells.cell(0) else {
                    return warnings + [AnvilWarning("task row with no ref", line: line)]
                }
                let label = cells.cell(1) ?? ref
                let meta = cells.cell(2)

                // SPEC 4.12.1: a count read off the END of the meta cell, and
                // only when it is genuinely separated.
                let (rolled, complaint) = meta.map(AnvilParser.rollup(in:)) ?? (nil, nil)
                rollups.append(rolled)
                if let complaint { warnings.append(AnvilWarning(complaint, line: line)) }

                tasks.append(
                    AnvilDocument.Task(
                        id: ref,
                        state: box.state ?? .todo,
                        ref: ref,
                        label: label,
                        meta: meta,
                        detail: nil
                    )
                )
                // The value is the REF, never the box glyph.
                options.append(
                    AnvilOption(id: ref, title: label, subtitle: meta, side: nil)
                )
                return warnings
            }

            return addOption(text, line: line)
        }

        /// `- value | Label | hint | img= swatch= font= sample=`, the row
        /// everywhere a `-` is not a task, a datum or a flow row.
        private func addOption(_ text: String, line: Int) -> [AnvilWarning] {
            let all = AnvilParser.cells(text)
            // SPEC 4.1: `- !value` is a destructive row. The `!` is read off
            // the value cell, after the box test, as the reference reads it:
            // `- ![x] a` is the destructive value `[x] a`, never a boxed row,
            // and a task, datum or flow row has no `!` form at all.
            var value = all.cell(0) ?? ""
            let destructive = value.starts(withScalar: "!")
            if destructive { value = value.droppingFirstScalar.jsTrimmed }
            guard !value.isEmpty else { return [AnvilWarning("option row with no value", line: line)] }
            if isUnpickable(value, line: line) || isRepeat(value, line: line) { return [] }

            // `- value | Label | hint | img= swatch= font= sample=`. The
            // key=value cells are unordered and never positional: read as the
            // fourth cell, `swatch=#111,#fff` was drawn at the human as text.
            let (cells, attributes) = AnvilParser.optionCells(all.dropFirst())

            // With one cell, or an empty label cell, the value IS the label.
            options.append(
                AnvilOption(
                    id: value,
                    title: cells.cell(0) ?? value,
                    subtitle: cells.cell(1),
                    side: cells.cell(2),
                    destructive: destructive,
                    attributes: attributes
                )
            )
            return []
        }

        /// A row about to be read as an option. Where options are drawn it
        /// answers to its value, and a repeat is dropped (true) and said with
        /// `repeatWarnings`; anywhere else nothing is checked, because a repeat
        /// nobody sees is noise, and the block is marked for `rowWarnings`.
        private func isRepeat(_ value: String, line: Int) -> Bool {
            guard resolvedKind?.drawsOptionRows == true else {
                if undrawnRow == nil { undrawnRow = line }
                return false
            }
            guard let said = rowValues.repeated(value) else { return false }
            rowRepeats += said.map { AnvilWarning($0, line: line) }
            return true
        }

        /// SPEC 4.1: a row whose value holds a comma, where options are drawn,
        /// is dropped (true): a stamp would read it back as two picks. Said
        /// once per value with `repeatWarnings`, before the repeats, as the
        /// reference says it: "only the first is drawn" over a row none of
        /// whose copies is drawn would be false.
        private func isUnpickable(_ value: String, line: Int) -> Bool {
            guard resolvedKind?.drawsOptionRows == true, !AnvilParser.pickableValue(value) else { return false }
            if unpickableValues.insert(AnvilKey(value)).inserted {
                unpickableRows.append(AnvilWarning(
                    "option \"\(value)\" is not drawn: a comma in a value reads as two picks", line: line
                ))
            }
            return true
        }

        /// SPEC 11: every repeated field name, dial name and row value, said
        /// once the block is read and before anything else is said of it,
        /// after the rows' own warnings, as the reference says them. Said
        /// inline, the same block warned in another order.
        func repeatWarnings() -> [AnvilWarning] {
            fieldRepeats + dialRepeats + unpickableRows + rowRepeats
        }

        /// SPEC 11: parsed and drawn by nothing is a silent drop. Said once
        /// per block and sigil, in the reference's order.
        func rowWarnings() -> [AnvilWarning] {
            [(undrawnRow, "-"), (undrawnField, "_"), (undrawnDial, "%")].compactMap { line, sigil in
                line.map { AnvilWarning("\(sigil) rows are not drawn on @\(kind)", line: $0) }
            }
        }

        /// `>` is prose, or the DETAIL of the task row above it.
        func addDetail(_ body: String) {
            if let last = tasks.popLast() {
                tasks.append(
                    AnvilDocument.Task(
                        id: last.id, state: last.state, ref: last.ref,
                        label: last.label, meta: last.meta,
                        detail: [last.detail, body].compactMap { $0 }.joined(separator: " ")
                    )
                )
            } else {
                prose.append(body)
            }
        }

        /// `+ chip | chip | chip`. Kept as attributes so nothing is parsed and
        /// then silently dropped.
        func addChips(_ body: String) {
            let cells = AnvilParser.cells(body).filter { !$0.isEmpty }
            guard !cells.isEmpty else { return }
            attributes["chips"] = .text(cells.joined(separator: "|"))
        }

        /// `= field=value`, an `@example` prefill.
        func addPrefill(_ body: String) {
            guard let (key, value) = body.splitOnce("=") else { return }
            attributes["prefill.\(key.jsTrimmed)"] = .text(value.jsTrimmed)
        }

        func addField(_ body: String, line: Int) -> [AnvilWarning] {
            let all = AnvilParser.cells(body)
            var name = all.cell(0) ?? ""
            // `endsWith('*')` and `slice(0, -1).trim()`, by scalar and with
            // JavaScript's trim: `.whitespaces` kept a U+FEFF before the `*`.
            let required = name.unicodeScalars.last == "*"
            if required { name = String(name.unicodeScalars.dropLast()).jsTrimmed }
            guard !name.isEmpty else { return [AnvilWarning("field row with no name", line: line)] }

            // Checked for repeats only where fields are drawn: "only the first
            // is drawn" over fields none of which is drawn is false. The repeat
            // is dropped before its type and checks are read: what is wrong
            // with a field nobody sees is not warned about.
            if resolvedKind?.drawsFieldRows == true {
                if let repeated = fieldNames.repeated(name) {
                    fieldRepeats += repeated.map { AnvilWarning($0, line: line) }
                    return []
                }
            } else if undrawnField == nil {
                undrawnField = line
            }

            // SPEC 4.3.1: `min=` `max=` `pattern=` `error=` are trailing
            // key=value cells, unordered, like an option row's `img=`. The
            // positional cells are whatever is left.
            var cells: [String] = []
            var checks: [String: String] = [:]
            for cell in all.dropFirst() {
                if let (key, value) = cell.splitOnce("="), AnvilChecks.keys.contains(key.jsTrimmed.lowercased()) {
                    checks[key.jsTrimmed.lowercased()] = AnvilParser.unquote(value)
                    continue
                }
                cells.append(cell)
            }

            // SPEC 4.3: a type outside the closed set falls back to `text` AND
            // says so. Silently rendering a text box for `emial` would hide a
            // typo the author can still fix.
            let raw = cells.cell(0) ?? "text"
            let (type, fellBack) = AnvilFieldType.resolve(raw)
            let (settled, complaints) = AnvilChecks.settle(
                name: name, type: type, required: required, raw: checks, line: line
            )

            let warnings = (fellBack ? [AnvilWarning("unknown field type \"\(raw)\", using text", line: line)] : [])
                + complaints

            let label = cells.cell(1)
            fields.append(
                AnvilDocument.Field(
                    id: name,
                    name: name,
                    type: type.rawValue,
                    required: required,
                    hint: label,
                    label: label ?? AnvilParser.titleCase(name),
                    placeholder: cells.cell(2),
                    checks: settled
                )
            )
            return warnings
        }

        func addScale(_ body: String, line: Int) -> [AnvilWarning] {
            let cells = AnvilParser.cells(body)
            // Like the reference: a dial needs a name, and a missing pole is
            // `Less` / `More` rather than a row dropped without a word.
            guard let name = cells.cell(0) else { return [AnvilWarning("scale row with no name", line: line)] }

            // A stamp names a dial by its name: a second `x` was drawn and
            // stamped too, with the first one's setting lost. Only where dials
            // are drawn, as for fields. The repeat is dropped before its
            // default is read: a default nobody sees is not warned about.
            if resolvedKind?.drawsDialRows == true {
                if let repeated = dialNames.repeated(name) {
                    dialRepeats += repeated.map { AnvilWarning($0, line: line) }
                    return []
                }
            } else if undrawnDial == nil {
                undrawnDial = line
            }

            // SPEC 4.8, 11: the knob stays on its track. No default is the
            // middle notch. A default outside 1...steps is clamped to the
            // nearer end, and one that is not a whole number is the middle
            // notch, both said. Held to the RESOLVED steps: against the raw
            // `steps=20` a default of 15 passed while the stamp said 11.
            let middle = (steps + 1) / 2
            var warnings: [AnvilWarning] = []
            var value = middle
            if let raw = cells.cell(3) {
                if let authored = AnvilParser.wholeNumber(raw) {
                    value = min(max(authored, 1), steps)
                    if authored != value {
                        warnings.append(AnvilWarning(
                            "dial \"\(name)\" default \(raw) is out of range 1..\(steps), using \(value)", line: line
                        ))
                    }
                } else {
                    warnings.append(AnvilWarning(
                        "dial \"\(name)\" default \"\(raw)\" is not a whole number, using \(value)", line: line
                    ))
                }
            }

            scales.append(
                AnvilDocument.Scale(
                    id: name,
                    name: name,
                    low: cells.cell(1) ?? "Less",
                    high: cells.cell(2) ?? "More",
                    value: value
                )
            )
            return warnings
        }

        /// Resolves `@chart` data and range. Called once, at close, because
        /// `values=` can only be judged against the rows once they are all in.
        func finishChart(line: Int?) -> [AnvilWarning] {
            guard resolvedKind == .chart else { return [] }
            var warnings: [AnvilWarning] = []

            // SPEC 4.16.4: the rows ARE the data, so `values=` is sugar for
            // when there are none. With rows present it is a second source of
            // truth, and the rows win.
            if let sugar = attributes["values"]?.text {
                if data.isEmpty {
                    for raw in sugar.jsSplit(",").map(\.jsTrimmed) where !raw.isEmpty {
                        // SPEC 11: an entry that is no number is said, never
                        // skipped in silence.
                        guard let value = AnvilParser.chartValue(raw) else {
                            warnings.append(AnvilWarning("values= entry \"\(raw)\" is not a number; skipped", line: line))
                            continue
                        }
                        // No label: a values= series has none, and inventing an ordinal
                        // would be drawing something that is not there.
                        data.append(AnvilDatum(index: data.count, label: "", value: value, raw: raw))
                    }
                } else {
                    warnings.append(AnvilWarning(
                        "values= is ignored when the block has - rows; the rows are the data", line: line
                    ))
                }
            }

            let (resolved, domainWarnings) = AnvilDomain.resolve(
                values: data.map(\.value),
                goal: attributes["goal"]?.text.flatMap(AnvilParser.chartValue),
                min: attributes["min"]?.text.flatMap { raw in AnvilParser.chartValue(raw).map { ($0, raw) } },
                max: attributes["max"]?.text.flatMap { raw in AnvilParser.chartValue(raw).map { ($0, raw) } },
                line: line
            )
            domain = resolved

            // SPEC 4.16.5: a stat has no scale, so min/max/goal draw nothing
            // and the clip warnings do not apply; every other mode has nowhere
            // to print a change. Parsed and then not drawn, in both directions.
            if attributes["render"]?.text?.lowercased() == "stat" {
                let inert = ["min", "max", "goal"].filter { attributes[$0] != nil }
                if !inert.isEmpty {
                    warnings.append(AnvilWarning(
                        inert.map { "\($0)=" }.joined(separator: ", ") + " draw nothing on render=stat; a number has no scale",
                        line: line
                    ))
                }
            } else {
                warnings.append(contentsOf: domainWarnings)
                if data.contains(where: { $0.was != nil }) || attributes["better"] != nil {
                    warnings.append(AnvilWarning("was= and better= are only drawn by render=stat", line: line))
                }
            }
            if let better = attributes["better"], AnvilParser.chartBetter(better.text ?? "") == nil {
                warnings.append(AnvilWarning(
                    "better=\"\(better.said)\" is not up or down; changes are drawn without a verdict",
                    line: line
                ))
            }
            return warnings
        }

        /// SPEC 4.17.4: past the cap the diagram is truncated, and it counts
        /// what it dropped. Parsed and then not drawn is a bug -- `+N more`
        /// exists so the drop is visible rather than silent.
        func flowWarnings(line: Int?) -> [AnvilWarning] {
            guard resolvedKind == .flow else { return [] }
            // A Set: a scan of the names seen per name is quadratic.
            var seen = Set<AnvilKey>()
            for edge in edges {
                seen.insert(AnvilKey(edge.from))
                seen.insert(AnvilKey(edge.to))
            }
            let over = seen.count - AnvilParser.flowNodeCap
            guard over > 0 else { return [] }
            return [
                AnvilWarning(
                    "the diagram is past the \(AnvilParser.flowNodeCap) node cap; "
                        + "\(over) more \(over == 1 ? "node is" : "nodes are") not drawn",
                    line: line
                ),
            ]
        }

        /// Counted off the rows, never authored. A child with its own rollup
        /// contributes that rollup; a plain row contributes one.
        var progress: AnvilProgress? {
            guard resolvedKind == .card || resolvedKind == .board, !tasks.isEmpty else { return nil }
            var done = 0
            var total = 0
            for (index, task) in tasks.enumerated() {
                if index < rollups.count, let rollup = rollups[index] {
                    done += rollup.done
                    total += rollup.total
                } else {
                    done += task.state == .done ? 1 : 0
                    total += 1
                }
            }
            return AnvilProgress(done: done, total: total)
        }

        /// SPEC 4.12.1: `status=` exists because a card can be blocked at any
        /// progress, which the rows cannot know. But `status=done` above two
        /// open subtasks is a hand-typed claim the rows contradict, so the
        /// count wins.
        func statusWarnings(line: Int?) -> [AnvilWarning] {
            guard let claimed = attributes["status"]?.text, let counted = progress else { return [] }
            let impliedDone = counted.total > 0 && counted.done == counted.total
            guard claimed == "done", !impliedDone else { return [] }
            return [
                AnvilWarning(
                    "status=\"done\" contradicts \(counted.done)/\(counted.total); using \"todo\"",
                    line: line
                ),
            ]
        }

        func build() -> AnvilDocument.Parsed {
            // A container has no identity at all -- not a derived one either,
            // because there is nothing to answer.
            let container = resolvedKind?.isContainer == true
            // Authored only as text left once trimmed (SPEC 11): a bare `id`,
            // `id=` and `id=" "` name none.
            let authored = AnvilParser.authoredID(attributes["id"])
            return AnvilDocument.Parsed(
                id: container || anonymous ? "" : authored ?? AnvilParser.deriveID(kind: kind, body: body),
                derivedId: !container && authored == nil,
                kind: kind,
                attributes: attributes,
                prompt: prompt.joined(separator: " "),
                subtext: subtext,
                options: options,
                fields: fields,
                scales: scales,
                tasks: tasks,
                data: data,
                domain: domain,
                edges: edges,
                progress: progress,
                rollups: rollups,
                prose: prose,
                literal: literal,
                children: children,
                recommended: recommendation.value,
                defaulted: defaults.kept
            )
        }

        /// SPEC 4.1.1: `recommend=` marks one row the human can pick, or
        /// nothing. On a card that means an OPEN row, because only `[ ]` rows
        /// are pickable (SPEC 4.12.4).
        var recommendation: (value: String?, problem: String?) {
            guard let raw = attributes["recommend"] else { return (nil, nil) }
            guard let kind = resolvedKind, [.choice, .gallery, .card].contains(kind) else {
                return (nil, "recommend= has nothing to mark on @\(kind); "
                    + "only @choice, @gallery and an asking @card have rows to pick")
            }
            let want = (raw.text ?? "").jsTrimmed
            guard !want.isEmpty else { return (nil, "recommend= names no option; nothing is marked") }

            if kind == .card {
                guard !(attributes["ask"]?.text ?? "").isEmpty else {
                    return (nil, "recommend= needs ask=; a record has nothing to recommend")
                }
                guard let row = tasks.first(where: { $0.ref.isExactly(want) }) else {
                    return (nil, "recommend=\"\(want)\" names no row; nothing is marked")
                }
                guard row.state == .todo else {
                    return (nil, "recommend=\"\(want)\" is a \(row.state.rawValue) row "
                        + "and only open rows can be picked; nothing is marked")
                }
                return (want, nil)
            }

            return options.contains { $0.id.isExactly(want) }
                ? (want, nil)
                : (nil, "recommend=\"\(want)\" names no option; nothing is marked")
        }

        func recommendWarnings(line: Int?) -> [AnvilWarning] {
            recommendation.problem.map { [AnvilWarning($0, line: line)] } ?? []
        }

        /// SPEC 4.1.3: a box may arrive checked only where a submit button
        /// stands between the default and the stamp -- `select=many` rows and
        /// bool switches. Never a destructive row, never a required switch
        /// (that is consent), and never a set the block's own `min=`/`max=`
        /// would refuse, because "accepted" must be submittable untouched.
        var defaults: (kept: [String], problems: [String]) {
            guard let raw = attributes["default"] else { return ([], []) }
            // Every lookup below goes through an index built once: the names,
            // the rows and the fields are all the agent's length, and a scan
            // per name is quadratic in it.
            var names: [String] = []
            var named: Set<AnvilKey> = []
            for part in (raw.text ?? "").jsSplit(",") {
                let name = part.jsTrimmed
                if !name.isEmpty, named.insert(AnvilKey(name)).inserted { names.append(name) }
            }

            if resolvedKind == .input {
                guard !names.isEmpty else { return ([], ["default= names no field; nothing is switched on"]) }
                let byName = Dictionary(fields.map { (AnvilKey($0.name), $0) }, uniquingKeysWith: { first, _ in first })
                var kept: Set<AnvilKey> = []
                var problems: [String] = []
                for name in names {
                    guard let field = byName[AnvilKey(name)] else {
                        problems.append("default=\"\(name)\" names no field; it is not switched on")
                        continue
                    }
                    if field.fieldType != .bool {
                        problems.append("default=\"\(name)\" is a \(field.fieldType.rawValue) field; only a bool switch can arrive on")
                    } else if field.required {
                        problems.append("default=\"\(name)\" is a required switch, which is consent; consent is never pre-checked")
                    } else {
                        kept.insert(AnvilKey(name))
                    }
                }
                return (fields.map(\.name).filter { kept.contains(AnvilKey($0)) }, problems)
            }

            guard let kind = resolvedKind, [.choice, .gallery].contains(kind) else {
                return ([], ["default= has nothing to pre-check on @\(kind); "
                    + "only select=many rows and bool fields in @input can arrive checked"])
            }
            guard attributes["select"] == "many" else {
                return ([], ["default= needs select=many: a single-select stamps on the click, "
                    + "so a pre-picked row would be the agent answering its own question; nothing is pre-checked"])
            }
            guard !names.isEmpty else { return ([], ["default= names no option; nothing is pre-checked"]) }

            let byId = Dictionary(options.map { (AnvilKey($0.id), $0) }, uniquingKeysWith: { first, _ in first })
            var kept: Set<AnvilKey> = []
            var problems: [String] = []
            for name in names {
                guard let row = byId[AnvilKey(name)] else {
                    problems.append("default=\"\(name)\" names no option; it is not pre-checked")
                    continue
                }
                if row.destructive {
                    problems.append("default=\"\(name)\" is a destructive row; a destructive row is never pre-checked")
                } else {
                    kept.insert(AnvilKey(name))
                }
            }
            guard !kept.isEmpty else { return ([], problems) }

            let min = attributes["min"]?.text.flatMap(AnvilParser.wholeNumber) ?? 1
            let max = attributes["max"]?.text.flatMap(AnvilParser.wholeNumber) ?? options.count
            if kept.count < min || kept.count > max {
                let bound = kept.count > max ? "max=\(max)" : "min=\(min)"
                problems.append("default= checks \(kept.count) row\(kept.count == 1 ? "" : "s") and \(bound) refuses that; "
                    + "defaults the submit button would refuse cannot be accepted, so nothing is pre-checked")
                return ([], problems)
            }
            // Row order: the stamp's values= is in row order, and "accepted"
            // compares the two.
            return (options.map(\.id).filter { kept.contains(AnvilKey($0)) }, problems)
        }

        func defaultWarnings(line: Int?) -> [AnvilWarning] {
            defaults.problems.map { AnvilWarning($0, line: line) }
        }

        /// SPEC 4.1.2: everything wrong with a `query=`.
        func liveWarnings(line: Int?) -> [AnvilWarning] {
            AnvilLiveRules.problems(kind: kind, attributes: attributes, hasRows: !options.isEmpty, line: line)
        }
    }

    /// Reads a `[ ]` / `[x]` / `[~]` / `[!]` box off the front of a row.
    /// `state` is nil for a glyph SPEC 4.12 names no state for, which the row
    /// reads as todo with a warning.
    static func boxState(_ text: String) -> (state: AnvilDocument.Task.State?, glyph: String, rest: String)? {
        // Scalars, as the reference's `^\[([^\]]?)\]` reads: `[x]` with a
        // combining mark on the `]` is still a box, the mark the rest.
        let s = text.unicodeScalars
        guard s.first == "[" else { return nil }
        let afterBracket = s.dropFirst()
        guard let close = afterBracket.firstIndex(of: "]") else { return nil }
        let inside = String(afterBracket[afterBracket.startIndex ..< close])
        // One UTF-16 unit, or none for `[]`, as the reference's box pattern
        // counts: `[😀]` is no box there, so it is none here.
        guard inside.utf16.count <= 1 else { return nil }
        let rest = String(afterBracket[afterBracket.index(after: close)...]).jsTrimmed
        return (AnvilDocument.Task.State(known: inside.first), inside, rest)
    }

    /// The id an author wrote, or nil for none (SPEC 11). `id=`, a bare `id`
    /// and an id that is empty once trimmed (`id=" "`) name nothing:
    /// `block=" "` was a stamp no reader could tell from one with no id. Nor
    /// does an id holding a C0 control or DEL, a tab included: the stamp
    /// writes most of them U+FFFD (SPEC 6.2), so `id=a\u{1}b` stamped
    /// `block="a\u{FFFD}b"`, and a host matching answered ids never found the
    /// block and asked it again.
    static func authoredID(_ attribute: AnvilAttribute?) -> String? {
        attribute?.text.flatMap { id in
            id.jsTrimmed.isEmpty || id.unicodeScalars.contains { $0.value < 0x20 || $0.value == 0x7F } ? nil : id
        }
    }

    /// A whole number as SPEC 11 reads one, the reference's `wholeNumber`: an
    /// optional sign and ASCII digits, nothing else. Past Int's range it
    /// saturates, so a huge one still clamps rather than reading as no number.
    static func wholeNumber(_ raw: String) -> Int? {
        let signed = raw.hasPrefix("-") || raw.hasPrefix("+")
        let digits = signed ? raw.dropFirst() : Substring(raw)
        guard !digits.isEmpty, digits.allSatisfy({ $0.isASCII && $0.isNumber }) else { return nil }
        return Int(raw) ?? (raw.hasPrefix("-") ? Int.min : Int.max)
    }

    /// Splits a header on whitespace, keeping `key="quoted value"` together.
    /// `kind attributes`, the text after a header's `@`, read as the
    /// reference reads it (`/^@(\w+)\s*(.*)$/`): the kind is the run of
    /// ASCII letters, digits and `_` straight after the `@`, lowercased, so
    /// `@Choice` is a @choice and `@END` closes a container. With no such run
    /// (`@`, `@ choice`) the header names no kind, `""`.
    static func header(_ text: String) -> (kind: String, attributes: String) {
        let scalars = text.unicodeScalars
        let end = scalars.firstIndex { !AnvilPattern.CharSet.word.contains($0.value) } ?? scalars.endIndex
        guard end > scalars.startIndex else { return ("", "") }
        let rest = scalars[end...].drop(while: { AnvilPattern.CharSet.space.contains($0.value) })
        return (String(scalars[..<end]).lowercased(), String(rest))
    }

    /// A known block's attributes, read left to right as the reference's
    /// pattern reads them (`ATTR` in parse.ts):
    ///
    /// - a key is an ASCII letter or `_`, then letters, digits, `_` and `-`;
    ///   anything that cannot start one is skipped, so `-live=x` is `live`;
    /// - its value is `"double quoted"`, `'single quoted'`, or the run of
    ///   non-space after the `=`, a quote that never closes included;
    /// - a bare `key`, or `key=` with nothing after it, is `.bare`, and only
    ///   `key=""` is the empty string;
    /// - a key written twice keeps the later value.
    ///
    /// Not split on spaces: a tab separates too, and `alt="a b"desc=c` is two.
    static func attributes(_ text: String) -> [String: AnvilAttribute] {
        let s = text.unicodeScalars
        let isSpace = { (c: Unicode.Scalar) in AnvilPattern.CharSet.space.contains(c.value) }
        let isWord = { (c: Unicode.Scalar) in AnvilPattern.CharSet.word.contains(c.value) }
        let startsKey = { (c: Unicode.Scalar) in c == "_" || (isWord(c) && !("0" ... "9").contains(c)) }

        /// `q…q` from `at`: the text between and the index after, or nil.
        func quoted(_ at: String.UnicodeScalarView.Index, by q: Unicode.Scalar) -> (String, String.UnicodeScalarView.Index)? {
            guard at < s.endIndex, s[at] == q else { return nil }
            let open = s.index(after: at)
            guard let close = s[open...].firstIndex(of: q) else { return nil }
            return (String(s[open ..< close]), s.index(after: close))
        }

        var attributes: [String: AnvilAttribute] = [:]
        var i = s.startIndex
        while i < s.endIndex {
            guard startsKey(s[i]) else { i = s.index(after: i); continue }
            let keyEnd = s[i...].firstIndex { !isWord($0) && $0 != "-" } ?? s.endIndex
            let key = String(s[i ..< keyEnd])
            i = keyEnd
            var value = AnvilAttribute.bare
            if i < s.endIndex, s[i] == "=" {
                let at = s.index(after: i)
                if let (inner, next) = quoted(at, by: "\"") ?? quoted(at, by: "'") {
                    value = .text(inner)
                    i = next
                } else if at < s.endIndex, !isSpace(s[at]) {
                    let end = s[at...].firstIndex(where: isSpace) ?? s.endIndex
                    value = .text(String(s[at ..< end]))
                    i = end
                }
            }
            attributes[key] = value
        }
        return attributes
    }

    /// `"x"` -> `x`, only when the quotes are a matched pair: a pattern may
    /// legitimately end in a `'`.
    static func unquote(_ raw: String) -> String {
        let value = raw.jsTrimmed
        let s = value.unicodeScalars
        guard s.count >= 2, let first = s.first, first == "\"" || first == "'", s.last == first else { return value }
        return String(s.dropFirst().dropLast())
    }

    /// Splits a row on pipes. A literal pipe inside a label is `\|`, and that
    /// is the ONLY escape: every other backslash belongs to the author.
    ///
    /// This used to treat a backslash before anything as an escape and drop
    /// it, which the reference parser never did -- `C:\Users` became
    /// `C:Users`, and a `pattern=\d{10}` (SPEC 4.3.1) became `d{10}`, a check
    /// that refuses every phone number it was written to accept.
    ///
    /// Scalar by scalar and trimmed as JavaScript trims, as the reference
    /// splits: read as Characters, `|` with a combining mark on it split
    /// nothing.
    static func cells(_ body: String) -> [String] {
        var cells: [String] = []
        var cell = String.UnicodeScalarView()
        var pending = false
        for scalar in body.unicodeScalars {
            if pending {
                pending = false
                if scalar == "|" { cell.append("|"); continue }
                cell.append("\\")
            }
            if scalar == "\\" { pending = true; continue }
            if scalar == "|" { cells.append(String(cell).jsTrimmed); cell = String.UnicodeScalarView(); continue }
            cell.append(scalar)
        }
        if pending { cell.append("\\") }
        cells.append(String(cell).jsTrimmed)
        // Every column, empty ones included (SPEC 3.2). Filtering the empties
        // out shifted the row left: `- a | | a hint` drew the hint as the
        // label. A caller reads an empty cell as absent with `cell(_:)`.
        return cells
    }
}

extension [String] {
    /// The cell at `index`, or nil when the row is shorter or the cell is
    /// empty. An empty cell keeps its column and means "not given" (SPEC 3.2).
    func cell(_ index: Int) -> String? {
        indices.contains(index) && !self[index].isEmpty ? self[index] : nil
    }
}
