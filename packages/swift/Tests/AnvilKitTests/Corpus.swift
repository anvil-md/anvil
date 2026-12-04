import AnvilKit
import Foundation

/// The conformance corpus, read straight off disk.
///
/// `packages/conformance/corpus.json` is the artefact and it has no TypeScript
/// in it -- the README is explicit that any implementation in any language
/// reads the same file and runs the same assertions. So this reads it rather
/// than vendoring a copy: a vendored corpus is a corpus that can be stale, and
/// a stale oracle is worse than no oracle.
///
/// It is located from `#filePath` rather than bundled as a resource because a
/// SwiftPM resource must live inside its own target directory, and the corpus
/// lives two packages over. Tests only ever run from inside this repo, so the
/// path is always there.
enum Corpus {
    struct Case: Sendable, Decodable {
        let id: String
        let spec: String
        let title: String
        let source: String
        /// The fence is still arriving (SPEC 5): parse with `partial: true`.
        let partial: Bool?
        let expect: Expectation
    }

    /// Only the keys the README calls "about the document model". The `html*`
    /// keys name substrings of the reference renderer's output and are not a
    /// parser's business.
    struct Expectation: Sendable, Decodable {
        var blocks: [BlockExpectation]?
        /// Positional over the top level, like `blocks`.
        var topLevelKinds: [String]?
        /// Positional over the top level: each container's kind and its
        /// children's ids, in order.
        var tree: [TreeExpectation]?
        /// The deepest container nesting the parser may produce.
        var maxDepth: Int?
        var warnings: [String]?
        var warningsContain: [String]?
        /// SPEC 6.2, 6.5: an answer to the first block, and its stamp or refusal.
        var stamp: StampExpectation?
        /// SPEC 6.2: a turn's text (INPUT) and every stamp tag read out of it.
        var read: [ReadExpectation]?
    }

    struct ReadExpectation: Sendable, Decodable {
        var text: String
        var tags: [ReadTag]
        /// The turn with its tags taken out, trimmed as JavaScript trims.
        /// Empty: the turn was only stamps (SPEC 6.3).
        var prose: String?
    }

    /// A tag as read back, unescaped: `block` and `kind` apart, every other
    /// attribute as a `[key, value]` pair in the order written.
    struct ReadTag: Sendable, Decodable {
        struct Child: Sendable, Decodable {
            var name: String
            var attrs: [[String]]
            /// Null for a self-closing element.
            var text: String?
        }

        var block: String
        var kind: String
        var attrs: [[String]]
        var children: [Child]
        var body: String
    }

    /// `answer`, `offered` and the case's `partial` are INPUT, as a host hands
    /// them over; exactly one of `xml` and `refused` is the expectation.
    struct StampExpectation: Sendable, Decodable {
        struct Answer: Sendable, Decodable {
            /// The values picked, in click order.
            var picks: [String]?
            var fields: [String: String]?
            /// Doubles: the corpus holds a notch that is not a whole number,
            /// which `AnvilAnswer.scale` cannot.
            var dials: [String: Double]?
        }

        struct Offered: Sendable, Decodable {
            /// Absent: a host that named no function.
            var fn: String?
            var rows: [Row]
        }

        /// A row as a host hands it over, faces included (SPEC 4.1.2).
        struct Row: Sendable, Decodable {
            var value: String
            var label: String
            var hint: String?
            var img: String?
            /// A list, as the reference's row holds it; AnvilKit joins it.
            var swatch: [String]?
            var font: String?
            var sample: String?
            var alt: String?
            var danger: Bool?
        }

        var answer: Answer
        var offered: Offered?
        /// The whole stamp, byte for byte, with no `at=`, `by=` or own body.
        var xml: String?
        /// A SPEC 6.5 code. Never the sentence.
        var refused: String?
    }

    struct BlockExpectation: Sendable, Decodable {
        var kind: String?
        var id: String?
        var derivedId: Bool?
        var prompt: String?
        var subtext: String?
        var optionValues: [String]?
        var optionLabels: [String]?
        /// SPEC 4.1: whether each row is destructive (`!value`), in row order.
        var optionDanger: [Bool]?
        /// SPEC 4.1.1. `""` means nothing is marked; absent means not asserted.
        var recommended: String?
        /// SPEC 4.1.3. `[]` means nothing arrives checked; absent means not asserted.
        var defaults: [String]?
        var taskStates: [String]?
        var taskRefs: [String]?
        var taskLabels: [String]?
        var dataLabels: [String]?
        var dataValues: [Double]?
        var dataRaw: [String]?
        /// SPEC 4.16.5. `null` for a row with no `was=`.
        var dataDeltas: [Delta?]?
        var domain: Domain?
        var nodeIds: [String]?
        var edges: [String]?
        /// SPEC 9.13: what the block is to assistive technology.
        var a11y: A11y?
        /// SPEC 9.13: each row's accessible name.
        var optionAlts: [String]?
        /// SPEC 4.3: field types after fallback, in row order.
        var fieldTypes: [String]?
        /// SPEC 4.8, 11: dial names in row order, one dial per name.
        var dialNames: [String]?
        /// SPEC 4.8, 11: dial defaults after clamping, a notch from 1 to steps.
        var dialValues: [Int]?
        /// SPEC 4.8, 11: the notch count after `steps=` is resolved.
        var steps: Int?
        /// SPEC 4.3.1: `check` run on a value. `reason` only when given.
        var verdicts: [Verdict]?
        /// SPEC 4.1.2: the function `query=` names. `""` means it calls nothing.
        var liveFn: String?
        var liveArgs: [String: String]?
        /// SPEC 4.1.2: a function's result (the INPUT) and the rows it must become.
        var liveRows: [LiveRows]?
    }

    struct TreeExpectation: Sendable, Decodable {
        var kind: String
        var children: [String]
    }

    struct LiveRows: Sendable, Decodable {
        var result: AnvilJSON
        var values: [String]
        var labels: [String]?
        var alts: [String]?
        /// Exact, in order.
        var warnings: [String]?
    }

    struct A11y: Sendable, Decodable {
        var label: String?
        var description: String?
        var live: String?
        var hidden: Bool?
    }

    struct Verdict: Sendable, Decodable {
        var field: String
        var value: String
        var ok: Bool
        var reason: String?
    }

    /// A stat row's computed change. `pct` is null when `was` is zero.
    struct Delta: Sendable, Decodable {
        var diff: Double
        var pct: Double?
        var tone: String
    }

    /// The range a chart's bars are drawn against, after SPEC 4.16.2 has had
    /// its say.
    struct Domain: Sendable, Decodable {
        var floor: Double?
        var top: Double?
        var zeroPct: Double?
        var authoredTop: Bool?
        var authoredFloor: Bool?
    }

    static let repositoryRoot: URL = {
        // packages/swift/Tests/AnvilKitTests/Corpus.swift -> repo root
        URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent() // AnvilKitTests
            .deletingLastPathComponent() // Tests
            .deletingLastPathComponent() // swift
            .deletingLastPathComponent() // packages
            .deletingLastPathComponent() // root
    }()

    static let cases: [Case] = {
        let url = repositoryRoot.appendingPathComponent("packages/conformance/corpus.json")
        guard let data = try? Data(contentsOf: url) else { return [] }
        // `version` is a NUMBER in corpus.json, not a string. It is not read
        // here, so it is simply not declared -- decoding it as the wrong type
        // silently produced zero cases, and a parameterised test with zero
        // arguments is a green test that proves nothing. That is what
        // `corpusIsPresent` exists to catch.
        struct File: Decodable { let cases: [Case] }
        return (try? JSONDecoder().decode(File.self, from: data))?.cases ?? []
    }()

    /// A stamp case's `fields` or `dials`, every name as written. Decoded by
    /// JSONDecoder they land in a Swift dictionary, whose String keys are
    /// compared canonically, so `é` and `e` + U+0301 came out as one name.
    /// JSONSerialization's NSDictionary keeps both. In scalar order, so a run
    /// does not depend on a hash.
    static func answered(_ testCase: Case, _ key: String) -> [Answered] {
        rawAnswers[testCase.id]?[key] ?? []
    }

    /// One `fields` or `dials` entry: a text for a field, a number for a dial.
    struct Answered: Sendable {
        let name: String
        let text: String?
        let number: Double?
    }

    private static let rawAnswers: [String: [String: [Answered]]] = {
        let url = repositoryRoot.appendingPathComponent("packages/conformance/corpus.json")
        guard let data = try? Data(contentsOf: url),
              let file = try? JSONSerialization.jsonObject(with: data) as? NSDictionary,
              let cases = file["cases"] as? [NSDictionary]
        else { return [:] }
        var out: [String: [String: [Answered]]] = [:]
        for raw in cases {
            let stamp = (raw["expect"] as? NSDictionary)?["stamp"] as? NSDictionary
            guard let id = raw["id"] as? String, let answer = stamp?["answer"] as? NSDictionary else { continue }
            for key in ["fields", "dials"] {
                guard let pairs = answer[key] as? NSDictionary else { continue }
                out[id, default: [:]][key] = pairs
                    .map { Answered(name: $0.key as? String ?? "", text: $0.value as? String, number: ($0.value as? NSNumber)?.doubleValue) }
                    .sorted { $0.name.unicodeScalars.lexicographicallyPrecedes($1.name.unicodeScalars) }
            }
        }
        return out
    }()

    /// The cases that pin the block model. The rest pin `warnings`, layout or
    /// renderer output and are asserted elsewhere or not at all.
    static let casesWithBlocks: [Case] = cases.filter { $0.expect.blocks != nil }

    /// The cases that pin what holds what: `topLevelKinds`, `tree`, `maxDepth`.
    static let casesWithLayout: [Case] = cases.filter {
        $0.expect.topLevelKinds != nil || $0.expect.tree != nil || $0.expect.maxDepth != nil
    }

    /// The cases that require a specific warning to be reported.
    static let casesWithWarnings: [Case] = cases.filter {
        !($0.expect.warningsContain ?? []).isEmpty
    }

    /// The cases that pin the exact warnings, which today means none at all.
    static let casesWithExactWarnings: [Case] = cases.filter { $0.expect.warnings != nil }

    /// The cases that stamp an answer, or pin why it is refused.
    static let casesWithStamp: [Case] = cases.filter { $0.expect.stamp != nil }

    /// The cases that read stamp tags back out of a turn.
    static let casesWithRead: [Case] = cases.filter { $0.expect.read != nil }

    /// Every prefix of a source, which the corpus requires the parser to
    /// survive. A fence arrives from a model token by token, so a prefix is a
    /// real input, not a synthetic one.
    static func prefixes(of source: String) -> [String] {
        let characters = Array(source)
        return (0 ... characters.count).map { String(characters[0 ..< $0]) }
    }
}
