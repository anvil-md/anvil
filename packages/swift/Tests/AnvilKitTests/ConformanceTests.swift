import Foundation
import Testing

@testable import AnvilKit

/// The Swift implementation, held to the corpus.
///
/// The corpus tests the LANGUAGE, not this codebase, so a failure here names a
/// section of SPEC.md rather than a line of Swift.
///
/// Every case gets three things whether it declares them or not:
///   1. the declared expectations;
///   2. no throw on the source;
///   3. no throw on EVERY PREFIX of the source.
///
/// (3) is the one that matters most for a Swift port and is also the one it
/// gets closest to for free: `AnvilParser.parse` has no throwing path at all,
/// which is the totality rule from CLAUDE.md enforced by the type system rather
/// than by discipline.
@Suite("ANVIL conformance")
struct ConformanceTests {
    @Test("the corpus loaded, so a zero-case pass is impossible")
    func corpusIsPresent() {
        #expect(Corpus.cases.count == 277,"found \(Corpus.cases.count) cases at \(Corpus.repositoryRoot.path)")
    }

    /// Prints the score. A conformance suite that can be filtered without
    /// saying so is a conformance suite that can be gamed.
    @Test("how much of the corpus this implementation is actually held to")
    func documentModelCoverageIsVisible() {
        let total = Corpus.cases.count
        let withBlocks = Corpus.casesWithBlocks.count
        let kinds = Set(Corpus.cases.compactMap { $0.expect.blocks?.first?.kind }).sorted()
        print("""
        corpus: \(total) cases
          \(withBlocks) pin the block model and are asserted here
          \(Corpus.casesWithLayout.count) pin layout (top-level kinds, tree, depth) and are asserted here
          \(Corpus.casesWithWarnings.count) require a warning and \(Corpus.casesWithExactWarnings.count) pin the exact list, all asserted here
          \(Corpus.casesWithStamp.count) stamp an answer or pin its refusal, and are asserted here
          \(Corpus.casesWithRead.count) read stamp tags back out of a turn, and are asserted here
          \(total - withBlocks) pin no block model (warnings, layout, stamps or html only)
          kinds present: \(kinds.joined(separator: " "))
        """)
        #expect(withBlocks > 0)
    }

    /// Totality. This should pass TODAY, across every case, even where the
    /// parser does not yet understand the block -- because not understanding
    /// something is not permission to crash on it.
    @Test("the parser survives every prefix of every case", arguments: Corpus.cases)
    func isTotal(_ testCase: Corpus.Case) {
        for prefix in Corpus.prefixes(of: testCase.source) {
            let document = AnvilParser.parse(prefix)
            // Reaching here at all is the assertion: parse cannot throw, so the
            // failure mode being guarded against is a crash, not an error.
            _ = document.blocks.count
        }
    }

    /// The document model.
    ///
    /// A case that pins `warnings` or `tree` and nothing else is not this
    /// test's business, so those are filtered out of the arguments rather than
    /// failed. `documentModelCoverageIsVisible` prints how many that leaves, so
    /// the filtering cannot quietly shrink the suite.
    @Test("the parsed blocks match the corpus", arguments: Corpus.casesWithBlocks)
    func matchesDocumentModel(_ testCase: Corpus.Case) throws {
        let expected = try #require(testCase.expect.blocks)
        let actual = AnvilParser.parse(testCase.source).blocks

        #expect(
            actual.count == expected.count,
            "\(testCase.id) (SPEC \(testCase.spec)): parsed \(actual.count) blocks, corpus expects \(expected.count)"
        )

        for (index, want) in expected.enumerated() {
            guard index < actual.count else { break }
            let got = actual[index]

            if let kind = want.kind {
                #expect(got.kind == kind, "\(testCase.id): block \(index) kind")
            }
            if let id = want.id {
                #expect(got.id == id, "\(testCase.id): block \(index) id")
            }
            // Decoded and never asserted until 2026-09-23, while the id was
            // `attributes["id"] ?? kind`: SPEC 11 broken, corpus green.
            if let derived = want.derivedId {
                #expect(got.derivedId == derived, "\(testCase.id): block \(index) derivedId")
            }
            if let prompt = want.prompt {
                #expect(got.prompt == prompt, "\(testCase.id): block \(index) prompt")
            }
            if let subtext = want.subtext {
                #expect(got.subtext == subtext, "\(testCase.id): block \(index) subtext")
            }
            if let values = want.optionValues {
                #expect(Self.exact(got.options.map(\.id)) == Self.exact(values), "\(testCase.id): block \(index) optionValues")
            }
            if let labels = want.optionLabels {
                #expect(got.options.map(\.title) == labels, "\(testCase.id): block \(index) optionLabels")
            }
            if let danger = want.optionDanger {
                #expect(got.options.map(\.destructive) == danger, "\(testCase.id): block \(index) optionDanger")
            }
            if let recommended = want.recommended {
                #expect((got.recommended ?? "") == recommended, "\(testCase.id): block \(index) recommended")
            }
            if let defaults = want.defaults {
                #expect(Self.exact(got.defaulted) == Self.exact(defaults), "\(testCase.id): block \(index) defaults")
            }
            // Decoded and never asserted until 2026-12-03, while a card row
            // with no box was read as an option and not as a task.
            if let states = want.taskStates {
                #expect(got.tasks.map(\.state.rawValue) == states, "\(testCase.id): block \(index) taskStates")
            }
            if let refs = want.taskRefs {
                #expect(got.tasks.map(\.ref) == refs, "\(testCase.id): block \(index) taskRefs")
            }
            if let labels = want.taskLabels {
                #expect(got.tasks.map(\.label) == labels, "\(testCase.id): block \(index) taskLabels")
            }
            if let labels = want.dataLabels {
                #expect(got.data.map(\.label) == labels, "\(testCase.id): block \(index) dataLabels")
            }
            if let values = want.dataValues {
                #expect(got.data.map(\.value) == values, "\(testCase.id): block \(index) dataValues")
            }
            if let raw = want.dataRaw {
                #expect(got.data.map(\.raw) == raw, "\(testCase.id): block \(index) dataRaw")
            }
            if let deltas = want.dataDeltas {
                let actual = got.deltas
                #expect(actual.count == deltas.count, "\(testCase.id): block \(index) dataDeltas count")
                for (row, (have, need)) in zip(actual, deltas).enumerated() {
                    #expect(have?.diff == need?.diff, "\(testCase.id): row \(row) delta diff")
                    #expect(have?.pct == need?.pct, "\(testCase.id): row \(row) delta pct")
                    #expect(have?.tone.rawValue == need?.tone, "\(testCase.id): row \(row) delta tone")
                }
            }
            if let edges = want.edges {
                #expect(got.edges.map(\.wire) == edges, "\(testCase.id): block \(index) edges")
            }
            if let a11y = want.a11y {
                let have = got.a11y
                if let label = a11y.label { #expect(have.label == label, "\(testCase.id): a11y label") }
                if let text = a11y.description { #expect(have.description == text, "\(testCase.id): a11y description") }
                if let live = a11y.live { #expect(have.live.rawValue == live, "\(testCase.id): a11y live") }
                if let hidden = a11y.hidden { #expect(have.hidden == hidden, "\(testCase.id): a11y hidden") }
            }
            if let alts = want.optionAlts {
                #expect(got.options.map(\.accessibleName) == alts, "\(testCase.id): block \(index) optionAlts")
            }
            if let names = want.dialNames {
                #expect(got.scales.map(\.name) == names, "\(testCase.id): block \(index) dialNames")
            }
            if let values = want.dialValues {
                #expect(got.scales.map(\.value) == values, "\(testCase.id): block \(index) dialValues")
            }
            // The attribute itself: the resolved value is written back, so
            // nothing downstream re-derives a different one (SPEC 4.8).
            if let steps = want.steps {
                #expect(Int(got.attributes["steps"]?.text ?? "5") == steps, "\(testCase.id): block \(index) steps")
            }
            if let types = want.fieldTypes {
                #expect(got.fields.map(\.type) == types, "\(testCase.id): block \(index) fieldTypes")
            }
            for verdict in want.verdicts ?? [] {
                let field = try #require(
                    got.fields.first { $0.name == verdict.field },
                    "\(testCase.id): no field \(verdict.field)"
                )
                let result = field.check(verdict.value)
                #expect(result.isOK == verdict.ok, "\(testCase.id): \(verdict.field)=\"\(verdict.value)\" -> \(result)")
                if let reason = verdict.reason, case let .failed(actual, _) = result {
                    #expect(actual.rawValue == reason, "\(testCase.id): \(verdict.field)=\"\(verdict.value)\" reason")
                }
            }
            if let fn = want.liveFn {
                #expect((got.liveSource?.fn ?? "") == fn, "\(testCase.id): block \(index) liveFn")
            }
            if let args = want.liveArgs {
                #expect((got.liveSource?.args ?? [:]) == args, "\(testCase.id): block \(index) liveArgs")
            }
            for (row, live) in (want.liveRows ?? []).enumerated() {
                let read = AnvilLiveRows(live.result)
                let have = read.options
                if let said = live.warnings {
                    #expect(Self.exact(read.warnings) == Self.exact(said), "\(testCase.id): live rows \(row) warnings \(read.warnings)")
                }
                #expect(have.map(\.id) == live.values, "\(testCase.id): live rows \(row) values")
                if let labels = live.labels { #expect(have.map(\.title) == labels, "\(testCase.id): live rows \(row) labels") }
                if let alts = live.alts { #expect(have.map(\.accessibleName) == alts, "\(testCase.id): live rows \(row) alts") }
            }
            if let domain = want.domain {
                let got = try #require(got.domain, "\(testCase.id): block \(index) has no domain")
                if let floor = domain.floor { #expect(got.floor == floor, "\(testCase.id): domain floor") }
                if let top = domain.top { #expect(got.top == top, "\(testCase.id): domain top") }
                if let zero = domain.zeroPct { #expect(got.zeroPct == zero, "\(testCase.id): domain zeroPct") }
                if let authored = domain.authoredTop {
                    #expect(got.authoredTop == authored, "\(testCase.id): domain authoredTop")
                }
                if let authored = domain.authoredFloor {
                    #expect(got.authoredFloor == authored, "\(testCase.id): domain authoredFloor")
                }
            }
        }
    }

    /// SPEC 4.14: what holds what, read the way the reference runner reads it.
    /// `topLevelKinds` and `tree` are positional over the top level; `maxDepth`
    /// is a ceiling, counting only blocks that hold children.
    ///
    /// Unasserted until 2026-12-03. Meanwhile a flattened container's `@end`
    /// closed its real parent here, a line after a nested `@end` became the
    /// parent's label, and the corpus case written to catch the first stayed
    /// green.
    @Test("containers hold what the corpus says they hold", arguments: Corpus.casesWithLayout)
    func matchesLayout(_ testCase: Corpus.Case) {
        let blocks = AnvilParser.parse(testCase.source).blocks
        if let kinds = testCase.expect.topLevelKinds {
            #expect(blocks.map(\.kind) == kinds, "\(testCase.id) (SPEC \(testCase.spec)): top-level kinds")
        }
        for (index, want) in (testCase.expect.tree ?? []).enumerated() {
            let got = index < blocks.count ? blocks[index] : nil
            #expect(got?.kind == want.kind, "\(testCase.id): tree \(index) kind")
            #expect(got?.children.map(\.id) == want.children, "\(testCase.id): tree \(index) children")
        }
        if let ceiling = testCase.expect.maxDepth {
            #expect(Self.depth(blocks) <= ceiling, "\(testCase.id): nests deeper than \(ceiling)")
        }
    }

    static func depth(_ blocks: [AnvilDocument.Parsed]) -> Int {
        blocks.filter { !$0.children.isEmpty }.map { 1 + depth($0.children) }.max() ?? 0
    }

    /// `warningsContain` names a substring the spec requires to be reported.
    ///
    /// CLAUDE.md rule 3 makes warnings the error channel, not diagnostics: the
    /// parser never throws, so a warning is the ONLY way a malformed fence can
    /// announce itself. A missing warning is therefore a swallowed error.
    @Test("required warnings are reported", arguments: Corpus.casesWithWarnings)
    func reportsWarnings(_ testCase: Corpus.Case) throws {
        let required = try #require(testCase.expect.warningsContain)
        let produced = AnvilParser.parse(testCase.source).warnings.map(\.message)

        for substring in required {
            #expect(
                produced.contains { $0.localizedCaseInsensitiveContains(substring) },
                """
                \(testCase.id) (SPEC \(testCase.spec)): no warning contains "\(substring)"
                produced: \(produced.isEmpty ? "none" : produced.joined(separator: " / "))
                """
            )
        }
    }

    /// `warnings` is exact. Unasserted until 2026-12-03: a case that pins
    /// `warnings: []` passed here whatever AnvilKit complained about.
    @Test("cases that pin the exact warnings get exactly those", arguments: Corpus.casesWithExactWarnings)
    func reportsExactWarnings(_ testCase: Corpus.Case) throws {
        let expected = try #require(testCase.expect.warnings)
        let produced = AnvilParser.parse(testCase.source).warnings.map(\.message)
        #expect(Self.exact(produced) == Self.exact(expected), "\(testCase.id) (SPEC \(testCase.spec)): \(produced)")
    }

    /// Strings as the corpus means them, scalar for scalar. Swift's `==`
    /// holds `é` and `e` + U+0301 equal, so a port that merged the two
    /// passed every comparison that read them.
    static func exact(_ strings: [String]) -> [[Unicode.Scalar]] {
        strings.map { Array($0.unicodeScalars) }
    }

    /// SPEC 6.2: every stamp tag read back out of a turn, scalar for scalar.
    /// A refused tag is absent. Unasserted until 2026-12-03, while AnvilKit
    /// read single quotes, took the first of a key written twice (a forged
    /// `by=` read that way) and folded a multi-line body into one line.
    @Test("stamp tags read back out of a turn as the corpus says", arguments: Corpus.casesWithRead)
    func readsStamps(_ testCase: Corpus.Case) throws {
        let reads = try #require(testCase.expect.read)
        for (n, want) in reads.enumerated() {
            let where_ = "\(testCase.id) read \(n) (SPEC \(testCase.spec))"
            let read = AnvilStamp.read(want.text)
            let got = read.stamps
            #expect(Self.tags(got) == Self.tags(want.tags), "\(where_)\n\(got.map(\.xml))")
            if let prose = want.prose {
                #expect(Array(read.prose.unicodeScalars) == Array(prose.unicodeScalars), "\(where_) prose")
                #expect(read.isOnlyStamps == (prose.isEmpty && !want.tags.isEmpty), "\(where_) only stamps")
            }
        }
    }

    /// A tag as flat scalar lists, so `==` compares what was written rather
    /// than what canonical equivalence calls equal.
    static func tags(_ stamps: [AnvilStamp]) -> [[[Unicode.Scalar]]] {
        stamps.map { stamp in
            var out = exact([stamp.block, stamp.kind, stamp.body])
            out += exact(stamp.attributes.flatMap { ["attr", $0.key, $0.value] })
            for child in stamp.children {
                out += exact([child.text == nil ? "self-closing" : "with text", child.name, child.text ?? ""])
                out += exact(child.attributes.flatMap { ["attr", $0.key, $0.value] })
            }
            return out
        }
    }

    static func tags(_ tags: [Corpus.ReadTag]) -> [[[Unicode.Scalar]]] {
        tags.map { tag in
            var out = exact([tag.block, tag.kind, tag.body])
            out += exact(tag.attrs.flatMap { ["attr"] + $0 })
            for child in tag.children {
                out += exact([child.text == nil ? "self-closing" : "with text", child.name, child.text ?? ""])
                out += exact(child.attrs.flatMap { ["attr"] + $0 })
            }
            return out
        }
    }

    /// SPEC 6.2, 6.5: the stamp an answer writes, byte for byte, or the code
    /// it is refused with. Unasserted until 2026-12-03, while AnvilKit stamped
    /// a pick nobody was offered, two picks on a select=one and a block with
    /// no id, all of which the reference refuses.
    @Test("answers stamp, or are refused, as the corpus says", arguments: Corpus.casesWithStamp)
    func stamps(_ testCase: Corpus.Case) throws {
        let want = try #require(testCase.expect.stamp)
        let where_ = "\(testCase.id) (SPEC \(testCase.spec))"
        let parsed = AnvilParser.parse(testCase.source, partial: testCase.partial == true)
        let block = try #require(parsed.blocks.first, "\(where_): no block to stamp")
        let offer = want.offered.map { offered in
            AnvilLiveOffer(
                fn: offered.fn ?? "",
                rows: offered.rows.map { row in
                    let faces = [("img", row.img), ("swatch", row.swatch?.joined(separator: ",")), ("font", row.font),
                                 ("sample", row.sample), ("alt", row.alt)]
                    return AnvilOption(
                        id: row.value, title: row.label, subtitle: row.hint, destructive: row.danger == true,
                        attributes: Dictionary(uniqueKeysWithValues: faces.compactMap { key, v in v.map { (key, $0) } })
                    )
                }
            )
        }

        let answer: AnvilAnswer
        if let picks = want.answer.picks {
            // Bare values: the stamp writes the row's own label, never the
            // answer's, so a title here would prove nothing.
            let options = picks.map { AnvilOption(id: $0, title: $0) }
            answer = picks.count == 1 && !block.selectMany ? .choice(options[0]) : .choices(options)
        } else if want.answer.fields != nil {
            answer = .input(fields: .init(Corpus.answered(testCase, "fields").map { ($0.name, $0.text ?? "") }))
        } else {
            // `.scale` holds notches as Int, so a fractional one, or 1e300,
            // cannot be handed over at all: the type refuses it before the
            // stamp can. `Int(_:)` trapped on 1e300 and took the run down.
            let dials = Corpus.answered(testCase, "dials").map { ($0.name, $0.number.flatMap { Int(exactly: $0) }) }
            let notches = dials.compactMap { name, notch in notch.map { (name, $0) } }
            guard notches.count == dials.count else {
                #expect(want.refused == "notANotch", "\(where_): a notch no Int holds is notANotch")
                return
            }
            answer = .scale(values: .init(notches))
        }

        do {
            let stamp = try answer.stamp(for: block, offered: offer)
            if let refused = want.refused {
                Issue.record("\(where_): stamped, the corpus expects \(refused)\n\(stamp.xml)")
            } else {
                #expect(Self.exact([stamp.xml]) == Self.exact([want.xml ?? ""]), "\(where_)\n\(stamp.xml)")
            }
        } catch {
            if want.refused == nil {
                Issue.record("\(where_): refused, \(error.code): \(error)")
            } else {
                #expect(error.code == want.refused, "\(where_): \(error)")
            }
        }
    }
}

extension Corpus.Case: CustomTestStringConvertible {
    var testDescription: String { "\(id) (§\(spec))" }
}
