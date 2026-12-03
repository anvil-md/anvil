import Foundation
import Testing

@testable import AnvilKit

/// Bounded work over agent-sized lists, the Swift side of the reference's
/// repo-level `test/cost.ts`.
///
/// A Swift struct's property has no getter to count reads through, so these
/// time a hostile input against an ordinary one of the same size and shape,
/// differing only in the feature that set off a scan per item, on the same
/// machine in the same run. Best of three on the thread's CPU clock, the two
/// sides interleaved so a pause lands on both rather than on whichever ran
/// second. Below a millisecond the timer is what gets measured, so that is
/// the floor. Every hostile input below cost the quadratic code well past
/// the margin.
enum Cost {
    /// How many times the ordinary input's cost a hostile one may take.
    static let margin = 10.0

    /// The hostile run's cost over the ordinary run's.
    static func ratio(hostile: () throws -> Void, ordinary: () throws -> Void) rethrows -> Double {
        // The calling thread's CPU clock, not the wall clock: Swift Testing
        // runs suites in parallel, and the wall clock measured a linear parse
        // at 14x while the corpus's prefix runs held the cores.
        func time(_ run: () throws -> Void) rethrows -> Double {
            var start = timespec()
            var end = timespec()
            clock_gettime(CLOCK_THREAD_CPUTIME_ID, &start)
            try run()
            clock_gettime(CLOCK_THREAD_CPUTIME_ID, &end)
            return Double(end.tv_sec - start.tv_sec) * 1000 + Double(end.tv_nsec - start.tv_nsec) / 1e6
        }
        var bestHostile = Double.infinity
        var bestOrdinary = Double.infinity
        for _ in 0..<3 {
            bestHostile = min(bestHostile, try time(hostile))
            bestOrdinary = min(bestOrdinary, try time(ordinary))
        }
        return bestHostile / max(bestOrdinary, 1)
    }
}

@Suite("Agent-sized lists are walked once")
struct LinearCostTests {
    static let n = 2000
    static let names = (0..<n).map { "v\($0)" }

    /// The same fence with `default=` or with an inert attribute of the same
    /// text: the only difference is whether each name is looked up.
    static func fence(_ head: String, attribute: String, row: (String) -> String) -> (hostile: String, ordinary: String) {
        let list = names.joined(separator: ",")
        let rows = names.map(row).joined(separator: "\n")
        return ("\(head) default=\(list)\n\(rows)", "\(head) \(attribute)=\(list)\n\(rows)")
    }

    @Test("SPEC 4.1.3: default= is matched against the rows and the fields in one pass")
    func defaultsAreIndexed() {
        let choice = Self.fence("@choice id=c select=many max=\(Self.n)", attribute: "note") { "- \($0) | V" }
        let input = Self.fence("@input id=i", attribute: "note") { "_ \($0) | bool | V" }
        for (shape, sources) in [("choice", choice), ("input", input)] {
            #expect(AnvilParser.parse(sources.hostile).blocks.first?.defaulted == Self.names, "\(shape)")
            let ratio = Cost.ratio(
                hostile: { _ = AnvilParser.parse(sources.hostile) },
                ordinary: { _ = AnvilParser.parse(sources.ordinary) }
            )
            #expect(ratio < Cost.margin, "\(shape): \(ratio)")
        }
    }

    @Test("SPEC 4.1.3: the verdict matches the defaults against the rows shown in one pass")
    func verdictIsIndexed() throws {
        let rows = Self.names.map { "- \($0) | V" }.joined(separator: "\n")
        let preset = try #require(AnvilParser.parse("@choice id=c select=many max=\(Self.n) default=\(Self.names.joined(separator: ","))\n\(rows)").blocks.first)
        let plain = try #require(AnvilParser.parse("@choice id=c select=many max=\(Self.n)\n\(rows)").blocks.first)
        #expect(try AnvilAnswer.choices(preset.options).stamp(for: preset).attribute("default") == "accepted")
        let ratio = try Cost.ratio(
            hostile: { _ = try AnvilAnswer.choices(preset.options).stamp(for: preset) },
            ordinary: { _ = try AnvilAnswer.choices(plain.options).stamp(for: plain) }
        )
        #expect(ratio < Cost.margin, "\(ratio)")
    }

    /// Every switch left out of the answer looked itself up in the list of
    /// defaults, twice. The ordinary side types every switch in, so both
    /// write the same fields.
    @Test("SPEC 4.1.3: the switches an @input answer leaves at their default are found in one pass")
    func inputDefaultsAreIndexed() throws {
        let rows = Self.names.map { "_ \($0) | bool | V" }.joined(separator: "\n")
        let preset = try #require(AnvilParser.parse("@input id=i default=\(Self.names.joined(separator: ","))\n\(rows)").blocks.first)
        let plain = try #require(AnvilParser.parse("@input id=i\n\(rows)").blocks.first)
        let typed = AnvilAnswer.input(fields: Dictionary(uniqueKeysWithValues: Self.names.map { ($0, "true") }))
        #expect(try AnvilAnswer.input(fields: [:]).stamp(for: preset).attribute("default") == "accepted")
        let ratio = try Cost.ratio(
            hostile: { _ = try AnvilAnswer.input(fields: [:]).stamp(for: preset) },
            ordinary: { _ = try typed.stamp(for: plain) }
        )
        #expect(ratio < Cost.margin, "\(ratio)")
    }

    /// The node cap counts the names the edges use; every name was looked up
    /// in a list of the ones already seen. The ordinary flow has as many
    /// edges over two names.
    @Test("SPEC 4.17.4: the nodes a flow's edges name are counted in one pass")
    func flowNodesAreCounted() {
        let hostile = "@flow id=f\n" + Self.names.map { "- \($0) -> w\($0)" }.joined(separator: "\n")
        let ordinary = "@flow id=f\n" + Self.names.map { _ in "- v1000 -> wv1000" }.joined(separator: "\n")
        #expect(AnvilParser.parse(hostile).warnings.contains { $0.message.contains("node cap") })
        let ratio = Cost.ratio(
            hostile: { _ = AnvilParser.parse(hostile) },
            ordinary: { _ = AnvilParser.parse(ordinary) }
        )
        #expect(ratio < Cost.margin, "\(ratio)")
    }
}
